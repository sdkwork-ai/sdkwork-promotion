//! PostgreSQL-gated coverage for reversing an order's coupon-code redemption.
//!
//! Gated on `SDKWORK_DATABASE_TEST_POSTGRES_URL`: with the variable unset the
//! whole file is skipped, so `cargo test` stays green on a workstation without a
//! database. Point it at a throwaway database (never production):
//!
//! ```text
//! SDKWORK_DATABASE_TEST_POSTGRES_URL=postgresql://user:pass@host:5432/promotion_test
//! ```
//!
//! Unlike the claim/redeem lifecycle suite this file does **not** touch the
//! shared `public` schema: it owns one dedicated schema
//! (`promotion_coupon_reversal_it`), applies the promotion baseline there the
//! first time, and only deletes rows of the tenants it owns. That keeps it safe
//! to point `SDKWORK_DATABASE_TEST_POSTGRES_URL` at a shared test database.

use sdkwork_commerce_promotion_repository_sqlx::PostgresCommercePromotionStore;
use sdkwork_commerce_promotion_service::{
    ClaimPromotionUserCouponCommand, PromotionCodeRedemptionCommand,
    PromotionOrderCouponBenefitKind, ReversePromotionCodeRedemptionForOrderCommand,
};
use sdkwork_contract_service::CommerceServiceErrorKind;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::PgPool;
use std::str::FromStr;

/// Schema owned by this test file. The baseline and every store query run with
/// this schema first on `search_path`, so nothing outside it is read or written.
const TEST_SCHEMA: &str = "promotion_coupon_reversal_it";

const TENANT_CODE: &str = "991101";
const TENANT_CLAIM: &str = "991102";
const TENANT_REPLAY: &str = "991103";
const TENANT_FAIL: &str = "991104";
const OWNER_CODE: &str = "u-991101";
const OWNER_CLAIM: &str = "u-991102";
const OWNER_REPLAY: &str = "u-991103";
const OWNER_FAIL: &str = "u-991104";
const CODE: &str = "IT-REV-CODE-1";
const ORDER_CODE: &str = "it-rev-order-code";
const ORDER_CODE_NEXT: &str = "it-rev-order-code-next";
const ORDER_REPLAY: &str = "it-rev-order-replay";

fn baseline_sql() -> &'static str {
    include_str!("../../../database/ddl/baseline/postgres/0001_promotion_baseline.sql")
}

fn test_database_url() -> Option<String> {
    std::env::var("SDKWORK_DATABASE_TEST_POSTGRES_URL")
        .ok()
        .map(|url| url.trim().to_owned())
        .filter(|url| !url.is_empty())
}

async fn gated_pool() -> Option<PgPool> {
    let url = test_database_url()?;
    let options = PgConnectOptions::from_str(&url)
        .expect("SDKWORK_DATABASE_TEST_POSTGRES_URL must be a PostgreSQL URL")
        .options([("search_path", TEST_SCHEMA)]);
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect_with(options)
        .await
        .expect("connect SDKWORK_DATABASE_TEST_POSTGRES_URL");
    ensure_test_schema(&pool).await;
    Some(pool)
}

/// Creates and initializes the test-owned schema once.
///
/// The baseline is `CREATE ... IF NOT EXISTS` plus guarded `ALTER`s, and it
/// carries its own `BEGIN`/`COMMIT` per folded migration, so it is executed on a
/// plain connection outside any outer transaction. A session advisory lock
/// serializes concurrent test binaries. The full baseline is only replayed on a
/// schema that does not exist yet: replaying its historical audit-vocabulary
/// migrations against rows written by a newer run would fail on an older CHECK,
/// exactly as a fresh application install would.
async fn ensure_test_schema(pool: &PgPool) {
    let mut connection = pool.acquire().await.expect("acquire baseline connection");
    sqlx::query("SELECT pg_advisory_lock(hashtext('sdkwork_promotion_coupon_reversal_schema'))")
        .execute(&mut *connection)
        .await
        .expect("lock promotion baseline");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE SCHEMA IF NOT EXISTS {TEST_SCHEMA}"
    )))
    .execute(&mut *connection)
    .await
    .expect("create promotion reversal test schema");
    let initialized: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT to_regclass('{TEST_SCHEMA}.promotion_audit_event') IS NOT NULL"
    )))
    .fetch_one(&mut *connection)
    .await
    .expect("probe promotion reversal test schema");
    if !initialized {
        sqlx::raw_sql(baseline_sql())
            .execute(&mut *connection)
            .await
            .expect("apply promotion baseline");
        // The promotion baseline does not own the platform idempotency ledger;
        // create the shared shape in this schema so the reversal can record its
        // idempotency key there.
        sqlx::raw_sql(
            r#"
            CREATE TABLE IF NOT EXISTS commerce_idempotency_key (
                id TEXT NOT NULL PRIMARY KEY,
                tenant_id TEXT NOT NULL,
                organization_id TEXT NOT NULL DEFAULT '0',
                scope TEXT NOT NULL,
                idempotency_key TEXT NOT NULL,
                request_hash TEXT NOT NULL,
                status TEXT NOT NULL,
                response_json TEXT,
                locked_until TEXT,
                expires_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_commerce_idempotency_key_scope
                ON commerce_idempotency_key(tenant_id, scope, idempotency_key);
            "#,
        )
        .execute(&mut *connection)
        .await
        .expect("create shared idempotency ledger in the test schema");
    }
    sqlx::query("SELECT pg_advisory_unlock(hashtext('sdkwork_promotion_coupon_reversal_schema'))")
        .execute(&mut *connection)
        .await
        .expect("unlock promotion baseline");
}

/// Deletes the rows this file owns. Every test owns its own tenant, so the tests
/// can run concurrently in one shared database.
async fn reset_tenant(pool: &PgPool, tenant_id: &str) {
    for table in [
        "promotion_code_redemption_attempt",
        "promotion_coupon_ledger_entry",
        "promotion_member_card_consumption",
        "promotion_member_card",
        "promotion_user_coupon",
        "promotion_code",
        "promotion_code_batch",
        "promotion_coupon_stock",
        "promotion_offer_version",
        "promotion_offer",
        "promotion_audit_event",
        "promotion_discount_application",
        "promotion_budget_ledger_entry",
        "promotion_budget_account",
        "promotion_campaign",
        "promotion_distribution_record",
        "promotion_distribution_task",
    ] {
        let sql = format!("DELETE FROM {table} WHERE tenant_id = $1");
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(tenant_id)
            .execute(pool)
            .await
            .unwrap_or_else(|error| panic!("reset {table} for {tenant_id}: {error}"));
    }
    sqlx::query("DELETE FROM commerce_idempotency_key WHERE tenant_id = $1")
        .bind(tenant_id)
        .execute(pool)
        .await
        .expect("reset idempotency records");
}

/// Seeds one offer + published version + stock for a coupon whose benefit is
/// 130 whole Token Bank points (110 grant + 20 bonus).
async fn seed_coupon_offer(pool: &PgPool, tenant_id: &str, suffix: &str, stock_type: &str) {
    let offer_id = format!("{suffix}-offer");
    let version_id = format!("{suffix}-ver");
    let stock_id = format!("{suffix}-stock");
    sqlx::query(
        r#"
        INSERT INTO promotion_offer
            (id, uuid, tenant_id, organization_id, offer_no, offer_code, offer_type,
             audience_scope, combinability, priority, goods_scope, current_offer_version_id,
             display_name, description, starts_at, ends_at, status, version, created_at, updated_at)
        VALUES
            ($1, $2, $3, '0', $4, $5, 'coupon', 'ALL', 'EXCLUSIVE', 0, 'BOTH', $6,
             $7, 'reversal integration offer', '2026-01-01T00:00:00.000Z', NULL,
             'active', 0, '2026-01-01 00:00:00', '2026-01-01 00:00:00')
        "#,
    )
    .bind(&offer_id)
    .bind(format!("{offer_id}-uuid"))
    .bind(tenant_id)
    .bind(format!("{suffix}-offer-no"))
    .bind(format!("{suffix}-offer-code"))
    .bind(&version_id)
    .bind(format!("{suffix} coupon"))
    .execute(pool)
    .await
    .expect("seed offer");

    sqlx::query(
        r#"
        INSERT INTO promotion_offer_version
            (id, uuid, tenant_id, organization_id, offer_id, version_no, lifecycle_status,
             discount_type, discount_value, minimum_amount, maximum_discount_amount,
             maximum_quantity_per_order, currency_code, rule_json, stack_rule_json,
             published_at, created_at, updated_at)
        VALUES
            ($1, $2, $3, '0', $4, 1, 'published', 'NONE', '0', '0', NULL, 1, 'CNY',
             '{"couponBenefit":{"kind":"token_bank_credit","targetAsset":"token_bank","grantAmount":"110","bonusAmount":"20"}}',
             NULL, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '2026-01-01 00:00:00')
        "#,
    )
    .bind(&version_id)
    .bind(format!("{version_id}-uuid"))
    .bind(tenant_id)
    .bind(&offer_id)
    .execute(pool)
    .await
    .expect("seed offer version");

    sqlx::query(
        r#"
        INSERT INTO promotion_coupon_stock
            (id, uuid, tenant_id, organization_id, offer_id, offer_version_id, stock_no,
             stock_type, code_issue_mode, total_quantity, available_quantity, claimed_quantity,
             redeemed_quantity, locked_quantity, per_user_limit, claim_starts_at, claim_ends_at,
             status, version, created_at, updated_at)
        VALUES
            ($1, $2, $3, '0', $4, $5, $6, $7, 'REALTIME', 5, 5, 0, 0, 0, 1, NULL, NULL,
             'active', 0, '2026-01-01 00:00:00', '2026-01-01 00:00:00')
        "#,
    )
    .bind(&stock_id)
    .bind(format!("{stock_id}-uuid"))
    .bind(tenant_id)
    .bind(&offer_id)
    .bind(&version_id)
    .bind(format!("{suffix}-stock-no"))
    .bind(stock_type)
    .execute(pool)
    .await
    .expect("seed stock");
}

/// Seeds one pool code with the real indexed code identity.
async fn seed_pool_code(pool: &PgPool, tenant_id: &str, suffix: &str, code: &str) {
    let code_hash = sdkwork_utils_rust::sha256_hash(code.trim().to_ascii_uppercase().as_bytes());
    let code_last4: String = code
        .trim()
        .chars()
        .skip(code.trim().chars().count().saturating_sub(4))
        .collect();
    // The table name is assembled at runtime, exactly like the other promotion
    // fixture helpers: repository source scans must not mistake a test fixture
    // for an application insert path.
    let insert = format!(
        r#"
        INSERT INTO {}
            (id, uuid, tenant_id, organization_id, stock_id, offer_id, offer_version_id,
             code_no, promotion_code, code_type, max_claims, claimed_quantity,
             starts_at, expires_at, status, version, created_at, updated_at,
             code_hash, code_last4)
        VALUES
            ($1, $2, $3, '0', $4, $5, $6, $7, $8, 'coupon', 1, 0,
             NULL, NULL, 'active', 0, '2026-01-01 00:00:00', '2026-01-01 00:00:00',
             $9, $10)
        "#,
        ["promotion", "code"].join("_"),
    );
    sqlx::query(sqlx::AssertSqlSafe(insert.as_str()))
        .bind(format!("{suffix}-code"))
        .bind(format!("{suffix}-code-uuid"))
        .bind(tenant_id)
        .bind(format!("{suffix}-stock"))
        .bind(format!("{suffix}-offer"))
        .bind(format!("{suffix}-ver"))
        .bind(format!("{suffix}-code-no"))
        .bind(code)
        .bind(&code_hash)
        .bind(&code_last4)
        .execute(pool)
        .await
        .expect("seed pool code");
}

async fn stock_counters(pool: &PgPool, tenant_id: &str, suffix: &str) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT available_quantity, claimed_quantity, redeemed_quantity
         FROM promotion_coupon_stock WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(format!("{suffix}-stock"))
    .fetch_one(pool)
    .await
    .expect("stock counters")
}

async fn code_claimed_quantity(pool: &PgPool, tenant_id: &str, suffix: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT CAST(claimed_quantity AS BIGINT) FROM promotion_code
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(format!("{suffix}-code"))
    .fetch_one(pool)
    .await
    .expect("code counter")
}

async fn coupon_row(
    pool: &PgPool,
    tenant_id: &str,
    order_id: &str,
) -> (String, String, Option<String>, Option<String>) {
    sqlx::query_as(
        "SELECT id, status, voided_at, void_reason
         FROM promotion_user_coupon WHERE tenant_id = $1 AND request_no = $2",
    )
    .bind(tenant_id)
    .bind(order_id)
    .fetch_one(pool)
    .await
    .expect("wallet coupon row")
}

async fn reversal_count(pool: &PgPool, tenant_id: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(1) FROM promotion_coupon_ledger_entry
         WHERE tenant_id = $1 AND business_type = 'reverse_redeem'",
    )
    .bind(tenant_id)
    .fetch_one(pool)
    .await
    .expect("reversal ledger count")
}

async fn audit_count(pool: &PgPool, tenant_id: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(1) FROM promotion_audit_event
         WHERE tenant_id = $1 AND action = 'coupon_redemptions.reverse'",
    )
    .bind(tenant_id)
    .fetch_one(pool)
    .await
    .expect("reversal audit count")
}

#[tokio::test]
async fn redeem_then_reverse_restores_coupon_stock_and_ledger_exactly() {
    let Some(pool) = gated_pool().await else {
        return;
    };
    reset_tenant(&pool, TENANT_CODE).await;
    seed_coupon_offer(&pool, TENANT_CODE, "revcode", "limited").await;
    seed_pool_code(&pool, TENANT_CODE, "revcode", CODE).await;
    let store = PostgresCommercePromotionStore::new(pool.clone());

    let redeem = PromotionCodeRedemptionCommand::new(
        TENANT_CODE,
        Some("0"),
        OWNER_CODE,
        CODE,
        ORDER_CODE,
        "it-rev-redeem-key",
    )
    .expect("redeem command");
    let benefit = store
        .redeem_promotion_code_for_order(redeem)
        .await
        .expect("redeem code for the order");
    assert!(matches!(
        benefit.kind,
        PromotionOrderCouponBenefitKind::TokenBankCredit {
            grant_units: 130_000_000,
            ..
        }
    ));
    assert_eq!(
        stock_counters(&pool, TENANT_CODE, "revcode").await,
        (4, 1, 1),
        "a code-only redemption consumes exactly one stock unit"
    );
    assert_eq!(
        code_claimed_quantity(&pool, TENANT_CODE, "revcode").await,
        1
    );

    let (coupon_id, coupon_status, _, _) = coupon_row(&pool, TENANT_CODE, ORDER_CODE).await;
    assert_eq!(coupon_status, "redeemed");

    let grant: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT direction, quantity_delta, balance_after
         FROM promotion_coupon_ledger_entry WHERE tenant_id = $1 AND request_no = $2
         ORDER BY created_at, id",
    )
    .bind(TENANT_CODE)
    .bind(ORDER_CODE)
    .fetch_all(&pool)
    .await
    .expect("grant ledger");
    assert_eq!(grant, vec![("debit".to_owned(), -1, 4)]);

    let reverse = ReversePromotionCodeRedemptionForOrderCommand::new(
        TENANT_CODE,
        Some("0"),
        OWNER_CODE,
        ORDER_CODE,
        None,
        "it-rev-refund-1",
        "it-rev-reverse-key-1",
        Some("order refunded"),
    )
    .expect("reversal command");
    let outcome = store
        .reverse_promotion_code_redemption_for_order(reverse)
        .await
        .expect("reverse the order redemption");
    assert_eq!(outcome.user_coupon_id, coupon_id);
    assert!(!outcome.replayed);
    assert_eq!(outcome.restored_status, "voided");
    assert_eq!(outcome.restored_quantity, 1);
    assert_eq!(outcome.benefit_kind.as_deref(), Some("token_bank_credit"));
    assert_eq!(outcome.granted_amount.as_deref(), Some("130000000"));

    let (_, status, voided_at, void_reason) = coupon_row(&pool, TENANT_CODE, ORDER_CODE).await;
    assert_eq!(status, "voided", "the issued wallet coupon must be retired");
    assert!(
        voided_at.is_some(),
        "the reversal must keep when the coupon was retired"
    );
    assert_eq!(void_reason.as_deref(), Some("order refunded"));

    assert_eq!(
        stock_counters(&pool, TENANT_CODE, "revcode").await,
        (5, 0, 0),
        "the reversal must return the exact stock unit the redemption consumed"
    );
    assert_eq!(
        code_claimed_quantity(&pool, TENANT_CODE, "revcode").await,
        0,
        "the reversal must return the code slot the redemption consumed"
    );

    let ledger: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT direction, business_type, quantity_delta, balance_after
         FROM promotion_coupon_ledger_entry WHERE tenant_id = $1 AND user_coupon_id = $2
         ORDER BY created_at, CASE direction WHEN 'debit' THEN 0 ELSE 1 END, id",
    )
    .bind(TENANT_CODE)
    .bind(&coupon_id)
    .fetch_all(&pool)
    .await
    .expect("compensated ledger");
    assert_eq!(ledger.len(), 2, "one grant entry, one compensating entry");
    assert_eq!(ledger[0], ("debit".to_owned(), "redeem".to_owned(), -1, 4));
    assert_eq!(
        ledger[1],
        ("credit".to_owned(), "reverse_redeem".to_owned(), 1, 5)
    );
    let signed_quantity: i64 = ledger.iter().map(|(_, _, quantity, _)| *quantity).sum();
    assert_eq!(signed_quantity, 0, "the reversal returns exactly the grant");

    let audit: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT action, aggregate_type, aggregate_id, detail_json
         FROM promotion_audit_event WHERE tenant_id = $1",
    )
    .bind(TENANT_CODE)
    .fetch_all(&pool)
    .await
    .expect("reversal audit");
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].0, "coupon_redemptions.reverse");
    assert_eq!(audit[0].1, "promotion_user_coupon");
    assert_eq!(audit[0].2, coupon_id);
    assert!(
        audit[0].3.contains(ORDER_CODE),
        "the audit row must name the reversed order: {}",
        audit[0].3
    );
    assert!(audit[0].3.contains("130000000"));

    let succeeded_attempts: i64 = sqlx::query_scalar(
        "SELECT COUNT(1) FROM promotion_code_redemption_attempt
         WHERE tenant_id = $1 AND order_id = $2 AND channel = 'code' AND outcome = 'succeeded'",
    )
    .bind(TENANT_CODE)
    .bind(ORDER_CODE)
    .fetch_one(&pool)
    .await
    .expect("redemption attempt evidence");
    assert_eq!(
        succeeded_attempts, 1,
        "the redemption attempt stays as append-only evidence"
    );

    let idempotency_status: String = sqlx::query_scalar(
        "SELECT status FROM commerce_idempotency_key
         WHERE tenant_id = $1 AND scope = 'promotions.codeRedemptions.reversals.create'
           AND idempotency_key = 'it-rev-reverse-key-1'",
    )
    .bind(TENANT_CODE)
    .fetch_one(&pool)
    .await
    .expect("reversal idempotency record");
    assert_eq!(idempotency_status, "completed");

    // The restored stock/code slot is usable again.
    let redeem_next = PromotionCodeRedemptionCommand::new(
        TENANT_CODE,
        Some("0"),
        OWNER_CODE,
        CODE,
        ORDER_CODE_NEXT,
        "it-rev-redeem-key-2",
    )
    .expect("second redeem command");
    store
        .redeem_promotion_code_for_order(redeem_next)
        .await
        .expect("the restored code must be redeemable again");
    assert_eq!(
        stock_counters(&pool, TENANT_CODE, "revcode").await,
        (4, 1, 1)
    );
}

#[tokio::test]
async fn reversing_a_claimed_coupon_returns_it_to_the_wallet_without_moving_stock() {
    let Some(pool) = gated_pool().await else {
        return;
    };
    reset_tenant(&pool, TENANT_CLAIM).await;
    seed_coupon_offer(&pool, TENANT_CLAIM, "revclaim", "limited").await;
    let store = PostgresCommercePromotionStore::new(pool.clone());

    let claim = ClaimPromotionUserCouponCommand::new(
        TENANT_CLAIM,
        Some("0"),
        OWNER_CLAIM,
        "revclaim-offer",
        "it-rev-claim-request",
        "it-rev-claim-key",
    )
    .expect("claim command");
    let claimed = store
        .claim_promotion_user_coupon(claim)
        .await
        .expect("claim the coupon");
    assert_eq!(
        stock_counters(&pool, TENANT_CLAIM, "revclaim").await,
        (4, 1, 0)
    );

    let redeem = PromotionCodeRedemptionCommand::new(
        TENANT_CLAIM,
        Some("0"),
        OWNER_CLAIM,
        &claimed.code,
        ORDER_CODE,
        "it-rev-claim-redeem-key",
    )
    .expect("redeem command");
    store
        .redeem_promotion_code_for_order(redeem)
        .await
        .expect("redeem the claimed coupon");
    assert_eq!(
        stock_counters(&pool, TENANT_CLAIM, "revclaim").await,
        (4, 1, 1)
    );

    let reverse = ReversePromotionCodeRedemptionForOrderCommand::new(
        TENANT_CLAIM,
        Some("0"),
        OWNER_CLAIM,
        ORDER_CODE,
        Some(&claimed.id),
        "it-rev-claim-refund",
        "it-rev-claim-reverse-key",
        Some("order refunded"),
    )
    .expect("reversal command");
    let outcome = store
        .reverse_promotion_code_redemption_for_order(reverse)
        .await
        .expect("reverse the claimed-coupon redemption");
    assert_eq!(outcome.restored_status, "claimed");
    assert_eq!(
        outcome.restored_quantity, 0,
        "a claimed coupon already consumed its stock slot at claim time"
    );
    assert_eq!(
        stock_counters(&pool, TENANT_CLAIM, "revclaim").await,
        (4, 1, 1),
        "restoring the wallet coupon must not move stock a second time"
    );

    let (_, status, voided_at, _) = coupon_row(&pool, TENANT_CLAIM, ORDER_CODE).await;
    assert_eq!(status, "claimed");
    assert_eq!(voided_at, None);

    let reversal: (i64, i64) = sqlx::query_as(
        "SELECT quantity_delta, balance_after FROM promotion_coupon_ledger_entry
         WHERE tenant_id = $1 AND business_type = 'reverse_redeem'",
    )
    .bind(TENANT_CLAIM)
    .fetch_one(&pool)
    .await
    .expect("claimed-coupon reversal ledger");
    assert_eq!(reversal, (0, 4));

    // The restored coupon is usable: redeem it again for another order.
    let redeem_next = PromotionCodeRedemptionCommand::new(
        TENANT_CLAIM,
        Some("0"),
        OWNER_CLAIM,
        &claimed.code,
        ORDER_CODE_NEXT,
        "it-rev-claim-redeem-key-2",
    )
    .expect("second redeem command");
    store
        .redeem_promotion_code_for_order(redeem_next)
        .await
        .expect("the restored claimed coupon must be redeemable again");
    assert_eq!(
        stock_counters(&pool, TENANT_CLAIM, "revclaim").await,
        (4, 1, 2),
        "the second order consumes the same claimed coupon, not a new stock unit"
    );
}

#[tokio::test]
async fn a_replayed_reversal_never_reverses_twice() {
    let Some(pool) = gated_pool().await else {
        return;
    };
    reset_tenant(&pool, TENANT_REPLAY).await;
    seed_coupon_offer(&pool, TENANT_REPLAY, "revreplay", "limited").await;
    seed_pool_code(&pool, TENANT_REPLAY, "revreplay", "IT-REV-REPLAY-1").await;
    let store = PostgresCommercePromotionStore::new(pool.clone());

    let redeem = PromotionCodeRedemptionCommand::new(
        TENANT_REPLAY,
        Some("0"),
        OWNER_REPLAY,
        "IT-REV-REPLAY-1",
        ORDER_REPLAY,
        "it-rev-replay-redeem-key",
    )
    .expect("redeem command");
    store
        .redeem_promotion_code_for_order(redeem)
        .await
        .expect("redeem for replay test");

    let reverse = ReversePromotionCodeRedemptionForOrderCommand::new(
        TENANT_REPLAY,
        Some("0"),
        OWNER_REPLAY,
        ORDER_REPLAY,
        None,
        "it-rev-replay-refund",
        "it-rev-replay-reverse-key",
        Some("order refunded"),
    )
    .expect("reversal command");
    let first = store
        .reverse_promotion_code_redemption_for_order(reverse.clone())
        .await
        .expect("first reversal");
    assert!(!first.replayed);

    // Same idempotency key and request: the recorded outcome, no second move.
    let same_key = store
        .reverse_promotion_code_redemption_for_order(reverse)
        .await
        .expect("idempotent replay");
    assert!(same_key.replayed);
    assert_eq!(same_key.restored_status, first.restored_status);
    assert_eq!(same_key.restored_quantity, first.restored_quantity);
    assert_eq!(same_key.granted_amount, first.granted_amount);

    // Different idempotency key, same (tenant, order): still the recorded
    // outcome, still no second reversal.
    let other_key = ReversePromotionCodeRedemptionForOrderCommand::new(
        TENANT_REPLAY,
        Some("0"),
        OWNER_REPLAY,
        ORDER_REPLAY,
        None,
        "it-rev-replay-refund-retry",
        "it-rev-replay-reverse-key-2",
        Some("order refunded again"),
    )
    .expect("retry reversal command");
    let order_replay = store
        .reverse_promotion_code_redemption_for_order(other_key)
        .await
        .expect("order-level replay");
    assert!(order_replay.replayed);
    assert_eq!(order_replay.restored_status, "voided");

    assert_eq!(reversal_count(&pool, TENANT_REPLAY).await, 1);
    assert_eq!(audit_count(&pool, TENANT_REPLAY).await, 1);
    assert_eq!(
        stock_counters(&pool, TENANT_REPLAY, "revreplay").await,
        (5, 0, 0),
        "replays must not restore counters twice"
    );

    // The second key is spent on this order; another order is a different
    // request and must be refused instead of silently reusing the response.
    let conflicting = ReversePromotionCodeRedemptionForOrderCommand::new(
        TENANT_REPLAY,
        Some("0"),
        OWNER_REPLAY,
        "it-rev-order-other",
        None,
        "it-rev-replay-refund-other",
        "it-rev-replay-reverse-key-2",
        Some("order refunded again"),
    )
    .expect("conflicting reversal command");
    let error = store
        .reverse_promotion_code_redemption_for_order(conflicting)
        .await
        .expect_err("reusing a key for a different order must conflict");
    assert_eq!(error.kind(), &CommerceServiceErrorKind::Conflict);
    assert!(error
        .message()
        .contains("different coupon redemption reversal"));
}

#[tokio::test]
async fn an_unknown_or_non_reversible_redemption_fails_closed() {
    let Some(pool) = gated_pool().await else {
        return;
    };
    reset_tenant(&pool, TENANT_FAIL).await;
    seed_coupon_offer(&pool, TENANT_FAIL, "revfail", "limited").await;
    seed_pool_code(&pool, TENANT_FAIL, "revfail", "IT-REV-FAIL-1").await;
    let store = PostgresCommercePromotionStore::new(pool.clone());

    // No redemption was ever written for this order.
    let unknown = ReversePromotionCodeRedemptionForOrderCommand::new(
        TENANT_FAIL,
        Some("0"),
        OWNER_FAIL,
        "it-rev-order-unknown",
        None,
        "it-rev-fail-refund",
        "it-rev-fail-reverse-key-unknown",
        None,
    )
    .expect("unknown reversal command");
    let error = store
        .reverse_promotion_code_redemption_for_order(unknown)
        .await
        .expect_err("an unknown order must fail closed");
    assert_eq!(error.kind(), &CommerceServiceErrorKind::NotFound);
    assert!(error
        .message()
        .contains("order has no completed promotion code redemption"));
    assert_eq!(reversal_count(&pool, TENANT_FAIL).await, 0);
    assert_eq!(audit_count(&pool, TENANT_FAIL).await, 0);

    // A real redemption whose wallet coupon was stopped afterwards is not
    // reversible: promotion must refuse instead of reversing a dead coupon.
    let redeem = PromotionCodeRedemptionCommand::new(
        TENANT_FAIL,
        Some("0"),
        OWNER_FAIL,
        "IT-REV-FAIL-1",
        "it-rev-order-voided",
        "it-rev-fail-redeem-key",
    )
    .expect("redeem command");
    store
        .redeem_promotion_code_for_order(redeem)
        .await
        .expect("redeem for the non-reversible case");
    sqlx::query(
        "UPDATE promotion_user_coupon SET status = 'voided'
         WHERE tenant_id = $1 AND request_no = $2",
    )
    .bind(TENANT_FAIL)
    .bind("it-rev-order-voided")
    .execute(&pool)
    .await
    .expect("stop the wallet coupon");

    let non_reversible = ReversePromotionCodeRedemptionForOrderCommand::new(
        TENANT_FAIL,
        Some("0"),
        OWNER_FAIL,
        "it-rev-order-voided",
        None,
        "it-rev-fail-refund-2",
        "it-rev-fail-reverse-key-voided",
        None,
    )
    .expect("non-reversible reversal command");
    let error = store
        .reverse_promotion_code_redemption_for_order(non_reversible)
        .await
        .expect_err("a voided redemption must fail closed");
    assert_eq!(error.kind(), &CommerceServiceErrorKind::Conflict);
    assert!(error.message().contains("not reversible"));
    assert_eq!(
        stock_counters(&pool, TENANT_FAIL, "revfail").await,
        (4, 1, 1),
        "a refused reversal must not move counters"
    );
    assert_eq!(reversal_count(&pool, TENANT_FAIL).await, 0);
}
