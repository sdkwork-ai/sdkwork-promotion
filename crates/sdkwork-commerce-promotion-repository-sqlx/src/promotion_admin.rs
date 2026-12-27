use sdkwork_commerce_promotion_service::{
    CodeReissueOutcome, PromotionAdminFuture, PromotionAdminListQuery, PromotionAdminPage,
    PromotionCodeBulkInput, PromotionCodeBulkOutcome,
    PromotionAdminRepositoryPort, PromotionAdminScope, PromotionAdminUserCouponItem,
    PromotionCampaignInput, PromotionCampaignItem, PromotionCodeBatchDisableItem,
    PromotionCodeBatchInput, PromotionCodeBatchItem, PromotionCodeDisableItem,
    PromotionCodeExportItem, PromotionCodeItem, PromotionCodeRevealItem, PromotionCouponLedgerItem,
    PromotionCouponStockInput, PromotionCouponStockItem, PromotionDiscountApplicationItem,
    PromotionDiscountApplicationReleaseItem, PromotionDiscountApplicationSettlementItem,
    PromotionDistributionInput, PromotionDistributionTaskItem, PromotionOfferInput,
    PromotionOfferItem, PromotionOverview, PromotionRedemptionAttemptItem,
    PromotionRedemptionAttemptListQuery, PromotionReport, PromotionUserCouponExtendItem,
    PromotionUserCouponVoidItem,
};
use sdkwork_contract_service::CommerceServiceError;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};

const POSTGRES_OVERVIEW_SQL: &str = r#"
SELECT
    COUNT(*)::BIGINT AS total_offers,
    COALESCE(SUM(CASE WHEN status = 'active' THEN 1 ELSE 0 END), 0)::BIGINT AS active_offers,
    COALESCE((SELECT SUM(total_quantity) FROM promotion_coupon_stock WHERE tenant_id = $1 AND organization_id = $2), 0)::BIGINT AS total_coupon_stock,
    COALESCE((SELECT SUM(available_quantity) FROM promotion_coupon_stock WHERE tenant_id = $1 AND organization_id = $2), 0)::BIGINT AS available_coupons,
    COALESCE((SELECT SUM(claimed_quantity) FROM promotion_coupon_stock WHERE tenant_id = $1 AND organization_id = $2), 0)::BIGINT AS claimed_coupons,
    COALESCE((SELECT SUM(redeemed_quantity) FROM promotion_coupon_stock WHERE tenant_id = $1 AND organization_id = $2), 0)::BIGINT AS redeemed_coupons,
    COALESCE((SELECT COUNT(*) FROM promotion_code WHERE tenant_id = $1 AND organization_id = $2 AND status = 'active'), 0)::BIGINT AS active_codes,
    COALESCE((SELECT COUNT(*) FROM promotion_discount_application WHERE tenant_id = $1 AND organization_id = $2), 0)::BIGINT AS discount_application_count
FROM promotion_offer
WHERE tenant_id = $1 AND organization_id = $2
"#;

const POSTGRES_OFFER_COUNT_SQL: &str = "SELECT COUNT(*) FROM promotion_offer WHERE tenant_id = $1 AND organization_id = $2 AND deleted_at IS NULL AND ($3 = '%%' OR LOWER(display_name) LIKE $3 OR LOWER(COALESCE(offer_code, '')) LIKE $3) AND ($4 IS NULL OR status = $4)";
const POSTGRES_OFFER_LIST_SQL: &str = "SELECT o.id, o.campaign_id, o.offer_no, o.offer_code, o.offer_type, o.audience_scope, o.redemption_scope, o.redemption_organization_ids_json, o.redemption_city_codes_json, o.combinability, o.goods_scope, o.display_name, o.description, o.priority, o.starts_at AS starts_at, o.ends_at AS ends_at, o.status, v.discount_type, v.discount_value AS discount_value, v.minimum_amount AS minimum_amount, v.maximum_discount_amount AS maximum_discount_amount, v.currency_code, v.rule_json AS rule_json, o.version, o.updated_at AS updated_at FROM promotion_offer o LEFT JOIN promotion_offer_version v ON v.id = o.current_offer_version_id AND v.tenant_id = o.tenant_id AND v.organization_id = o.organization_id WHERE o.tenant_id = $1 AND o.organization_id = $2 AND o.deleted_at IS NULL AND ($3 = '%%' OR LOWER(o.display_name) LIKE $3 OR LOWER(COALESCE(o.offer_code, '')) LIKE $3) AND ($4 IS NULL OR o.status = $4) ORDER BY o.created_at DESC, o.id DESC LIMIT $5 OFFSET $6";



const POSTGRES_STOCK_COUNT_SQL: &str = "SELECT COUNT(*) FROM promotion_coupon_stock WHERE tenant_id = $1 AND organization_id = $2 AND ($3 = '%%' OR LOWER(stock_no) LIKE $3) AND ($4 IS NULL OR status = $4)";
const POSTGRES_STOCK_LIST_SQL: &str = "SELECT s.id, s.offer_id, s.stock_no, s.stock_type, s.code_issue_mode, s.total_quantity, s.available_quantity, s.claimed_quantity, s.redeemed_quantity, s.locked_quantity, s.per_user_limit, s.claim_starts_at AS claim_starts_at, s.claim_ends_at AS claim_ends_at, s.status, b.total_amount_minor AS budget_amount_minor, b.available_amount_minor AS budget_available_minor, b.reserved_amount_minor AS budget_reserved_minor, b.used_amount_minor AS budget_used_minor FROM promotion_coupon_stock s LEFT JOIN promotion_budget_account b ON b.tenant_id = s.tenant_id AND b.organization_id = s.organization_id AND b.stock_id = s.id WHERE s.tenant_id = $1 AND s.organization_id = $2 AND ($3 = '%%' OR LOWER(s.stock_no) LIKE $3) AND ($4 IS NULL OR s.status = $4) ORDER BY s.created_at DESC, s.id DESC LIMIT $5 OFFSET $6";



/// Code list count.
///
/// The usage predicate mirrors the `usage_status` CASE in
/// [`POSTGRES_CODE_LIST_SQL`] exactly. It is expressed as boolean alternatives
/// so an absent filter (`$6 IS NULL`) never evaluates the attempt-ledger
/// `EXISTS`, and an explicit `used`/`claimed`/`unclaimed` filter stays
/// index-backed on `idx_pca_code`.
const POSTGRES_CODE_COUNT_SQL: &str = r#"
SELECT COUNT(*)
FROM promotion_code pc
WHERE pc.tenant_id = $1
  AND pc.organization_id = $2
  AND ($3 = '%%' OR LOWER(pc.promotion_code) LIKE $3 OR LOWER(pc.code_no) LIKE $3)
  AND ($4 IS NULL OR pc.status = $4)
  AND ($5 IS NULL OR pc.code_batch_id = CAST($5 AS TEXT))
  AND (
      $6 IS NULL
      OR (
          $6 = 'used'
          AND EXISTS (
              SELECT 1
              FROM promotion_code_redemption_attempt a
              WHERE a.tenant_id = pc.tenant_id
                AND a.organization_id = pc.organization_id
                AND a.code_id = pc.id
                AND a.outcome = 'succeeded'
          )
      )
      OR (
          $6 = 'claimed'
          AND pc.claimed_quantity > 0
          AND NOT EXISTS (
              SELECT 1
              FROM promotion_code_redemption_attempt a
              WHERE a.tenant_id = pc.tenant_id
                AND a.organization_id = pc.organization_id
                AND a.code_id = pc.id
                AND a.outcome = 'succeeded'
          )
      )
      OR (
          $6 = 'unclaimed'
          AND pc.claimed_quantity <= 0
          AND NOT EXISTS (
              SELECT 1
              FROM promotion_code_redemption_attempt a
              WHERE a.tenant_id = pc.tenant_id
                AND a.organization_id = pc.organization_id
                AND a.code_id = pc.id
                AND a.outcome = 'succeeded'
          )
      )
  )
"#;
/// Code list read model.
///
/// `usage_status` / `used_at` are derived from the append-only redemption
/// attempt ledger (`promotion_code_redemption_attempt`), whose
/// `(tenant_id, code_id, occurred_at DESC)` index serves both correlated
/// lookups. A code is `used` once any attempt succeeded, `claimed` while a
/// claim consumed it without a successful redemption, and `unclaimed`
/// otherwise. `used_at` is the most recent successful redemption because a
/// multi-use code can be redeemed more than once. The derived value is computed
/// once per row in the inner query and then filtered as `$6`, so the usage
/// filter and the selected column can never disagree.
const POSTGRES_CODE_LIST_SQL: &str = r#"
SELECT
    c.id,
    c.stock_id,
    c.offer_id,
    c.code_no,
    c.promotion_code,
    c.code_type,
    c.max_claims,
    c.claimed_quantity,
    c.starts_at AS starts_at,
    c.expires_at AS expires_at,
    c.status,
    c.usage_status,
    c.used_at
FROM (
    SELECT
        pc.id,
        pc.stock_id,
        pc.offer_id,
        pc.code_no,
        pc.promotion_code,
        pc.code_type,
        pc.max_claims,
        pc.claimed_quantity,
        pc.starts_at AS starts_at,
        pc.expires_at AS expires_at,
        pc.status,
        CASE
            WHEN EXISTS (
                SELECT 1
                FROM promotion_code_redemption_attempt a
                WHERE a.tenant_id = pc.tenant_id
                  AND a.organization_id = pc.organization_id
                  AND a.code_id = pc.id
                  AND a.outcome = 'succeeded'
            ) THEN 'used'
            WHEN pc.claimed_quantity > 0 THEN 'claimed'
            ELSE 'unclaimed'
        END AS usage_status,
        (
            SELECT MAX(a.occurred_at)
            FROM promotion_code_redemption_attempt a
            WHERE a.tenant_id = pc.tenant_id
              AND a.organization_id = pc.organization_id
              AND a.code_id = pc.id
              AND a.outcome = 'succeeded'
        ) AS used_at,
        pc.created_at
    FROM promotion_code pc
    WHERE pc.tenant_id = $1
      AND pc.organization_id = $2
      AND ($3 = '%%' OR LOWER(pc.promotion_code) LIKE $3 OR LOWER(pc.code_no) LIKE $3)
      AND ($4 IS NULL OR pc.status = $4)
      AND ($5 IS NULL OR pc.code_batch_id = CAST($5 AS TEXT))
) c
WHERE ($6 IS NULL OR c.usage_status = $6)
ORDER BY c.created_at DESC, c.id DESC
LIMIT $7 OFFSET $8
"#;



const POSTGRES_APPLICATION_COUNT_SQL: &str = "SELECT COUNT(*) FROM promotion_discount_application a LEFT JOIN promotion_user_coupon uc ON uc.tenant_id = a.tenant_id AND uc.organization_id = a.organization_id AND uc.id = a.user_coupon_id WHERE a.tenant_id = $1 AND a.organization_id = $2 AND ($3 = '%%' OR LOWER(a.application_no) LIKE $3 OR LOWER(COALESCE(a.order_no, '')) LIKE $3) AND ($4 IS NULL OR a.status = $4) AND ($5 IS NULL OR uc.code_id = CAST($5 AS TEXT)) AND ($6 IS NULL OR a.user_coupon_id = CAST($6 AS TEXT)) AND ($7 IS NULL OR a.order_id = CAST($7 AS TEXT))";
const POSTGRES_APPLICATION_LIST_SQL: &str = "SELECT a.id, a.application_no, a.order_id, a.order_no, a.offer_id, a.discount_type, CAST(a.discount_amount AS TEXT) AS discount_amount, a.currency_code, a.status, a.applied_at AS applied_at, a.settled_at AS settled_at, a.released_at AS released_at, a.rolled_back_at AS rolled_back_at FROM promotion_discount_application a LEFT JOIN promotion_user_coupon uc ON uc.tenant_id = a.tenant_id AND uc.organization_id = a.organization_id AND uc.id = a.user_coupon_id WHERE a.tenant_id = $1 AND a.organization_id = $2 AND ($3 = '%%' OR LOWER(a.application_no) LIKE $3 OR LOWER(COALESCE(a.order_no, '')) LIKE $3) AND ($4 IS NULL OR a.status = $4) AND ($5 IS NULL OR uc.code_id = CAST($5 AS TEXT)) AND ($6 IS NULL OR a.user_coupon_id = CAST($6 AS TEXT)) AND ($7 IS NULL OR a.order_id = CAST($7 AS TEXT)) ORDER BY a.created_at DESC, a.id DESC LIMIT $8 OFFSET $9";



#[derive(Clone)]
pub struct PostgresPromotionAdminRepository {
    pool: PgPool,
}

impl PostgresPromotionAdminRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn bulk_disable_codes(
        &self,
        scope: &PromotionAdminScope,
        input: &PromotionCodeBulkInput,
        trace_id: String,
    ) -> Result<PromotionCodeBulkOutcome, CommerceServiceError> {
        crate::code_bulk::disable_codes_bulk(&self.pool, scope, input, &trace_id).await
    }

    pub async fn bulk_code_masks(
        &self,
        scope: &PromotionAdminScope,
        ids: &[String],
    ) -> Result<Vec<String>, CommerceServiceError> {
        let rows = sqlx::query("SELECT id, status, promotion_code FROM promotion_code WHERE tenant_id=$1 AND organization_id=$2 AND id IN (SELECT jsonb_array_elements_text($3::jsonb)) ORDER BY id")
            .bind(scope.tenant_id.to_string()).bind(scope.organization_id.to_string())
            .bind(serde_json::to_string(ids).map_err(|e| storage_error("encode bulk masks", sqlx::Error::Protocol(e.to_string())))?)
            .fetch_all(&self.pool).await.map_err(|e| storage_error("read bulk code masks", e))?;
        rows.into_iter().map(|row| serde_json::to_string(&serde_json::json!({
            "id": row.try_get::<String, _>("id").map_err(|e| decode_error("id", e))?,
            "promotion_code": row.try_get::<Option<String>, _>("promotion_code").map_err(|e| decode_error("promotion_code", e))?,
        })).map_err(|e| storage_error("encode bulk display", sqlx::Error::Protocol(e.to_string())))).collect()
    }
}

#[derive(Clone)]
pub(crate) enum AdminPool {
    Postgres(PgPool),
}

enum AdminRow {
    Postgres(PgRow),
}

impl AdminRow {
    fn i32(&self, name: &str) -> Result<i32, CommerceServiceError> {
        match self {
            Self::Postgres(row) => row.try_get(name),

        }
        .map_err(|error| decode_error(name, error))
    }

    fn i64(&self, name: &str) -> Result<i64, CommerceServiceError> {
        match self {
            Self::Postgres(row) => row.try_get(name),

        }
        .map_err(|error| decode_error(name, error))
    }

    fn string(&self, name: &str) -> Result<String, CommerceServiceError> {
        match self {
            Self::Postgres(row) => row.try_get(name),

        }
        .map_err(|error| decode_error(name, error))
    }

    fn optional_string(&self, name: &str) -> Result<Option<String>, CommerceServiceError> {
        match self {
            Self::Postgres(row) => row.try_get(name),

        }
        .map_err(|error| decode_error(name, error))
    }

    fn optional_i64(&self, name: &str) -> Result<Option<i64>, CommerceServiceError> {
        match self {
            Self::Postgres(row) => row.try_get(name),

        }
        .map_err(|error| decode_error(name, error))
    }

}

macro_rules! impl_admin_repository {
    ($repository:ty, $variant:ident) => {
        impl PromotionAdminRepositoryPort for $repository {
            fn retrieve_overview<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
            ) -> PromotionAdminFuture<'a, PromotionOverview> {
                Box::pin(async move {
                    let pool = AdminPool::$variant(self.pool.clone());
                    retrieve_overview(&pool, scope).await
                })
            }

            /// Three focused read queries, one read-only transaction. The
            /// window arrives as canonical RFC 3339 instants (the service layer
            /// already normalized and ordered it) and every window predicate is
            /// an instant comparison through `crate::timestamps::instant`.
            fn retrieve_reports<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                from: &'a str,
                to: &'a str,
            ) -> PromotionAdminFuture<'a, PromotionReport> {
                Box::pin(async move {
                    crate::reports::retrieve_reports(&self.pool, scope, from, to).await
                })
            }

            fn list_campaigns<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionCampaignItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::list_campaigns(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        query,
                    )
                    .await
                })
            }

            fn retrieve_campaign<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                campaign_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionCampaignItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::retrieve_campaign(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        campaign_id,
                    )
                    .await
                })
            }

            fn create_campaign<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                input: &'a PromotionCampaignInput,
            ) -> PromotionAdminFuture<'a, PromotionCampaignItem> {
                Box::pin(async move {
                    crate::promotion_admin_management::create_campaign(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        input,
                    )
                    .await
                })
            }

            fn update_campaign<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                campaign_id: String,
                input: &'a PromotionCampaignInput,
            ) -> PromotionAdminFuture<'a, Option<PromotionCampaignItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::update_campaign(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        campaign_id,
                        input,
                    )
                    .await
                })
            }

            fn delete_campaign<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                campaign_id: String,
            ) -> PromotionAdminFuture<'a, bool> {
                Box::pin(async move {
                    crate::promotion_admin_management::delete_campaign(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        campaign_id,
                    )
                    .await
                })
            }

            fn list_offers<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionOfferItem>> {
                Box::pin(async move {
                    let pool = AdminPool::$variant(self.pool.clone());
                    list_offers(&pool, scope, query).await
                })
            }

            fn retrieve_offer<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                offer_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionOfferItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::retrieve_offer(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        offer_id,
                    )
                    .await
                })
            }

            fn create_offer<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                input: &'a PromotionOfferInput,
            ) -> PromotionAdminFuture<'a, PromotionOfferItem> {
                Box::pin(async move {
                    crate::promotion_admin_management::create_offer(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        input,
                    )
                    .await
                })
            }

            fn update_offer<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                offer_id: String,
                input: &'a PromotionOfferInput,
            ) -> PromotionAdminFuture<'a, Option<PromotionOfferItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::update_offer(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        offer_id,
                        input,
                    )
                    .await
                })
            }

            fn update_offer_status<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                offer_id: String,
                status: &'a str,
            ) -> PromotionAdminFuture<'a, bool> {
                Box::pin(async move {
                    let pool = AdminPool::$variant(self.pool.clone());
                    update_offer_status(&pool, scope, offer_id, status).await
                })
            }

            fn delete_offer<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                offer_id: String,
            ) -> PromotionAdminFuture<'a, bool> {
                Box::pin(async move {
                    crate::promotion_admin_management::delete_offer(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        offer_id,
                    )
                    .await
                })
            }

            fn list_coupon_stocks<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionCouponStockItem>> {
                Box::pin(async move {
                    let pool = AdminPool::$variant(self.pool.clone());
                    list_coupon_stocks(&pool, scope, query).await
                })
            }

            fn create_coupon_stock<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                input: &'a PromotionCouponStockInput,
            ) -> PromotionAdminFuture<'a, PromotionCouponStockItem> {
                Box::pin(async move {
                    crate::promotion_admin_management::create_coupon_stock(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        input,
                    )
                    .await
                })
            }

            fn list_code_batches<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionCodeBatchItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::list_code_batches(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        query,
                    )
                    .await
                })
            }

            fn create_code_batch<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                input: &'a PromotionCodeBatchInput,
            ) -> PromotionAdminFuture<'a, PromotionCodeBatchItem> {
                Box::pin(async move {
                    crate::promotion_admin_management::create_code_batch(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        input,
                    )
                    .await
                })
            }

            fn list_codes<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionCodeItem>> {
                Box::pin(async move {
                    let pool = AdminPool::$variant(self.pool.clone());
                    list_codes(&pool, scope, query).await
                })
            }

            fn list_distribution_tasks<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionDistributionTaskItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::list_distribution_tasks(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        query,
                    )
                    .await
                })
            }

            fn create_distribution_task<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                input: &'a PromotionDistributionInput,
            ) -> PromotionAdminFuture<'a, PromotionDistributionTaskItem> {
                Box::pin(async move {
                    crate::promotion_admin_management::create_distribution_task(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        input,
                    )
                    .await
                })
            }

            fn list_user_coupons<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionAdminUserCouponItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::list_user_coupons(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        query,
                    )
                    .await
                })
            }

            fn list_coupon_ledger<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionCouponLedgerItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::list_coupon_ledger(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        query,
                    )
                    .await
                })
            }

            fn list_discount_applications<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionAdminListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionDiscountApplicationItem>>
            {
                Box::pin(async move {
                    let pool = AdminPool::$variant(self.pool.clone());
                    list_discount_applications(&pool, scope, query).await
                })
            }

            fn list_redemption_attempts<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                query: &'a PromotionRedemptionAttemptListQuery,
            ) -> PromotionAdminFuture<'a, PromotionAdminPage<PromotionRedemptionAttemptItem>>
            {
                Box::pin(async move {
                    crate::promotion_admin_management::list_redemption_attempts(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        query,
                    )
                    .await
                })
            }

            fn reveal_code<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                code_id: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionCodeRevealItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::reveal_code(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        code_id,
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn reveal_user_coupon_code<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                user_coupon_id: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionCodeRevealItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::reveal_user_coupon_code(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        user_coupon_id,
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn export_code_batch<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                batch_id: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionCodeExportItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::export_code_batch(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        batch_id,
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn disable_code<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                code_id: String,
                reason: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionCodeDisableItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::disable_code(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        code_id,
                        reason,
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn disable_code_batch<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                batch_id: String,
                reason: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionCodeBatchDisableItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::disable_code_batch(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        batch_id,
                        reason,
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn bulk_disable_code<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                input: &'a PromotionCodeBulkInput,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, PromotionCodeBulkOutcome> {
                Box::pin(self.bulk_disable_codes(scope, input, trace_id))
            }
            fn bulk_code_masks<'a>(&'a self, scope: &'a PromotionAdminScope, ids: &'a [String]) -> PromotionAdminFuture<'a, Vec<String>> {
                Box::pin(self.bulk_code_masks(scope, ids))
            }

            fn reissue_code<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                code_id: String,
                reason: String,
                explicit_code: Option<String>,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<CodeReissueOutcome>> {
                Box::pin(async move {
                    crate::promotion_admin_management::reissue_code(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        code_id,
                        reason,
                        explicit_code.as_deref(),
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn void_user_coupon<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                user_coupon_id: String,
                reason: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionUserCouponVoidItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::void_user_coupon(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        user_coupon_id,
                        reason,
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn extend_user_coupon<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                user_coupon_id: String,
                expires_at: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionUserCouponExtendItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::extend_user_coupon(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        user_coupon_id,
                        expires_at,
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn settle_discount_application<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                application_id: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionDiscountApplicationSettlementItem>>
            {
                Box::pin(async move {
                    crate::promotion_admin_management::settle_discount_application(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        application_id,
                        trace_id.as_str(),
                    )
                    .await
                })
            }

            fn release_discount_application<'a>(
                &'a self,
                scope: &'a PromotionAdminScope,
                application_id: String,
                reason: String,
                trace_id: String,
            ) -> PromotionAdminFuture<'a, Option<PromotionDiscountApplicationReleaseItem>> {
                Box::pin(async move {
                    crate::promotion_admin_management::release_discount_application(
                        &AdminPool::$variant(self.pool.clone()),
                        scope,
                        application_id,
                        reason,
                        trace_id.as_str(),
                    )
                    .await
                })
            }
        }
    };
}

impl_admin_repository!(PostgresPromotionAdminRepository, Postgres);

async fn retrieve_overview(
    pool: &AdminPool,
    scope: &PromotionAdminScope,
) -> Result<PromotionOverview, CommerceServiceError> {
    let row = match pool {
        AdminPool::Postgres(pool) => AdminRow::Postgres(
            sqlx::query(POSTGRES_OVERVIEW_SQL)
                .bind(scope.tenant_id.to_string())
                .bind(scope.organization_id.to_string())
                .fetch_one(pool)
                .await
                .map_err(|error| storage_error("retrieve promotion overview", error))?,
        ),
    };
    Ok(PromotionOverview {
        total_offers: row.i64("total_offers")?,
        active_offers: row.i64("active_offers")?,
        total_coupon_stock: row.i64("total_coupon_stock")?,
        available_coupons: row.i64("available_coupons")?,
        claimed_coupons: row.i64("claimed_coupons")?,
        redeemed_coupons: row.i64("redeemed_coupons")?,
        active_codes: row.i64("active_codes")?,
        discount_application_count: row.i64("discount_application_count")?,
    })
}

async fn list_offers(
    pool: &AdminPool,
    scope: &PromotionAdminScope,
    query: &PromotionAdminListQuery,
) -> Result<PromotionAdminPage<PromotionOfferItem>, CommerceServiceError> {
    let (total_items, rows) = query_page(
        pool,
        scope,
        query,
        POSTGRES_OFFER_COUNT_SQL,
        POSTGRES_OFFER_LIST_SQL,
        "list promotion offers",
    )
    .await?;
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(PromotionOfferItem {
                id: row.string("id")?,
                campaign_id: row.optional_string("campaign_id")?,

                offer_no: row.string("offer_no")?,
                offer_code: row.optional_string("offer_code")?,
                offer_type: row.string("offer_type")?,
                audience_scope: row.string("audience_scope")?,
                redemption_scope: row.string("redemption_scope")?,
                redemption_organization_ids: parse_scope_string_list(
                    &row.string("redemption_organization_ids_json")?,
                )?,
                redemption_city_codes: parse_scope_string_list(
                    &row.string("redemption_city_codes_json")?,
                )?,
                combinability: row.string("combinability")?,
                goods_scope: row.string("goods_scope")?,
                display_name: row.string("display_name")?,
                description: row.optional_string("description")?,
                priority: row.i32("priority")?,
                starts_at: row.string("starts_at")?,
                ends_at: row.optional_string("ends_at")?,
                status: row.string("status")?,
                discount_type: row.optional_string("discount_type")?,
                discount_value: row.optional_string("discount_value")?,
                minimum_amount: row.optional_string("minimum_amount")?,
                maximum_discount_amount: row.optional_string("maximum_discount_amount")?,
                currency_code: row.optional_string("currency_code")?,
                coupon_benefit: crate::coupon_benefit::parse_admin_coupon_benefit(
                    row.optional_string("rule_json")?.as_deref(),
                )?,
                version: row.i64("version")?,
                updated_at: row.string("updated_at")?,
            })
        })
        .collect::<Result<Vec<_>, CommerceServiceError>>()?;
    Ok(PromotionAdminPage { items, total_items })
}

fn parse_scope_string_list(raw: &str) -> Result<Vec<String>, CommerceServiceError> {
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Vec<String>>(raw).map_err(|error| {
        CommerceServiceError::storage(format!("invalid offer redemption scope JSON: {error}"))
    })
}

async fn list_coupon_stocks(
    pool: &AdminPool,
    scope: &PromotionAdminScope,
    query: &PromotionAdminListQuery,
) -> Result<PromotionAdminPage<PromotionCouponStockItem>, CommerceServiceError> {
    let (total_items, rows) = query_page(
        pool,
        scope,
        query,
        POSTGRES_STOCK_COUNT_SQL,
        POSTGRES_STOCK_LIST_SQL,
        "list promotion coupon stocks",
    )
    .await?;
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(PromotionCouponStockItem {
                id: row.string("id")?,
                offer_id: row.string("offer_id")?,
                stock_no: row.string("stock_no")?,
                stock_type: row.string("stock_type")?,
                code_issue_mode: row.string("code_issue_mode")?,
                total_quantity: row.i64("total_quantity")?,
                available_quantity: row.i64("available_quantity")?,
                claimed_quantity: row.i64("claimed_quantity")?,
                redeemed_quantity: row.i64("redeemed_quantity")?,
                locked_quantity: row.i64("locked_quantity")?,
                per_user_limit: row.i32("per_user_limit")?,
                claim_starts_at: row.optional_string("claim_starts_at")?,
                claim_ends_at: row.optional_string("claim_ends_at")?,
                status: row.string("status")?,
                budget_amount_minor: row.optional_i64("budget_amount_minor")?,
                budget_available_minor: row.optional_i64("budget_available_minor")?,
                budget_reserved_minor: row.optional_i64("budget_reserved_minor")?,
                budget_used_minor: row.optional_i64("budget_used_minor")?,
            })
        })
        .collect::<Result<Vec<_>, CommerceServiceError>>()?;
    Ok(PromotionAdminPage { items, total_items })
}

async fn list_codes(
    pool: &AdminPool,
    scope: &PromotionAdminScope,
    query: &PromotionAdminListQuery,
) -> Result<PromotionAdminPage<PromotionCodeItem>, CommerceServiceError> {
    if query.offer_id.is_some() || query.batch_no.is_some() {
        let AdminPool::Postgres(pool) = pool;
        return crate::code_bulk::list_pool_codes(pool, scope, query).await;
    }
    let search = query.search_pattern();
    let (total_items, rows) = match pool {
        AdminPool::Postgres(pool) => {
            let total_items =
                sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(POSTGRES_CODE_COUNT_SQL))
                    .bind(scope.tenant_id.to_string())
                    .bind(scope.organization_id.to_string())
                    .bind(&search)
                    .bind(query.status.as_deref())
                    .bind(query.code_batch_id)
                    .bind(query.usage_status.as_deref())
                    .fetch_one(pool)
                    .await
                    .map_err(|error| storage_error("list promotion codes", error))?;
            let rows: Vec<AdminRow> = sqlx::query(sqlx::AssertSqlSafe(POSTGRES_CODE_LIST_SQL))
                .bind(scope.tenant_id.to_string())
                .bind(scope.organization_id.to_string())
                .bind(&search)
                .bind(query.status.as_deref())
                .bind(query.code_batch_id)
                .bind(query.usage_status.as_deref())
                .bind(query.page_size)
                .bind(query.offset())
                .fetch_all(pool)
                .await
                .map_err(|error| storage_error("list promotion codes", error))?
                .into_iter()
                .map(AdminRow::Postgres)
                .collect();
            (total_items, rows)
        }
};
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(PromotionCodeItem {
                id: row.string("id")?,
                stock_id: row.string("stock_id")?,
                offer_id: row.string("offer_id")?,
                code_no: row.string("code_no")?,
                // The admin console masks the value for display but copies and
                // exports it, so the wire value must be the full code. Masking
                // here makes "copy full code" copy the masked text.
                promotion_code: row.string("promotion_code")?,
                code_type: row.string("code_type")?,
                max_claims: row.i32("max_claims")?,
                claimed_quantity: row.i32("claimed_quantity")?,
                starts_at: row.optional_string("starts_at")?,
                expires_at: row.optional_string("expires_at")?,
                status: row.string("status")?,
                usage_status: row.string("usage_status")?,
                used_at: row.optional_string("used_at")?,
            })
        })
        .collect::<Result<Vec<_>, CommerceServiceError>>()?;
    Ok(PromotionAdminPage { items, total_items })
}

/// Lists discount applications, optionally narrowed to one code, user coupon,
/// or order.
///
/// The three filters are bound equality predicates on raw columns (never a
/// function over the column), so the planner can still use the existing
/// indexes: `idx_promotion_discount_application_order` serves `order_id`,
/// and `code_id`/`user_coupon_id` resolve through the
/// `promotion_user_coupon` primary key on the same tenant. Without a caller
/// sort the page is `created_at DESC, id DESC`: the newest application leads
/// and the id tiebreaker keeps equal timestamps deterministic across pages.
/// `code_id` is not a column on this table 鈥?the application records the user
/// coupon, and the coupon records the code that produced it 鈥?so the filter is
/// expressed as an equality on the joined coupon, not as a second denormalized
/// column. Tenant/organization scoping keeps the platform sentinel semantics of
/// every other admin list (`organization_id = '0'`).
async fn list_discount_applications(
    pool: &AdminPool,
    scope: &PromotionAdminScope,
    query: &PromotionAdminListQuery,
) -> Result<PromotionAdminPage<PromotionDiscountApplicationItem>, CommerceServiceError> {
    let search = query.search_pattern();
    let (total_items, rows) = match pool {
        AdminPool::Postgres(pool) => {
            let total_items =
                sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(POSTGRES_APPLICATION_COUNT_SQL))
                    .bind(scope.tenant_id.to_string())
                    .bind(scope.organization_id.to_string())
                    .bind(&search)
                    .bind(query.status.as_deref())
                    .bind(query.code_id.as_deref())
                    .bind(query.user_coupon_id.as_deref())
                    .bind(query.order_id.as_deref())
                    .fetch_one(pool)
                    .await
                    .map_err(|error| {
                        storage_error("list promotion discount applications", error)
                    })?;
            let rows: Vec<AdminRow> =
                sqlx::query(sqlx::AssertSqlSafe(POSTGRES_APPLICATION_LIST_SQL))
                    .bind(scope.tenant_id.to_string())
                    .bind(scope.organization_id.to_string())
                    .bind(&search)
                    .bind(query.status.as_deref())
                    .bind(query.code_id.as_deref())
                    .bind(query.user_coupon_id.as_deref())
                    .bind(query.order_id.as_deref())
                    .bind(query.page_size)
                    .bind(query.offset())
                    .fetch_all(pool)
                    .await
                    .map_err(|error| storage_error("list promotion discount applications", error))?
                    .into_iter()
                    .map(AdminRow::Postgres)
                    .collect();
            (total_items, rows)
        }
    };
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(PromotionDiscountApplicationItem {
                id: row.string("id")?,
                application_no: row.string("application_no")?,
                order_id: row.string("order_id")?,
                order_no: row.optional_string("order_no")?,
                offer_id: row.string("offer_id")?,
                discount_type: row.string("discount_type")?,
                discount_amount: row.string("discount_amount")?,
                currency_code: row.string("currency_code")?,
                status: row.string("status")?,
                applied_at: row.string("applied_at")?,
                settled_at: row.optional_string("settled_at")?,
                released_at: row.optional_string("released_at")?,
                rolled_back_at: row.optional_string("rolled_back_at")?,
            })
        })
        .collect::<Result<Vec<_>, CommerceServiceError>>()?;
    Ok(PromotionAdminPage { items, total_items })
}

async fn query_page(
    pool: &AdminPool,
    scope: &PromotionAdminScope,
    query: &PromotionAdminListQuery,
    postgres_count_sql: &str,
    postgres_list_sql: &str,
    operation: &str,
) -> Result<(i64, Vec<AdminRow>), CommerceServiceError> {
    let search = query.search_pattern();
    match pool {
        AdminPool::Postgres(pool) => {
            let total_items = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(postgres_count_sql))
                .bind(scope.tenant_id.to_string())
                .bind(scope.organization_id.to_string())
                .bind(&search)
                .bind(query.status.as_deref())
                .fetch_one(pool)
                .await
                .map_err(|error| storage_error(operation, error))?;
            let rows = sqlx::query(sqlx::AssertSqlSafe(postgres_list_sql))
                .bind(scope.tenant_id.to_string())
                .bind(scope.organization_id.to_string())
                .bind(&search)
                .bind(query.status.as_deref())
                .bind(query.page_size)
                .bind(query.offset())
                .fetch_all(pool)
                .await
                .map_err(|error| storage_error(operation, error))?
                .into_iter()
                .map(AdminRow::Postgres)
                .collect();
            Ok((total_items, rows))
        }
}
}

async fn update_offer_status(
    pool: &AdminPool,
    scope: &PromotionAdminScope,
    offer_id: String,
    status: &str,
) -> Result<bool, CommerceServiceError> {
    let affected = match pool {
        AdminPool::Postgres(pool) => sqlx::query("UPDATE promotion_offer SET status = $1, version = version + 1, updated_at = TO_CHAR(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS') WHERE id = $2 AND tenant_id = $3 AND organization_id = $4")
            .bind(status)
            .bind(offer_id)
            .bind(scope.tenant_id.to_string())
            .bind(scope.organization_id.to_string())
            .execute(pool)
            .await
            .map_err(|error| storage_error("update promotion offer status", error))?
            .rows_affected(),
    };
    Ok(affected == 1)
}

pub(crate) fn storage_error(context: &str, error: sqlx::Error) -> CommerceServiceError {
    CommerceServiceError::storage(format!("{context}: {error}"))
}

pub(crate) fn decode_error(column: &str, error: sqlx::Error) -> CommerceServiceError {
    CommerceServiceError::storage(format!("decode promotion admin column {column}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{
        POSTGRES_APPLICATION_COUNT_SQL, POSTGRES_APPLICATION_LIST_SQL, POSTGRES_CODE_COUNT_SQL,
        POSTGRES_CODE_LIST_SQL, POSTGRES_OFFER_LIST_SQL, POSTGRES_STOCK_LIST_SQL,
    };

    #[test]
    fn admin_record_lists_default_to_newest_first_with_an_id_tiebreaker() {
        // Offers used to lead with their admin priority, and applications with
        // their applied time. A caller that passes no sort must instead see the
        // newest record first: created_at leads and id breaks second-resolution
        // ties so offset pages stay continuous.
        assert!(POSTGRES_OFFER_LIST_SQL.contains(
            "AND ($4 IS NULL OR o.status = $4) ORDER BY o.created_at DESC, o.id DESC LIMIT $5 OFFSET $6"
        ));
        assert!(POSTGRES_STOCK_LIST_SQL.contains(
            "AND ($4 IS NULL OR s.status = $4) ORDER BY s.created_at DESC, s.id DESC LIMIT $5 OFFSET $6"
        ));
        assert!(POSTGRES_CODE_LIST_SQL.contains(
            "WHERE ($6 IS NULL OR c.usage_status = $6)\nORDER BY c.created_at DESC, c.id DESC\nLIMIT $7 OFFSET $8"
        ));
        assert!(POSTGRES_APPLICATION_LIST_SQL
            .contains("ORDER BY a.created_at DESC, a.id DESC LIMIT $8 OFFSET $9"));
        assert!(!POSTGRES_OFFER_LIST_SQL.contains("o.priority DESC"));
        assert!(!POSTGRES_APPLICATION_LIST_SQL.contains("a.applied_at DESC"));

        // The offer_id/batch_no pool branches share the same default order.
        let bulk = include_str!("code_bulk.rs");
        assert!(bulk.contains("ORDER BY p.created_at DESC, p.id DESC LIMIT "));
        assert!(bulk.contains("ORDER BY created_at DESC, id DESC LIMIT "));
    }

    #[test]
    fn discount_application_list_filters_by_code_user_coupon_and_order() {
        for sql in [
            POSTGRES_APPLICATION_COUNT_SQL,
            POSTGRES_APPLICATION_LIST_SQL,
        ] {
            // Scoping keeps the sentinel semantics of every admin list: the
            // organization predicate is the scope value (`0` = platform).
            assert!(sql.contains("a.tenant_id = $1"));
            assert!(sql.contains("a.organization_id = $2"));
            // The pre-existing q/status behaviour is unchanged.
            assert!(sql.contains("($3 = '%%'"));
            assert!(sql.contains("($4 IS NULL OR a.status = $4)"));
            // The three new filters are bound equality predicates.
            assert!(sql.contains("($5 IS NULL OR uc.code_id = CAST($5 AS TEXT))"));
            assert!(sql.contains("($6 IS NULL OR a.user_coupon_id = CAST($6 AS TEXT))"));
            assert!(sql.contains("($7 IS NULL OR a.order_id = CAST($7 AS TEXT))"));
            // Predicates stay on raw columns so the existing indexes remain usable.
            assert!(!sql.contains("LOWER(a.order_id)"));
            assert!(!sql.contains("LOWER(a.user_coupon_id)"));
            assert!(!sql.contains("LOWER(uc.code_id)"));
        }
        // `promotion_discount_application` has no `code_id` column: the filter
        // resolves through the user coupon that recorded the applied code.
        assert!(POSTGRES_APPLICATION_LIST_SQL.contains(
            "LEFT JOIN promotion_user_coupon uc ON uc.tenant_id = a.tenant_id AND uc.organization_id = a.organization_id AND uc.id = a.user_coupon_id"
        ));
        assert!(POSTGRES_APPLICATION_LIST_SQL.contains("ORDER BY a.created_at DESC, a.id DESC"));
        assert!(POSTGRES_APPLICATION_LIST_SQL.contains("LIMIT $8 OFFSET $9"));
    }

    #[test]
    fn discount_application_list_binds_every_filter_on_both_queries() {
        let source = include_str!("promotion_admin.rs");
        let start = source
            .find("async fn list_discount_applications")
            .expect("discount application list");
        let rest = &source[start..];
        let body = &rest[..rest.find("\nasync fn query_page").unwrap_or(rest.len())];

        // The count and the page must bind the identical filter set, otherwise a
        // page can disagree with its own total.
        assert_eq!(body.matches(".bind(query.code_id.as_deref())").count(), 2);
        assert_eq!(
            body.matches(".bind(query.user_coupon_id.as_deref())")
                .count(),
            2
        );
        assert_eq!(body.matches(".bind(query.order_id.as_deref())").count(), 2);
        assert_eq!(body.matches(".bind(query.status.as_deref())").count(), 2);
        assert_eq!(body.matches(".bind(&search)").count(), 2);
        // New filters are bound, never interpolated into the SQL text.
        assert!(!body.contains("format!(\"{}\", query.code_id"));
    }

    #[test]
    fn code_list_derives_usage_from_the_attempt_ledger() {
        // Usage is evidence-backed: the append-only redemption attempt ledger is
        // the only table that records when a code was actually redeemed, and its
        // `(tenant_id, code_id, occurred_at DESC)` index serves both lookups.
        assert!(POSTGRES_CODE_LIST_SQL.contains("FROM promotion_code pc"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("a.tenant_id = pc.tenant_id"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("a.organization_id = pc.organization_id"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("a.code_id = pc.id"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("a.outcome = 'succeeded'"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("MAX(a.occurred_at)"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("AS usage_status"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("AS used_at"));
        // A claimed-but-never-redeemed code is still distinct from an unclaimed one.
        assert!(POSTGRES_CODE_LIST_SQL.contains("WHEN pc.claimed_quantity > 0 THEN 'claimed'"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("ELSE 'unclaimed'"));
        // Predicates stay on raw columns so the primary-key/tenant lookup stays indexed.
        assert!(!POSTGRES_CODE_LIST_SQL.contains("LOWER(a.code_id)"));
        // Existing paging and scoping behaviour is unchanged.
        assert!(POSTGRES_CODE_LIST_SQL.contains("pc.organization_id = $2"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("WHERE ($6 IS NULL OR c.usage_status = $6)"));
        assert!(POSTGRES_CODE_LIST_SQL.contains("LIMIT $7 OFFSET $8"));
        // The count mirrors the same closed usage vocabulary so a page never
        // disagrees with its own total.
        for derived in ["$6 = 'used'", "$6 = 'claimed'", "$6 = 'unclaimed'"] {
            assert!(
                POSTGRES_CODE_COUNT_SQL.contains(derived),
                "code count is missing {derived}"
            );
        }

        // The mapper must decode both derived columns; a silently missing field
        // would surface as an empty usage column in the admin console.
        let source = include_str!("promotion_admin.rs");
        let start = source.find("async fn list_codes(").expect("list_codes");
        let rest = &source[start..];
        let body = &rest[..rest
            .find("\nasync fn list_distribution_tasks")
            .unwrap_or(rest.len())];
        assert!(body.contains("usage_status: row.string(\"usage_status\")?"));
        assert!(body.contains("used_at: row.optional_string(\"used_at\")?"));
    }

    #[test]
    fn coupon_stock_reads_left_join_the_budget_account_snapshot() {
        let join = "LEFT JOIN promotion_budget_account b ON b.tenant_id = s.tenant_id AND b.organization_id = s.organization_id AND b.stock_id = s.id";
        let columns = [
            "b.total_amount_minor AS budget_amount_minor",
            "b.available_amount_minor AS budget_available_minor",
            "b.reserved_amount_minor AS budget_reserved_minor",
            "b.used_amount_minor AS budget_used_minor",
        ];

        // List: one row per stock (the join key is `uk_pba_stock`), the
        // existing ordering/filters and organization scoping stay untouched.
        assert!(POSTGRES_STOCK_LIST_SQL.contains(join));
        for &column in &columns {
            assert!(
                POSTGRES_STOCK_LIST_SQL.contains(column),
                "stock list is missing {column}"
            );
        }
        assert!(POSTGRES_STOCK_LIST_SQL.contains("s.organization_id = $2"));
        assert!(POSTGRES_STOCK_LIST_SQL.contains("($3 = '%%' OR LOWER(s.stock_no) LIKE $3)"));
        assert!(POSTGRES_STOCK_LIST_SQL.contains("($4 IS NULL OR s.status = $4)"));
        assert!(POSTGRES_STOCK_LIST_SQL
            .contains("ORDER BY s.created_at DESC, s.id DESC LIMIT $5 OFFSET $6"));

        // Retrieve: same join, still scoped by id + tenant + organization.
        let management = include_str!("promotion_admin_management.rs");
        let start = management
            .find("async fn retrieve_stock")
            .expect("retrieve_stock");
        let rest = &management[start..];
        let body = &rest[..rest
            .find("\npub(crate) async fn list_code_batches")
            .unwrap_or(rest.len())];
        assert!(body.contains(join));
        for &column in &columns {
            assert!(
                body.contains(column),
                "retrieve_stock is missing {column}"
            );
        }
        assert!(body.contains("WHERE s.id=$1 AND s.tenant_id=$2 AND s.organization_id=$3"));

        // The shared mapper decodes all four optional minor amounts.
        let map_start = management.find("fn map_stock").expect("map_stock");
        let map_rest = &management[map_start..];
        let map_body = &map_rest[..map_rest
            .find("\nfn map_code_batch")
            .unwrap_or(map_rest.len())];
        for field in [
            "budget_amount_minor",
            "budget_available_minor",
            "budget_reserved_minor",
            "budget_used_minor",
        ] {
            assert!(
                map_body.contains(&format!("row.optional_i64(\"{field}\")?")),
                "map_stock is missing {field}"
            );
        }
    }
}
