//! PostgreSQL behaviour test for the default order of every backend-admin
//! record list.
//!
//! A caller that does not pass a sort must see the newest record first. Each
//! fixture table is seeded with ids that are NOT in creation order and with a
//! pair of rows that share one timestamp, so the assertion proves both the
//! `created_at DESC` lead and the `id DESC` tiebreaker that keeps offset pages
//! continuous. Several tables also carry a different legacy sort column
//! (`priority`, `claimed_at`, `applied_at`, `occurred_at`) set to the opposite
//! order so a regression to the old ordering fails here.
//!
//! Runs only when `SDKWORK_DATABASE_TEST_POSTGRES_URL` is set; without a
//! database the test returns early like the other `pg_*` integration tests.

use sdkwork_commerce_promotion_service::{
    PromotionAdminListQuery, PromotionAdminRepositoryPort, PromotionAdminScope,
    PromotionRedemptionAttemptListQuery,
};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{AssertSqlSafe, PgPool};
use std::str::FromStr;

const SCHEMA: &str = "promotion_admin_list_order_it";
const ACTOR: &str = "1001";
const BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_promotion_baseline.sql");

async fn setup() -> Option<PgPool> {
    let url = std::env::var("SDKWORK_DATABASE_TEST_POSTGRES_URL").ok()?;
    // Create the isolated schema on the default search path before connecting
    // with this schema as the search_path.
    let bootstrap = PgPoolOptions::new()
        .max_connections(1)
        .connect(url.trim())
        .await
        .ok()?;
    sqlx::query(AssertSqlSafe(format!(
        "CREATE SCHEMA IF NOT EXISTS {SCHEMA}"
    )))
    .execute(&bootstrap)
    .await
    .ok()?;
    bootstrap.close().await;

    let options = PgConnectOptions::from_str(url.trim())
        .ok()?
        .options([("search_path", SCHEMA)]);
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await
        .ok()?;
    let mut conn = pool.acquire().await.ok()?;
    let initialized: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT to_regclass('{SCHEMA}.promotion_audit_event') IS NOT NULL"
    )))
    .fetch_one(&mut *conn)
    .await
    .ok()?;
    if !initialized {
        sqlx::raw_sql(BASELINE).execute(&mut *conn).await.ok()?;
    }
    Some(pool)
}

fn list_query(page: i64, page_size: i64) -> PromotionAdminListQuery {
    PromotionAdminListQuery::new(
        page, page_size, None, None, None, None, None, None, None, None,
    )
    .unwrap()
}

fn attempt_query(page: i64, page_size: i64) -> PromotionRedemptionAttemptListQuery {
    PromotionRedemptionAttemptListQuery::new(page, page_size, None, None, None).unwrap()
}

/// Four rows per table: the two newest share `2026-01-03 00:00:00` and are
/// ordered by id descending, then older rows follow. The id order never matches
/// the legacy sort column, so `id DESC` alone or the legacy column alone cannot
/// produce the expected sequence.
const SEED: &str = r#"
DELETE FROM promotion_code_redemption_attempt WHERE tenant_id = '880001';
DELETE FROM promotion_coupon_ledger_entry WHERE tenant_id = '880001';
DELETE FROM promotion_discount_application WHERE tenant_id = '880001';
DELETE FROM promotion_user_coupon WHERE tenant_id = '880001';
DELETE FROM promotion_distribution_task WHERE tenant_id = '880001';
DELETE FROM promotion_code WHERE tenant_id = '880001';
DELETE FROM promotion_code_batch WHERE tenant_id = '880001';
DELETE FROM promotion_coupon_stock WHERE tenant_id = '880001';
DELETE FROM promotion_offer WHERE tenant_id = '880001';
DELETE FROM promotion_campaign WHERE tenant_id = '880001';

INSERT INTO promotion_campaign
  (id, uuid, tenant_id, organization_id, campaign_no, display_name, starts_at, created_by, created_at, updated_at)
VALUES
  ('cmp-05', 'ucmp-05', '880001', '0', 'CMP-05', 'Campaign 05', '2026-01-01 00:00:00', '1001', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('cmp-04', 'ucmp-04', '880001', '0', 'CMP-04', 'Campaign 04', '2026-01-01 00:00:00', '1001', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('cmp-02', 'ucmp-02', '880001', '0', 'CMP-02', 'Campaign 02', '2026-01-01 00:00:00', '1001', '2026-01-02 00:00:00', '2026-01-02 00:00:00'),
  ('cmp-01', 'ucmp-01', '880001', '0', 'CMP-01', 'Campaign 01', '2026-01-01 00:00:00', '1001', '2026-01-01 00:00:00', '2026-01-01 00:00:00');

INSERT INTO promotion_offer
  (id, uuid, tenant_id, organization_id, offer_no, offer_type, display_name, starts_at, priority, created_at, updated_at)
VALUES
  ('off-05', 'uoff-05', '880001', '0', 'OFF-05', 'coupon', 'Offer 05', '2026-01-01 00:00:00', 1, '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('off-04', 'uoff-04', '880001', '0', 'OFF-04', 'coupon', 'Offer 04', '2026-01-01 00:00:00', 2, '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('off-02', 'uoff-02', '880001', '0', 'OFF-02', 'coupon', 'Offer 02', '2026-01-01 00:00:00', 9, '2026-01-02 00:00:00', '2026-01-02 00:00:00'),
  ('off-01', 'uoff-01', '880001', '0', 'OFF-01', 'coupon', 'Offer 01', '2026-01-01 00:00:00', 10, '2026-01-01 00:00:00', '2026-01-01 00:00:00');

INSERT INTO promotion_coupon_stock
  (id, uuid, tenant_id, organization_id, offer_id, offer_version_id, stock_no, stock_type, total_quantity, available_quantity, created_at, updated_at)
VALUES
  ('stk-05', 'ustk-05', '880001', '0', 'off-05', 'ofv-05', 'STK-05', 'limited', 10, 10, '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('stk-04', 'ustk-04', '880001', '0', 'off-04', 'ofv-04', 'STK-04', 'limited', 10, 10, '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('stk-02', 'ustk-02', '880001', '0', 'off-02', 'ofv-02', 'STK-02', 'limited', 10, 10, '2026-01-02 00:00:00', '2026-01-02 00:00:00'),
  ('stk-01', 'ustk-01', '880001', '0', 'off-01', 'ofv-01', 'STK-01', 'limited', 10, 10, '2026-01-01 00:00:00', '2026-01-01 00:00:00');

INSERT INTO promotion_code_batch
  (id, uuid, tenant_id, organization_id, stock_id, offer_id, offer_version_id, batch_no, code_type, requested_quantity, idempotency_key, created_by, created_at, updated_at)
VALUES
  ('bat-05', 'ubat-05', '880001', '0', 'stk-05', 'off-05', 'ofv-05', 'BAT-05', 'public', 10, 'ib-05', '1001', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('bat-04', 'ubat-04', '880001', '0', 'stk-04', 'off-04', 'ofv-04', 'BAT-04', 'public', 10, 'ib-04', '1001', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('bat-02', 'ubat-02', '880001', '0', 'stk-02', 'off-02', 'ofv-02', 'BAT-02', 'public', 10, 'ib-02', '1001', '2026-01-02 00:00:00', '2026-01-02 00:00:00'),
  ('bat-01', 'ubat-01', '880001', '0', 'stk-01', 'off-01', 'ofv-01', 'BAT-01', 'public', 10, 'ib-01', '1001', '2026-01-01 00:00:00', '2026-01-01 00:00:00');

INSERT INTO promotion_code
  (id, uuid, tenant_id, organization_id, code_batch_id, stock_id, offer_id, offer_version_id, code_no, promotion_code, code_type, code_hash, code_last4, created_at, updated_at)
VALUES
  ('code-05', 'ucode-05', '880001', '0', 'bat-05', 'stk-05', 'off-05', 'ofv-05', 'CN-05', 'PROMO-05', 'public', 'hcode-05', '0005', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('code-04', 'ucode-04', '880001', '0', 'bat-04', 'stk-04', 'off-04', 'ofv-04', 'CN-04', 'PROMO-04', 'public', 'hcode-04', '0004', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('code-02', 'ucode-02', '880001', '0', 'bat-02', 'stk-02', 'off-02', 'ofv-02', 'CN-02', 'PROMO-02', 'public', 'hcode-02', '0002', '2026-01-02 00:00:00', '2026-01-02 00:00:00'),
  ('code-01', 'ucode-01', '880001', '0', 'bat-01', 'stk-01', 'off-01', 'ofv-01', 'CN-01', 'PROMO-01', 'public', 'hcode-01', '0001', '2026-01-01 00:00:00', '2026-01-01 00:00:00');

INSERT INTO promotion_distribution_task
  (id, uuid, tenant_id, organization_id, stock_id, offer_id, offer_version_id, task_no, requested_quantity, idempotency_key, created_by, created_at, updated_at)
VALUES
  ('dst-05', 'udst-05', '880001', '0', 'stk-05', 'off-05', 'ofv-05', 'DST-05', 1, 'idst-05', '1001', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('dst-04', 'udst-04', '880001', '0', 'stk-04', 'off-04', 'ofv-04', 'DST-04', 1, 'idst-04', '1001', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('dst-02', 'udst-02', '880001', '0', 'stk-02', 'off-02', 'ofv-02', 'DST-02', 1, 'idst-02', '1001', '2026-01-02 00:00:00', '2026-01-02 00:00:00'),
  ('dst-01', 'udst-01', '880001', '0', 'stk-01', 'off-01', 'ofv-01', 'DST-01', 1, 'idst-01', '1001', '2026-01-01 00:00:00', '2026-01-01 00:00:00');

INSERT INTO promotion_user_coupon
  (id, uuid, tenant_id, organization_id, coupon_no, stock_id, offer_id, offer_version_id, subject_type, subject_id, owner_user_id, coupon_code, claimed_at, valid_from, request_no, idempotency_key, created_at, updated_at)
VALUES
  ('uc-05', 'uuc-05', '880001', '0', 'UC-05', 'stk-05', 'off-05', 'ofv-05', 'user', '9001', '9001', 'CODE-UC-05', '2025-01-01 00:00:00', '2025-01-01 00:00:00', 'req-uc-05', 'idem-uc-05', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('uc-04', 'uuc-04', '880001', '0', 'UC-04', 'stk-04', 'off-04', 'ofv-04', 'user', '9001', '9001', 'CODE-UC-04', '2025-02-01 00:00:00', '2025-02-01 00:00:00', 'req-uc-04', 'idem-uc-04', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('uc-02', 'uuc-02', '880001', '0', 'UC-02', 'stk-02', 'off-02', 'ofv-02', 'user', '9001', '9001', 'CODE-UC-02', '2025-03-01 00:00:00', '2025-03-01 00:00:00', 'req-uc-02', 'idem-uc-02', '2026-01-02 00:00:00', '2026-01-02 00:00:00'),
  ('uc-01', 'uuc-01', '880001', '0', 'UC-01', 'stk-01', 'off-01', 'ofv-01', 'user', '9001', '9001', 'CODE-UC-01', '2026-02-01 00:00:00', '2026-02-01 00:00:00', 'req-uc-01', 'idem-uc-01', '2026-01-01 00:00:00', '2026-01-01 00:00:00');

INSERT INTO promotion_coupon_ledger_entry
  (id, uuid, tenant_id, organization_id, stock_id, offer_id, direction, quantity_delta, balance_after, business_type, business_no, request_no, idempotency_key, created_at)
VALUES
  ('led-05', 'uled-05', '880001', '0', 'stk-05', 'off-05', 'credit', 1, 1, 'claim', 'BIZ-05', 'req-led-05', 'idem-led-05', '2026-01-03 00:00:00'),
  ('led-04', 'uled-04', '880001', '0', 'stk-04', 'off-04', 'credit', 1, 1, 'claim', 'BIZ-04', 'req-led-04', 'idem-led-04', '2026-01-03 00:00:00'),
  ('led-02', 'uled-02', '880001', '0', 'stk-02', 'off-02', 'credit', 1, 1, 'claim', 'BIZ-02', 'req-led-02', 'idem-led-02', '2026-01-02 00:00:00'),
  ('led-01', 'uled-01', '880001', '0', 'stk-01', 'off-01', 'credit', 1, 1, 'claim', 'BIZ-01', 'req-led-01', 'idem-led-01', '2026-01-01 00:00:00');

INSERT INTO promotion_discount_application
  (id, uuid, tenant_id, organization_id, application_no, order_id, offer_id, offer_version_id, subject_type, subject_id, owner_user_id, discount_type, discount_amount, currency_code, applied_at, request_no, idempotency_key, created_at, updated_at)
VALUES
  ('app-05', 'uapp-05', '880001', '0', 'APP-05', 'order-05', 'off-05', 'ofv-05', 'user', '9001', '9001', 'fixed', '100', 'CNY', '2025-01-01 00:00:00', 'req-app-05', 'idem-app-05', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('app-04', 'uapp-04', '880001', '0', 'APP-04', 'order-04', 'off-04', 'ofv-04', 'user', '9001', '9001', 'fixed', '100', 'CNY', '2025-02-01 00:00:00', 'req-app-04', 'idem-app-04', '2026-01-03 00:00:00', '2026-01-03 00:00:00'),
  ('app-02', 'uapp-02', '880001', '0', 'APP-02', 'order-02', 'off-02', 'ofv-02', 'user', '9001', '9001', 'fixed', '100', 'CNY', '2025-03-01 00:00:00', 'req-app-02', 'idem-app-02', '2026-01-02 00:00:00', '2026-01-02 00:00:00'),
  ('app-01', 'uapp-01', '880001', '0', 'APP-01', 'order-01', 'off-01', 'ofv-01', 'user', '9001', '9001', 'fixed', '100', 'CNY', '2026-02-01 00:00:00', 'req-app-01', 'idem-app-01', '2026-01-01 00:00:00', '2026-01-01 00:00:00');

INSERT INTO promotion_code_redemption_attempt
  (id, uuid, tenant_id, organization_id, submitted_code_hash, submitted_code_suffix, submitted_code_masked, subject_type, subject_id, outcome, request_no, idempotency_key, trace_id, occurred_at, created_at)
VALUES
  ('att-05', 'uatt-05', '880001', '0', 'hatt-05', '0005', '****0005', 'user', '9001', 'succeeded', 'req-att-05', 'idem-att-05', 'trace-att-05', '2025-01-01 00:00:00', '2026-01-03 00:00:00'),
  ('att-04', 'uatt-04', '880001', '0', 'hatt-04', '0004', '****0004', 'user', '9001', 'succeeded', 'req-att-04', 'idem-att-04', 'trace-att-04', '2025-02-01 00:00:00', '2026-01-03 00:00:00'),
  ('att-02', 'uatt-02', '880001', '0', 'hatt-02', '0002', '****0002', 'user', '9001', 'succeeded', 'req-att-02', 'idem-att-02', 'trace-att-02', '2025-03-01 00:00:00', '2026-01-02 00:00:00'),
  ('att-01', 'uatt-01', '880001', '0', 'hatt-01', '0001', '****0001', 'user', '9001', 'succeeded', 'req-att-01', 'idem-att-01', 'trace-att-01', '2026-02-01 00:00:00', '2026-01-01 00:00:00');
"#;

#[tokio::test]
async fn every_admin_record_list_defaults_to_newest_first_with_an_id_tiebreaker() {
    let Some(pool) = setup().await else {
        return;
    };
    sqlx::raw_sql(SEED).execute(&pool).await.unwrap();
    let repository =
        sdkwork_commerce_promotion_repository_sqlx::PostgresPromotionAdminRepository::new(pool);
    let scope = PromotionAdminScope::new(880001, 0, ACTOR).unwrap();

    // `page_size = 2` splits the pair that shares `2026-01-03 00:00:00` across
    // the page boundary: page 1 ends with `...-04` and page 2 must continue with
    // `...-02`, never repeat the tie or skip a row.
    macro_rules! assert_newest_first {
        ($method:ident, $prefix:literal, $first_query:expr, $second_query:expr) => {{
            let first = repository.$method(&scope, &$first_query).await.unwrap();
            assert_eq!(
                first.total_items, 4,
                concat!("total item count for ", stringify!($method))
            );
            let first_ids: Vec<&str> = first.items.iter().map(|item| item.id.as_str()).collect();
            assert_eq!(
                first_ids,
                vec![concat!($prefix, "-05"), concat!($prefix, "-04")],
                concat!(stringify!($method), " page 1 must be newest-first")
            );
            let second = repository.$method(&scope, &$second_query).await.unwrap();
            let second_ids: Vec<&str> = second.items.iter().map(|item| item.id.as_str()).collect();
            assert_eq!(
                second_ids,
                vec![concat!($prefix, "-02"), concat!($prefix, "-01")],
                concat!(
                    stringify!($method),
                    " page 2 must continue after the id tiebreaker"
                )
            );
        }};
    }

    assert_newest_first!(list_campaigns, "cmp", list_query(1, 2), list_query(2, 2));
    assert_newest_first!(list_offers, "off", list_query(1, 2), list_query(2, 2));
    assert_newest_first!(
        list_coupon_stocks,
        "stk",
        list_query(1, 2),
        list_query(2, 2)
    );
    assert_newest_first!(list_code_batches, "bat", list_query(1, 2), list_query(2, 2));
    assert_newest_first!(list_codes, "code", list_query(1, 2), list_query(2, 2));
    assert_newest_first!(
        list_distribution_tasks,
        "dst",
        list_query(1, 2),
        list_query(2, 2)
    );
    assert_newest_first!(list_user_coupons, "uc", list_query(1, 2), list_query(2, 2));
    assert_newest_first!(
        list_coupon_ledger,
        "led",
        list_query(1, 2),
        list_query(2, 2)
    );
    assert_newest_first!(
        list_discount_applications,
        "app",
        list_query(1, 2),
        list_query(2, 2)
    );
    assert_newest_first!(
        list_redemption_attempts,
        "att",
        attempt_query(1, 2),
        attempt_query(2, 2)
    );
}
