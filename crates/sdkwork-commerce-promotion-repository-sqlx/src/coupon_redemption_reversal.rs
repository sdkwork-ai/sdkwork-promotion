//! Reversal of the coupon-code redemption one order consumed.
//!
//! The order refund workflow owns the refund decision; promotion owns the
//! coupon evidence. [`PostgresCommercePromotionStore::reverse_promotion_code_redemption_for_order`]
//! reverses, in **one** transaction, everything the order-path redemption
//! (`redeem_promotion_code_for_order`) recorded:
//!
//! 1. the wallet coupon row the redemption wrote (located through the same
//!    `order_id` identity the redemption persisted on the attempt row and on the
//!    coupon's `request_no`);
//! 2. the append-only `promotion_coupon_ledger_entry` debit the redemption wrote,
//!    by appending its exact opposite 鈥?never more than was granted;
//! 3. the stock/code counters the redemption consumed, only for a code that
//!    consumed a stock/code slot at redemption time (a coupon already claimed
//!    consumed its slot at claim time and therefore only returns to the wallet);
//! 4. one promotion-owned `promotion_audit_event` row naming the reversal.
//!
//! Idempotency is two-layered: the `commerce_idempotency_key` record answers a
//! retry with the same key, and the deterministic reversal ledger/marker answers
//! a retry keyed by `(tenant, order)` even when the caller generated a new key.
//! Reversing again never moves money a second time.
//!
//! The actual asset grant (points / Token Bank / cash / membership) is posted by
//! the **order** module (`fulfill_coupon_asset_grant`), not here, so this
//! reversal cannot and must not reverse that account ledger. It returns the
//! benefit snapshot the redemption attempt recorded so the order refund path
//! reverses its own grant with the same figures.

use sdkwork_commerce_promotion_service::{
    PromotionCodeRedemptionReversalOutcome, ReversePromotionCodeRedemptionForOrderCommand,
    CODE_REDEMPTION_REVERSAL_AUDIT_ACTION, USER_COUPON_AUDIT_AGGREGATE_TYPE,
};
use sdkwork_contract_service::CommerceServiceError;
use sqlx::{Postgres, Transaction};

use crate::postgres_promotion::{
    current_timestamp_string, integer_cell, lock_expiry_timestamp, optional_string_cell,
    record_expiry_timestamp, stable_storage_id, store_error, string_cell,
    PostgresCommercePromotionStore,
};

/// Idempotency scope of one coupon-redemption reversal.
const PROMOTION_CODE_REDEMPTION_REVERSAL_SCOPE: &str =
    "promotions.codeRedemptions.reversals.create";
/// Polymorphic subject type shared by every promotion wallet-coupon row.
const USER_SUBJECT_TYPE: &str = "user";
/// `promotion_coupon_ledger_entry.business_type` the redemption writes.
const REDEEM_BUSINESS_TYPE: &str = "redeem";
/// `promotion_coupon_ledger_entry.business_type` this reversal writes.
const REVERSAL_BUSINESS_TYPE: &str = "reverse_redeem";
/// `promotion_coupon_ledger_entry.source_type` the promotion paths write.
const PROMOTION_USER_COUPON_SOURCE_TYPE: &str = "promotion_user_coupon";
const COUPON_STATUS_REDEEMED: &str = "redeemed";
const COUPON_STATUS_CLAIMED: &str = "claimed";
const COUPON_STATUS_VOIDED: &str = "voided";
/// Upper bound of `promotion_user_coupon.void_reason` (`VARCHAR(256)`).
const REVERSAL_VOID_REASON_MAX_CHARS: usize = 256;

/// What one redemption ledger entry says the reversal must undo.
///
/// The redemption ledger's `quantity_delta` is the grant itself: `0` means the
/// wallet coupon was consumed from an earlier claim (the claim already moved
/// the stock and code counters), `-1` means the redemption issued the coupon and
/// moved one unit itself. Anything else is not a promotion redemption shape and
/// is refused before any counter moves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RedemptionReversalPlan {
    /// The coupon returns to the wallet as `claimed`; counters stay consumed.
    RestoreClaimedCoupon,
    /// The coupon the redemption issued is retired; the one stock/code slot it
    /// consumed returns to the pool.
    VoidIssuedCoupon,
}

impl RedemptionReversalPlan {
    /// Maps a redemption ledger `quantity_delta` (the granted direction) to its
    /// reversal plan.
    fn from_redemption_quantity(quantity_delta: i64) -> Result<Self, CommerceServiceError> {
        match quantity_delta {
            0 => Ok(Self::RestoreClaimedCoupon),
            -1 => Ok(Self::VoidIssuedCoupon),
            other => Err(CommerceServiceError::conflict(format!(
                "promotion coupon redemption ledger quantity {other} cannot be reversed"
            ))),
        }
    }

    /// Maps an already-written reversal ledger `quantity_delta` back to its
    /// plan, so a replay reconstructs the recorded outcome from evidence.
    fn from_reversal_quantity(quantity_delta: i64) -> Result<Self, CommerceServiceError> {
        match quantity_delta {
            0 => Ok(Self::RestoreClaimedCoupon),
            1 => Ok(Self::VoidIssuedCoupon),
            other => Err(CommerceServiceError::conflict(format!(
                "promotion coupon reversal ledger quantity {other} is not a recorded reversal"
            ))),
        }
    }

    /// The positive quantity the reversal ledger credits back.
    fn restored_quantity(self) -> i64 {
        match self {
            Self::RestoreClaimedCoupon => 0,
            Self::VoidIssuedCoupon => 1,
        }
    }

    /// The coupon status the reversal leaves behind.
    fn restored_status(self) -> &'static str {
        match self {
            Self::RestoreClaimedCoupon => COUPON_STATUS_CLAIMED,
            Self::VoidIssuedCoupon => COUPON_STATUS_VOIDED,
        }
    }
}

/// One order's coupon-code redemption, located by the identity the redemption
/// wrote.
#[derive(Debug, Clone)]
struct OrderRedemptionLink {
    user_coupon_id: String,
    coupon_code: String,
    coupon_status: String,
    stock_id: String,
    stock_type: String,
    code_id: Option<String>,
    offer_id: String,
    available_quantity: i64,
    benefit_kind: Option<String>,
    granted_amount: Option<String>,
    currency_code: Option<String>,
}

/// The redemption ledger entry whose grant this reversal undoes.
#[derive(Debug, Clone)]
struct RedemptionLedgerEntry {
    quantity_delta: i64,
    business_no: String,
}

/// Evidence of a completed reversal (deterministic per tenant + order).
#[derive(Debug, Clone)]
struct CompletedReversal {
    plan: RedemptionReversalPlan,
    user_coupon_id: String,
}

impl PostgresCommercePromotionStore {
    /// Reverses one order's coupon-code redemption.
    ///
    /// The whole reversal is one transaction: the coupon state transition, the
    /// compensating coupon-ledger entry, the restored stock/code counters, the
    /// audit row, and the idempotency completion commit or roll back together.
    /// A completed reversal is returned again on replay instead of being applied
    /// twice.
    pub async fn reverse_promotion_code_redemption_for_order(
        &self,
        command: ReversePromotionCodeRedemptionForOrderCommand,
    ) -> Result<PromotionCodeRedemptionReversalOutcome, CommerceServiceError> {
        let mut tx = self.pool.begin().await.map_err(|error| {
            store_error(
                "failed to begin coupon redemption reversal transaction",
                error,
            )
        })?;
        let now = current_timestamp_string();
        let request_hash = reversal_request_hash(&command);
        if let Some(row) = load_reversal_idempotency_row(&mut tx, &command).await? {
            if string_cell(&row, "request_hash") != request_hash {
                return Err(CommerceServiceError::conflict(
                    "idempotency key was used with a different coupon redemption reversal request",
                ));
            }
            if string_cell(&row, "status") == "completed" {
                let outcome = parse_replayed_reversal_outcome(&row)?;
                tx.commit().await.map_err(|error| {
                    store_error("failed to commit coupon redemption reversal replay", error)
                })?;
                return Ok(outcome);
            }
            // The lock is still live: another request is executing.
            let locked_until = string_cell(&row, "locked_until");
            if !locked_until.is_empty() && locked_until > now {
                return Err(CommerceServiceError::conflict(
                    "another coupon redemption reversal request is in progress for this idempotency key",
                ));
            }
            // The lock expired: the previous attempt crashed; take it over.
            refresh_reversal_idempotency_lock(&mut tx, &command, &now).await?;
        } else {
            insert_reversal_idempotency_lock(&mut tx, &command, &request_hash, &now).await?;
        }

        // The coupon + stock rows are locked here, so two reversals of the same
        // order serialize and the second one observes the first one's evidence.
        let link = load_order_redemption_link(&mut tx, &command).await?;
        if let Some(completed) = load_completed_reversal(&mut tx, &command, &link).await? {
            let outcome = replay_recorded_reversal(&command, &link, &completed)?;
            complete_reversal_idempotency(&mut tx, &command, &outcome, &now).await?;
            tx.commit().await.map_err(|error| {
                store_error("failed to commit coupon redemption reversal replay", error)
            })?;
            return Ok(outcome);
        }

        ensure_redemption_is_reversible(&link)?;
        let redemption = load_redemption_ledger_entry(&mut tx, &command, &link).await?;
        let plan = RedemptionReversalPlan::from_redemption_quantity(redemption.quantity_delta)?;
        let balance_after = match plan {
            RedemptionReversalPlan::RestoreClaimedCoupon => {
                restore_claimed_coupon(&mut tx, &command, &link, &now).await?;
                link.available_quantity
            }
            RedemptionReversalPlan::VoidIssuedCoupon => {
                void_issued_coupon(&mut tx, &command, &link, &now).await?;
                restore_code_redemption_counters(&mut tx, &command, &link, &now).await?
            }
        };
        append_reversal_ledger_entry(
            &mut tx,
            &command,
            &link,
            &redemption,
            plan,
            balance_after,
            &now,
        )
        .await?;
        append_reversal_audit_event(&mut tx, &command, &link, &redemption, plan, &now).await?;

        let outcome = PromotionCodeRedemptionReversalOutcome {
            order_id: command.order_id.clone(),
            user_coupon_id: link.user_coupon_id.clone(),
            coupon_code: link.coupon_code.clone(),
            restored_status: plan.restored_status().to_owned(),
            restored_quantity: plan.restored_quantity(),
            benefit_kind: link.benefit_kind.clone(),
            granted_amount: link.granted_amount.clone(),
            currency_code: link.currency_code.clone(),
            replayed: false,
        };
        complete_reversal_idempotency(&mut tx, &command, &outcome, &now).await?;
        tx.commit().await.map_err(|error| {
            store_error(
                "failed to commit coupon redemption reversal transaction",
                error,
            )
        })?;
        Ok(outcome)
    }
}

// ---------------------------------------------------------------------------
// Identity derivation.
// ---------------------------------------------------------------------------

fn reversal_request_hash(command: &ReversePromotionCodeRedemptionForOrderCommand) -> String {
    stable_storage_id(&[
        "reverse-code-redemption",
        &command.tenant_id,
        command.organization_id.as_str(),
        &command.owner_user_id,
        &command.order_id,
        command.user_coupon_id.as_deref().unwrap_or("none"),
        &command.request_no,
        command.reason.as_deref().unwrap_or("none"),
    ])
}

fn reversal_idempotency_id(command: &ReversePromotionCodeRedemptionForOrderCommand) -> String {
    stable_storage_id(&[
        "idem",
        &command.tenant_id,
        &command.organization_id,
        PROMOTION_CODE_REDEMPTION_REVERSAL_SCOPE,
        &command.idempotency_key,
    ])
}

/// Deterministic compensation ledger id: one order reverses at most once.
fn reversal_ledger_entry_id(command: &ReversePromotionCodeRedemptionForOrderCommand) -> String {
    stable_storage_id(&[
        "promotion-coupon-ledger-entry-reversal",
        &command.tenant_id,
        &command.organization_id,
        &command.order_id,
    ])
}

/// Deterministic audit id: one order produces at most one reversal audit row.
fn reversal_audit_event_id(command: &ReversePromotionCodeRedemptionForOrderCommand) -> String {
    stable_storage_id(&[
        "audit-event",
        CODE_REDEMPTION_REVERSAL_AUDIT_ACTION,
        &command.tenant_id,
        &command.organization_id,
        &command.order_id,
    ])
}

// ---------------------------------------------------------------------------
// Idempotency ledger.
// ---------------------------------------------------------------------------

async fn load_reversal_idempotency_row(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
) -> Result<Option<sqlx::postgres::PgRow>, CommerceServiceError> {
    sqlx::query(
        r#"
        SELECT request_hash, response_json, status, locked_until
        FROM commerce_idempotency_key
        WHERE tenant_id = $1
          AND organization_id = $2
          AND scope = $3
          AND idempotency_key = $4
        LIMIT 1
        FOR UPDATE
       "#,
    )
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(PROMOTION_CODE_REDEMPTION_REVERSAL_SCOPE)
    .bind(&command.idempotency_key)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        store_error(
            "failed to load coupon redemption reversal idempotency record",
            error,
        )
    })
}

async fn refresh_reversal_idempotency_lock(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    now: &str,
) -> Result<(), CommerceServiceError> {
    let lock_expiry = lock_expiry_timestamp(now);
    let record_expiry = record_expiry_timestamp(now);
    sqlx::query(
        r#"
        UPDATE commerce_idempotency_key
        SET status = 'locked', locked_until = $1, expires_at = $2, updated_at = $3
        WHERE tenant_id = $4
          AND organization_id = $5
          AND scope = $6
          AND idempotency_key = $7
       "#,
    )
    .bind(&lock_expiry)
    .bind(&record_expiry)
    .bind(now)
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(PROMOTION_CODE_REDEMPTION_REVERSAL_SCOPE)
    .bind(&command.idempotency_key)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        store_error(
            "failed to refresh coupon redemption reversal idempotency lock",
            error,
        )
    })?;
    Ok(())
}

async fn insert_reversal_idempotency_lock(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    request_hash: &str,
    now: &str,
) -> Result<(), CommerceServiceError> {
    let lock_expiry = lock_expiry_timestamp(now);
    let record_expiry = record_expiry_timestamp(now);
    sqlx::query(
        r#"
        INSERT INTO commerce_idempotency_key
            (id, tenant_id, organization_id, scope, idempotency_key, request_hash,
             status, locked_until, expires_at, created_at, updated_at)
        VALUES
            ($1, $2, $3, $4, $5, $6, 'locked', $7, $8, $9, $10)
       "#,
    )
    .bind(reversal_idempotency_id(command))
    .bind(&command.tenant_id)
    .bind(command.organization_id.as_str())
    .bind(PROMOTION_CODE_REDEMPTION_REVERSAL_SCOPE)
    .bind(&command.idempotency_key)
    .bind(request_hash)
    .bind(&lock_expiry)
    .bind(&record_expiry)
    .bind(now)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        store_error(
            "failed to insert coupon redemption reversal idempotency lock",
            error,
        )
    })?;
    Ok(())
}

async fn complete_reversal_idempotency(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    outcome: &PromotionCodeRedemptionReversalOutcome,
    now: &str,
) -> Result<(), CommerceServiceError> {
    sqlx::query(
        r#"
        UPDATE commerce_idempotency_key
        SET response_json = $1, status = 'completed', locked_until = NULL, updated_at = $2
        WHERE tenant_id = $3
          AND organization_id = $4
          AND scope = $5
          AND idempotency_key = $6
       "#,
    )
    .bind(reversal_outcome_json(outcome))
    .bind(now)
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(PROMOTION_CODE_REDEMPTION_REVERSAL_SCOPE)
    .bind(&command.idempotency_key)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        store_error(
            "failed to complete coupon redemption reversal idempotency record",
            error,
        )
    })?;
    Ok(())
}

fn reversal_outcome_json(outcome: &PromotionCodeRedemptionReversalOutcome) -> String {
    serde_json::json!({
        "orderId": outcome.order_id,
        "userCouponId": outcome.user_coupon_id,
        "couponCode": outcome.coupon_code,
        "restoredStatus": outcome.restored_status,
        "restoredQuantity": outcome.restored_quantity,
        "benefitKind": outcome.benefit_kind,
        "grantedAmount": outcome.granted_amount,
        "currencyCode": outcome.currency_code,
    })
    .to_string()
}

fn parse_replayed_reversal_outcome(
    row: &sqlx::postgres::PgRow,
) -> Result<PromotionCodeRedemptionReversalOutcome, CommerceServiceError> {
    let response_json = optional_string_cell(row, "response_json").ok_or_else(|| {
        CommerceServiceError::invalid_state(
            "coupon redemption reversal idempotency record has no response",
        )
    })?;
    let value: serde_json::Value = serde_json::from_str(&response_json).map_err(|error| {
        CommerceServiceError::storage(format!(
            "invalid coupon redemption reversal idempotency response: {error}"
        ))
    })?;
    let restored_quantity = value
        .get("restoredQuantity")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| {
            CommerceServiceError::storage("reversal response restoredQuantity is missing")
        })?;
    Ok(PromotionCodeRedemptionReversalOutcome {
        order_id: required_replay_string(&value, "orderId")?,
        user_coupon_id: required_replay_string(&value, "userCouponId")?,
        coupon_code: required_replay_string(&value, "couponCode")?,
        restored_status: required_replay_string(&value, "restoredStatus")?,
        restored_quantity,
        benefit_kind: optional_replay_string(&value, "benefitKind"),
        granted_amount: optional_replay_string(&value, "grantedAmount"),
        currency_code: optional_replay_string(&value, "currencyCode"),
        // A replay reports the recorded outcome, never a second reversal.
        replayed: true,
    })
}

fn required_replay_string(
    value: &serde_json::Value,
    key: &str,
) -> Result<String, CommerceServiceError> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| CommerceServiceError::storage(format!("reversal response {key} is missing")))
}

fn optional_replay_string(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

// ---------------------------------------------------------------------------
// Redemption evidence.
// ---------------------------------------------------------------------------

/// Loads the order link and locks the wallet coupon and its stock row.
///
/// The redemption attempt row is the authoritative order identity: the order
/// path always writes one `channel = 'code'`, `outcome = 'succeeded'` attempt
/// naming the order and the wallet coupon inside the redemption transaction.
async fn load_order_redemption_link(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
) -> Result<OrderRedemptionLink, CommerceServiceError> {
    let row = sqlx::query(
        r#"
        SELECT c.id AS user_coupon_id,
               c.coupon_code AS coupon_code,
               c.status AS coupon_status,
               c.stock_id AS stock_id,
               s.stock_type AS stock_type,
               NULLIF(c.code_id, '') AS code_id,
               c.offer_id AS offer_id,
               CAST(COALESCE(s.available_quantity, 0) AS BIGINT) AS available_quantity,
               a.benefit_kind AS benefit_kind,
               a.granted_amount AS granted_amount,
               a.currency_code AS currency_code
        FROM promotion_code_redemption_attempt a
        JOIN promotion_user_coupon c
          ON c.tenant_id = a.tenant_id
         AND c.organization_id = a.organization_id
         AND c.id = a.user_coupon_id
        JOIN promotion_coupon_stock s
          ON s.tenant_id = c.tenant_id
         AND s.organization_id = c.organization_id
         AND s.id = c.stock_id
        WHERE a.tenant_id = CAST($1 AS TEXT)
          AND a.organization_id = CAST($2 AS TEXT)
          AND a.order_id = CAST($3 AS TEXT)
          AND a.channel = 'code'
          AND a.outcome = 'succeeded'
          AND a.subject_type = $4
          AND a.subject_id = CAST($5 AS TEXT)
          AND c.subject_type = $4
          AND c.subject_id = CAST($5 AS TEXT)
          AND ($6 IS NULL OR c.id = CAST($6 AS TEXT))
        ORDER BY a.occurred_at DESC, a.id DESC
        LIMIT 1
        FOR UPDATE OF c, s
       "#,
    )
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(&command.order_id)
    .bind(USER_SUBJECT_TYPE)
    .bind(&command.owner_user_id)
    .bind(command.user_coupon_id.as_deref())
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        store_error(
            "failed to load the order's coupon redemption for reversal",
            error,
        )
    })?
    .ok_or_else(|| {
        CommerceServiceError::not_found("order has no completed promotion code redemption")
    })?;

    Ok(OrderRedemptionLink {
        user_coupon_id: string_cell(&row, "user_coupon_id"),
        coupon_code: string_cell(&row, "coupon_code"),
        coupon_status: string_cell(&row, "coupon_status"),
        stock_id: string_cell(&row, "stock_id"),
        stock_type: string_cell(&row, "stock_type"),
        code_id: optional_string_cell(&row, "code_id"),
        offer_id: string_cell(&row, "offer_id"),
        available_quantity: integer_cell(&row, "available_quantity"),
        benefit_kind: optional_string_cell(&row, "benefit_kind"),
        granted_amount: optional_string_cell(&row, "granted_amount"),
        currency_code: optional_string_cell(&row, "currency_code"),
    })
}

/// Loads a previously completed reversal, if this order was already reversed.
async fn load_completed_reversal(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    link: &OrderRedemptionLink,
) -> Result<Option<CompletedReversal>, CommerceServiceError> {
    let row = sqlx::query(
        r#"
        SELECT user_coupon_id, quantity_delta
        FROM promotion_coupon_ledger_entry
        WHERE tenant_id = CAST($1 AS TEXT)
          AND organization_id = CAST($2 AS TEXT)
          AND id = CAST($3 AS TEXT)
        LIMIT 1
       "#,
    )
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(reversal_ledger_entry_id(command))
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        store_error(
            "failed to load a completed coupon redemption reversal",
            error,
        )
    })?;
    let Some(row) = row else {
        return Ok(None);
    };
    let user_coupon_id = string_cell(&row, "user_coupon_id");
    if user_coupon_id != link.user_coupon_id {
        return Err(CommerceServiceError::conflict(
            "order coupon redemption was already reversed for a different wallet coupon",
        ));
    }
    let plan =
        RedemptionReversalPlan::from_reversal_quantity(integer_cell(&row, "quantity_delta"))?;
    Ok(Some(CompletedReversal {
        plan,
        user_coupon_id,
    }))
}

fn ensure_redemption_is_reversible(link: &OrderRedemptionLink) -> Result<(), CommerceServiceError> {
    if link
        .coupon_status
        .trim()
        .eq_ignore_ascii_case(COUPON_STATUS_REDEEMED)
    {
        return Ok(());
    }
    Err(CommerceServiceError::conflict(format!(
        "order coupon redemption is not reversible; the wallet coupon is {}",
        link.coupon_status
    )))
}

/// Refuses an order-level replay whose coupon already moved past the state the
/// recorded reversal left it in.
fn ensure_reversed_coupon_still_matches(
    link: &OrderRedemptionLink,
    plan: RedemptionReversalPlan,
) -> Result<(), CommerceServiceError> {
    if link
        .coupon_status
        .trim()
        .eq_ignore_ascii_case(plan.restored_status())
    {
        return Ok(());
    }
    Err(CommerceServiceError::conflict(format!(
        "order coupon redemption was already reversed; the wallet coupon is now {}",
        link.coupon_status
    )))
}

/// Rebuilds the recorded outcome from the reversal evidence.
fn replay_recorded_reversal(
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    link: &OrderRedemptionLink,
    completed: &CompletedReversal,
) -> Result<PromotionCodeRedemptionReversalOutcome, CommerceServiceError> {
    if completed.user_coupon_id != link.user_coupon_id {
        return Err(CommerceServiceError::conflict(
            "order coupon redemption was already reversed for a different wallet coupon",
        ));
    }
    ensure_reversed_coupon_still_matches(link, completed.plan)?;
    Ok(PromotionCodeRedemptionReversalOutcome {
        order_id: command.order_id.clone(),
        user_coupon_id: link.user_coupon_id.clone(),
        coupon_code: link.coupon_code.clone(),
        restored_status: completed.plan.restored_status().to_owned(),
        restored_quantity: completed.plan.restored_quantity(),
        benefit_kind: link.benefit_kind.clone(),
        granted_amount: link.granted_amount.clone(),
        currency_code: link.currency_code.clone(),
        replayed: true,
    })
}

/// Loads the `redeem` ledger entry the order path wrote and locks it.
async fn load_redemption_ledger_entry(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    link: &OrderRedemptionLink,
) -> Result<RedemptionLedgerEntry, CommerceServiceError> {
    let row = sqlx::query(
        r#"
        SELECT quantity_delta, business_no
        FROM promotion_coupon_ledger_entry
        WHERE tenant_id = CAST($1 AS TEXT)
          AND organization_id = CAST($2 AS TEXT)
          AND user_coupon_id = CAST($3 AS TEXT)
          AND request_no = CAST($4 AS TEXT)
          AND business_type = 'redeem'
        ORDER BY created_at DESC, id DESC
        LIMIT 1
        FOR UPDATE
       "#,
    )
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(&link.user_coupon_id)
    .bind(&command.order_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        store_error(
            "failed to load the order's coupon redemption ledger entry",
            error,
        )
    })?
    .ok_or_else(|| {
        CommerceServiceError::conflict(
            "order coupon redemption ledger entry was not found; the redemption is not reversible",
        )
    })?;
    Ok(RedemptionLedgerEntry {
        quantity_delta: integer_cell(&row, "quantity_delta"),
        business_no: string_cell(&row, "business_no"),
    })
}

// ---------------------------------------------------------------------------
// Restoration.
// ---------------------------------------------------------------------------

/// Returns a coupon that was claimed before the order to the wallet.
async fn restore_claimed_coupon(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    link: &OrderRedemptionLink,
    now: &str,
) -> Result<(), CommerceServiceError> {
    let updated = sqlx::query(
        r#"
        UPDATE promotion_user_coupon
        SET status = 'claimed', redeemed_at = NULL, updated_at = $1
        WHERE tenant_id = CAST($2 AS TEXT)
          AND organization_id = CAST($3 AS TEXT)
          AND id = CAST($4 AS TEXT)
          AND subject_type = 'user'
          AND subject_id = CAST($5 AS TEXT)
          AND LOWER(COALESCE(status, '')) = 'redeemed'
       "#,
    )
    .bind(now)
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(&link.user_coupon_id)
    .bind(&command.owner_user_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| store_error("failed to restore the reversed wallet coupon", error))?
    .rows_affected();
    if updated != 1 {
        return Err(CommerceServiceError::conflict(
            "user coupon was not in redeemed state and could not be restored",
        ));
    }
    Ok(())
}

/// Retires the wallet coupon a code-only redemption issued, keeping the void
/// evidence on the row.
async fn void_issued_coupon(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    link: &OrderRedemptionLink,
    now: &str,
) -> Result<(), CommerceServiceError> {
    let updated = sqlx::query(
        r#"
        UPDATE promotion_user_coupon
        SET status = 'voided',
            voided_at = $1,
            void_reason = $2,
            updated_at = $1
        WHERE tenant_id = CAST($3 AS TEXT)
          AND organization_id = CAST($4 AS TEXT)
          AND id = CAST($5 AS TEXT)
          AND subject_type = 'user'
          AND subject_id = CAST($6 AS TEXT)
          AND LOWER(COALESCE(status, '')) = 'redeemed'
       "#,
    )
    .bind(now)
    .bind(reversal_void_reason(command.reason.as_deref()))
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(&link.user_coupon_id)
    .bind(&command.owner_user_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| store_error("failed to void the reversed wallet coupon", error))?
    .rows_affected();
    if updated != 1 {
        return Err(CommerceServiceError::conflict(
            "user coupon was not in redeemed state and could not be voided",
        ));
    }
    Ok(())
}

fn reversal_void_reason(reason: Option<&str>) -> String {
    let reason = reason.unwrap_or("order coupon redemption reversed");
    reason
        .chars()
        .take(REVERSAL_VOID_REASON_MAX_CHARS)
        .collect()
}

/// Restores the stock and code counters a code-only redemption consumed.
///
/// A limited stock decremented `available_quantity` at redemption, while an
/// unlimited stock only incremented `claimed_quantity`/`redeemed_quantity`; the
/// guarded `UPDATE` reproduces exactly the redemption's counter movement. The
/// guards make a second restoration impossible even if the earlier evidence
/// check were bypassed.
async fn restore_code_redemption_counters(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    link: &OrderRedemptionLink,
    now: &str,
) -> Result<i64, CommerceServiceError> {
    let requires_stock_quantity = if link.stock_type.trim().eq_ignore_ascii_case("unlimited") {
        0_i64
    } else {
        1_i64
    };
    let row = sqlx::query(
        r#"
        UPDATE promotion_coupon_stock
        SET available_quantity = CASE
                WHEN $1 = 1 THEN available_quantity + 1
                ELSE available_quantity
            END,
            claimed_quantity = claimed_quantity - 1,
            redeemed_quantity = redeemed_quantity - 1,
            version = version + 1,
            updated_at = $2
        WHERE tenant_id = CAST($3 AS TEXT)
          AND organization_id = CAST($4 AS TEXT)
          AND id = CAST($5 AS TEXT)
          AND claimed_quantity >= 1
          AND redeemed_quantity >= 1
        RETURNING available_quantity
       "#,
    )
    .bind(requires_stock_quantity)
    .bind(now)
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(&link.stock_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| store_error("failed to restore promotion coupon stock counters", error))?
    .ok_or_else(|| {
        CommerceServiceError::conflict("promotion coupon stock counters could not be restored")
    })?;

    let code_id = link.code_id.as_deref().ok_or_else(|| {
        CommerceServiceError::conflict(
            "order coupon redemption recorded no promotion code to restore",
        )
    })?;
    let code_updated = sqlx::query(
        r#"
        UPDATE promotion_code
        SET claimed_quantity = claimed_quantity - 1,
            version = version + 1,
            updated_at = $1
        WHERE tenant_id = CAST($2 AS TEXT)
          AND organization_id = CAST($3 AS TEXT)
          AND id = CAST($4 AS TEXT)
          AND claimed_quantity >= 1
       "#,
    )
    .bind(now)
    .bind(&command.tenant_id)
    .bind(&command.organization_id)
    .bind(code_id)
    .execute(&mut **tx)
    .await
    .map_err(|error| store_error("failed to restore the promotion code counter", error))?
    .rows_affected();
    if code_updated != 1 {
        return Err(CommerceServiceError::conflict(
            "promotion code counter could not be restored",
        ));
    }
    Ok(integer_cell(&row, "available_quantity"))
}

// ---------------------------------------------------------------------------
// Append-only evidence.
// ---------------------------------------------------------------------------

/// Appends the compensating coupon-ledger entry.
///
/// `quantity_delta` is the exact opposite of the redemption's grant (never
/// larger), and the deterministic id/idempotency key makes the entry unique per
/// owner order.
#[allow(clippy::too_many_arguments)]
async fn append_reversal_ledger_entry(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    link: &OrderRedemptionLink,
    redemption: &RedemptionLedgerEntry,
    plan: RedemptionReversalPlan,
    balance_after: i64,
    now: &str,
) -> Result<(), CommerceServiceError> {
    let ledger_id = reversal_ledger_entry_id(command);
    sqlx::query(
        r#"
        INSERT INTO promotion_coupon_ledger_entry
            (id, uuid, tenant_id, organization_id, stock_id, user_coupon_id, offer_id,
             subject_type, subject_id, direction, quantity_delta, balance_after, business_type,
             business_no, request_no, idempotency_key, source_type, source_id, trace_id, created_at)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, 'user', $8, 'credit', $9, $10, 'reverse_redeem',
             $11, $12, $13, $14, $15, '', $16)
       "#,
    )
    .bind(&ledger_id)
    .bind(sdkwork_utils_rust::uuid())
    .bind(&command.tenant_id)
    .bind(command.organization_id.as_str())
    .bind(&link.stock_id)
    .bind(&link.user_coupon_id)
    .bind(&link.offer_id)
    .bind(&command.owner_user_id)
    .bind(plan.restored_quantity())
    .bind(balance_after)
    .bind(&redemption.business_no)
    .bind(&command.request_no)
    .bind(&ledger_id)
    .bind(PROMOTION_USER_COUPON_SOURCE_TYPE)
    .bind(&link.user_coupon_id)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        if is_unique_violation(&error) {
            CommerceServiceError::conflict("order coupon redemption was already reversed")
        } else {
            store_error(
                "failed to record the coupon redemption reversal ledger entry",
                error,
            )
        }
    })?;
    Ok(())
}

/// Appends the promotion-owned audit evidence row for the reversal.
async fn append_reversal_audit_event(
    tx: &mut Transaction<'_, Postgres>,
    command: &ReversePromotionCodeRedemptionForOrderCommand,
    link: &OrderRedemptionLink,
    redemption: &RedemptionLedgerEntry,
    plan: RedemptionReversalPlan,
    now: &str,
) -> Result<(), CommerceServiceError> {
    let detail_json = serde_json::json!({
        "source": "order_refund",
        "orderId": command.order_id,
        "requestNo": command.request_no,
        "reason": command.reason,
        "idempotencyKey": command.idempotency_key,
        "userCouponId": link.user_coupon_id,
        "redemptionLedgerBusinessNo": redemption.business_no,
        "redemptionQuantityDelta": redemption.quantity_delta,
        "reversalLedgerId": reversal_ledger_entry_id(command),
        "restoredStatus": plan.restored_status(),
        "restoredQuantity": plan.restored_quantity(),
        "benefitKind": link.benefit_kind,
        "grantedAmount": link.granted_amount,
        "currencyCode": link.currency_code,
    })
    .to_string();
    sqlx::query(
        r#"
        INSERT INTO promotion_audit_event
            (id, uuid, tenant_id, organization_id, actor_id, action, aggregate_type,
             aggregate_id, subject_count, detail_json, trace_id, occurred_at, created_at)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8, 1, $9, '', $10, $10)
       "#,
    )
    .bind(reversal_audit_event_id(command))
    .bind(sdkwork_utils_rust::uuid())
    .bind(&command.tenant_id)
    .bind(command.organization_id.as_str())
    .bind(&command.owner_user_id)
    .bind(CODE_REDEMPTION_REVERSAL_AUDIT_ACTION)
    .bind(USER_COUPON_AUDIT_AGGREGATE_TYPE)
    .bind(&link.user_coupon_id)
    .bind(&detail_json)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        if is_unique_violation(&error) {
            CommerceServiceError::conflict("order coupon redemption was already reversed")
        } else {
            store_error(
                "failed to record the coupon redemption reversal audit event",
                error,
            )
        }
    })?;
    Ok(())
}

fn is_unique_violation(error: &sqlx::Error) -> bool {
    matches!(
        error,
        sqlx::Error::Database(database_error)
            if database_error.code().as_deref() == Some("23505")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(
        order_id: &str,
        idempotency_key: &str,
    ) -> ReversePromotionCodeRedemptionForOrderCommand {
        ReversePromotionCodeRedemptionForOrderCommand::new(
            "tenant-1",
            Some("org-1"),
            "user-1",
            order_id,
            Some("coupon-1"),
            "refund-request-1",
            idempotency_key,
            Some("order refunded"),
        )
        .expect("reversal command")
    }

    #[test]
    fn the_reversal_plan_is_exactly_the_inverse_of_the_redemption_grant() {
        // A code-only redemption issued the coupon and moved one stock/code unit.
        let issued = RedemptionReversalPlan::from_redemption_quantity(-1).expect("issued plan");
        assert_eq!(issued, RedemptionReversalPlan::VoidIssuedCoupon);
        assert_eq!(issued.restored_quantity(), 1);
        assert_eq!(issued.restored_status(), "voided");

        // A coupon claimed before the order already consumed its stock slot at
        // claim time, so the reversal only returns it to the wallet.
        let claimed = RedemptionReversalPlan::from_redemption_quantity(0).expect("claimed plan");
        assert_eq!(claimed, RedemptionReversalPlan::RestoreClaimedCoupon);
        assert_eq!(claimed.restored_quantity(), 0);
        assert_eq!(claimed.restored_status(), "claimed");

        // No redemption shape may ever release more than the grant recorded.
        for invalid in [1, -2, 2, i64::MIN, i64::MAX] {
            let error = RedemptionReversalPlan::from_redemption_quantity(invalid)
                .expect_err("invalid redemption quantity must fail closed");
            assert!(
                error.message().contains("cannot be reversed"),
                "unexpected rejection: {}",
                error.message()
            );
        }

        // The reversal entry round-trips back to the same plan on replay.
        assert_eq!(
            RedemptionReversalPlan::from_reversal_quantity(1).expect("void replay"),
            RedemptionReversalPlan::VoidIssuedCoupon
        );
        assert_eq!(
            RedemptionReversalPlan::from_reversal_quantity(0).expect("claim replay"),
            RedemptionReversalPlan::RestoreClaimedCoupon
        );
        assert!(RedemptionReversalPlan::from_reversal_quantity(-1).is_err());
    }

    #[test]
    fn reversal_evidence_ids_are_deterministic_per_tenant_and_order() {
        let first = command("order-1", "idem-1");
        let same = command("order-1", "idem-1");
        let other_order = command("order-2", "idem-1");
        let other_tenant = ReversePromotionCodeRedemptionForOrderCommand::new(
            "tenant-2",
            Some("org-1"),
            "user-1",
            "order-1",
            Some("coupon-1"),
            "refund-request-1",
            "idem-1",
            Some("order refunded"),
        )
        .expect("other tenant command");

        assert_eq!(
            reversal_ledger_entry_id(&first),
            reversal_ledger_entry_id(&same),
            "the (tenant, order) idempotency marker must be stable"
        );
        assert_ne!(
            reversal_ledger_entry_id(&first),
            reversal_ledger_entry_id(&other_order)
        );
        assert_ne!(
            reversal_ledger_entry_id(&first),
            reversal_ledger_entry_id(&other_tenant)
        );
        assert_eq!(
            reversal_audit_event_id(&first),
            reversal_audit_event_id(&same)
        );
        assert_ne!(
            reversal_audit_event_id(&first),
            reversal_audit_event_id(&other_order)
        );

        // The idempotency record is keyed by the caller's key; the same key on a
        // different tenant is a different record.
        assert_eq!(
            reversal_idempotency_id(&first),
            reversal_idempotency_id(&same)
        );
        assert_ne!(
            reversal_idempotency_id(&first),
            reversal_idempotency_id(&other_tenant)
        );
    }

    #[test]
    fn the_request_hash_separates_different_reversal_requests() {
        let base = command("order-1", "idem-1");
        assert_eq!(
            reversal_request_hash(&base),
            reversal_request_hash(&command("order-1", "idem-1"))
        );
        // The hash is about the request, not the idempotency key.
        assert_eq!(
            reversal_request_hash(&base),
            reversal_request_hash(&command("order-1", "idem-2"))
        );
        assert_ne!(
            reversal_request_hash(&base),
            reversal_request_hash(&command("order-2", "idem-1"))
        );

        let other_reason = ReversePromotionCodeRedemptionForOrderCommand::new(
            "tenant-1",
            Some("org-1"),
            "user-1",
            "order-1",
            Some("coupon-1"),
            "refund-request-1",
            "idem-1",
            Some("different reason"),
        )
        .expect("other reason command");
        assert_ne!(
            reversal_request_hash(&base),
            reversal_request_hash(&other_reason)
        );

        let without_coupon = ReversePromotionCodeRedemptionForOrderCommand::new(
            "tenant-1",
            Some("org-1"),
            "user-1",
            "order-1",
            None,
            "refund-request-1",
            "idem-1",
            Some("order refunded"),
        )
        .expect("located by order");
        assert_ne!(
            reversal_request_hash(&base),
            reversal_request_hash(&without_coupon)
        );
    }

    #[test]
    fn a_replay_only_answers_when_the_coupon_still_matches_the_recorded_reversal() {
        let link = |status: &str| OrderRedemptionLink {
            user_coupon_id: "coupon-1".to_owned(),
            coupon_code: "CP-1".to_owned(),
            coupon_status: status.to_owned(),
            stock_id: "stock-1".to_owned(),
            stock_type: "limited".to_owned(),
            code_id: Some("code-1".to_owned()),
            offer_id: "offer-1".to_owned(),
            available_quantity: 4,
            benefit_kind: Some("token_bank_credit".to_owned()),
            granted_amount: Some("130000000".to_owned()),
            currency_code: None,
        };
        assert!(ensure_reversed_coupon_still_matches(
            &link("claimed"),
            RedemptionReversalPlan::RestoreClaimedCoupon
        )
        .is_ok());
        assert!(ensure_reversed_coupon_still_matches(
            &link("voided"),
            RedemptionReversalPlan::VoidIssuedCoupon
        )
        .is_ok());
        // The coupon moved on (re-claimed, re-redeemed, or voided by an
        // operator): the old order's replay must fail closed instead of
        // claiming a second reversal.
        for status in ["redeemed", "expired", "voided"] {
            assert!(ensure_reversed_coupon_still_matches(
                &link(status),
                RedemptionReversalPlan::RestoreClaimedCoupon
            )
            .is_err());
        }
        assert!(ensure_reversed_coupon_still_matches(
            &link("claimed"),
            RedemptionReversalPlan::VoidIssuedCoupon
        )
        .is_err());
    }

    #[test]
    fn a_non_redeemed_coupon_is_not_reversible() {
        let mut link = OrderRedemptionLink {
            user_coupon_id: "coupon-1".to_owned(),
            coupon_code: "CP-1".to_owned(),
            coupon_status: "claimed".to_owned(),
            stock_id: "stock-1".to_owned(),
            stock_type: "limited".to_owned(),
            code_id: Some("code-1".to_owned()),
            offer_id: "offer-1".to_owned(),
            available_quantity: 4,
            benefit_kind: None,
            granted_amount: None,
            currency_code: None,
        };
        assert!(ensure_redemption_is_reversible(&link).is_err());
        link.coupon_status = "redeemed".to_owned();
        assert!(ensure_redemption_is_reversible(&link).is_ok());
    }

    #[test]
    fn the_void_reason_matches_the_column_width_in_characters() {
        assert_eq!(
            reversal_void_reason(None),
            "order coupon redemption reversed"
        );
        assert_eq!(reversal_void_reason(Some("refunded")), "refunded");
        let long = "閿?.repeat(600);
        let truncated = reversal_void_reason(Some(&long));
        assert_eq!(truncated.chars().count(), REVERSAL_VOID_REASON_MAX_CHARS);
        assert_eq!(truncated.len(), REVERSAL_VOID_REASON_MAX_CHARS * 3);
    }
}
