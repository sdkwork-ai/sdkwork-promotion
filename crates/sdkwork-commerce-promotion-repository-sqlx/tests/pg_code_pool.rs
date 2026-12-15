use sdkwork_commerce_promotion_service::{
    CodeBulkAction, PromotionAdminListQuery, PromotionAdminRepositoryPort, PromotionAdminScope,
    PromotionCodeBulkInput,
};
use sdkwork_contract_service::CommerceServiceErrorKind;
use sqlx::{AssertSqlSafe, PgPool};
use std::str::FromStr;

const SCHEMA: &str = "promotion_code_pool_it";
const BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_promotion_baseline.sql");

async fn setup() -> Option<PgPool> {
    let url = std::env::var("SDKWORK_DATABASE_TEST_POSTGRES_URL").ok()?;
    let opts = sqlx::postgres::PgConnectOptions::from_str(url.trim())
        .ok()?
        .options([("search_path", SCHEMA)]);
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect_with(opts)
        .await
        .ok()?;
    let mut conn = pool.acquire().await.ok()?;
    // This schema is dedicated to this test and is only initialized when empty.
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

async fn fixture(pool: &PgPool) {
    let seed = ["
    INSERT INTO promotion_offer (id,uuid,tenant_id,organization_id,offer_no,display_name,status,created_at,updated_at) VALUES ('501','u501','1','0','OF1','Coupon A','active','2026-01-01','2026-01-01'),('502','u502','1','0','OF2','Coupon B','active','2026-01-01','2026-01-01'),('503','u503','2','0','OF3','Foreign','active','2026-01-01','2026-01-01');
    INSERT INTO promotion_coupon_stock (id,uuid,tenant_id,organization_id,offer_id,offer_version_id,stock_no,stock_type,status,created_at,updated_at) VALUES ('601','u601','1','0','501','v501','STK-A','batch','active','2026-01-01','2026-01-01'),('602','u602','1','0','502','v502','STK-B','batch','active','2026-01-01','2026-01-01');
    INSERT INTO promotion_code_batch (id,uuid,tenant_id,organization_id,stock_id,offer_id,offer_version_id,batch_no,code_type,requested_quantity,generated_quantity,status,idempotency_key,created_by,created_at,updated_at) VALUES ('701','b701','1','0','601','501','v501','LOT-A','PUBLIC',100,100,'completed','k701','1001','2026-01-08','2026-01-08'),('702','b702','1','0','602','502','v502','LOT-B','PUBLIC',100,100,'completed','k702','1001','2026-01-07','2026-01-07'),('703','b703','2','0','601','501','v501','LOT-FOREIGN','PUBLIC',100,100,'completed','k703','1001','2026-01-09','2026-01-09');
    INSERT INTO promotion_code (id,uuid,tenant_id,organization_id,code_batch_id,stock_id,offer_id,offer_version_id,code_no,promotion_code,code_type,max_claims,claimed_quantity,status,created_at,updated_at,code_hash,code_last4) VALUES ('101','c101','1','0','701','601','501','v501','CN101','TEST-101','PUBLIC',1,0,'active','2026-01-01','2026-01-01','h101','0101'),('102','c102','1','0','701','601','501','v501','CN102','TEST-102','PUBLIC',1,0,'active','2026-01-01','2026-01-01','h102','0102'),('103','c103','1','0','701','601','501','v501','CN103','TEST-103','PUBLIC',1,1,'active','2026-01-01','2026-01-01','h103','0103'),('104','c104','1','0','701','601','501','v501','CN104','TEST-104','PUBLIC',1,0,'expired','2026-01-01','2026-01-01','h104','0104'),('105','c105','1','0','701','601','501','v501','CN105','TEST-105','PUBLIC',1,0,'disabled','2026-01-01','2026-01-01','h105','0105'),('201','c201','1','0','702','602','502','v502','CN201','TEST-201','PUBLIC',1,0,'active','2026-01-01','2026-01-01','h201','0201'),('301','c301','2','0','703','601','501','v501','CN301','TEST-301','PUBLIC',1,0,'active','2026-01-01','2026-01-01','h301','0301');
    INSERT INTO promotion_code_redemption_attempt (id,uuid,tenant_id,code_id,submitted_code_suffix,submitted_code_masked,subject_type,subject_id,outcome,request_no,trace_id,occurred_at,created_at) VALUES ('a101','ra101','1','101','TEST-101','TEST-101','user','1','succeeded','r101','trace','2026-01-02','2026-01-02');
    INSERT INTO promotion_audit_event (id,uuid,tenant_id,organization_id,actor_id,action,aggregate_type,aggregate_id,subject_count,trace_id,occurred_at,created_at) VALUES ('e101','u101','1','0','1001','codes.reveal','promotion_code','101',0,'e101','2026-01-03','2026-01-03');
    "].join("");
    sqlx::raw_sql(sqlx::AssertSqlSafe(seed)).execute(pool).await.unwrap();
}

fn scope(tenant: i64, org: i64) -> PromotionAdminScope {
    PromotionAdminScope::new(tenant, org, "1001").unwrap()
}

fn query() -> PromotionAdminListQuery {
    PromotionAdminListQuery::new(1, 20, None, None, None, None, None, None, None, None).unwrap()
}

#[tokio::test]
async fn pool_filters_scope_offer_batches_usage_and_snapshot_counts() {
    let Some(pool) = setup().await else {
        return;
    };
    fixture(&pool).await;
    let repo =
        sdkwork_commerce_promotion_repository_sqlx::PostgresPromotionAdminRepository::new(pool);
    let mut q = query();
    q.offer_id = Some(501);
    let codes = repo.list_codes(&scope(1, 0), &q).await.unwrap();
    assert_eq!(codes.total_items, 5);
    let other_org = scope(2, 0);
    assert_eq!(
        repo.list_codes(&other_org, &q).await.unwrap().total_items,
        1
    );
    q.batch_no = Some("LOT-A".into());
    q.status = Some("active".into());
    q.usage_status = Some("unclaimed".into());
    let tenant = scope(1, 0);
    let filtered = repo.list_codes(&tenant, &q).await.unwrap();
    assert_eq!(filtered.total_items, 2);
    assert_eq!(filtered.items.len(), 2);
    assert!(filtered.items.iter().all(|c| c.offer_id == "501"));
    q.usage_status = Some("claimed".into());
    let claimed = repo.list_codes(&tenant, &q).await.unwrap();
    assert_eq!(claimed.total_items, 1);
    assert_eq!(claimed.items[0].id, "103");
    q.batch_no = Some("LOT-B".into());
    assert_eq!(
        repo.list_codes(&tenant, &q).await.unwrap().total_items,
        0,
        "intersection, not either match"
    );
    let mut b = query();
    b.offer_id = Some(502);
    b.status = Some("completed".into());
    let batches = repo.list_code_batches(&tenant, &b).await.unwrap();
    assert_eq!(batches.total_items, 1);
    assert_eq!(batches.items[0].id, "702");
    b.batch_no = Some("LOT-A".into());
    assert_eq!(
        repo.list_code_batches(&tenant, &b)
            .await
            .unwrap()
            .total_items,
        0
    );
}

#[tokio::test]
async fn bulk_disable_changes_only_eligible_owned_targets_and_audits_actual_count() {
    let Some(pool) = setup().await else {
        return;
    };
    fixture(&pool).await;
    let repo = sdkwork_commerce_promotion_repository_sqlx::PostgresPromotionAdminRepository::new(
        pool.clone(),
    );
    let input = PromotionCodeBulkInput {
        code_ids: vec![
            "101".into(),
            "103".into(),
            "104".into(),
            "105".into(),
            "201".into(),
            "301".into(),
            "999".into(),
        ],
        action: CodeBulkAction::Disable,
        reason: "  Test leaked batch  ".into(),
    };
    let owner = scope(1, 0);
    let result = repo
        .bulk_disable_codes(&owner, &input, "trace-pool".into())
        .await
        .unwrap();
    assert_eq!(result.rejected_ids, vec!["301", "999"]);
    assert_eq!(
        result
            .items
            .iter()
            .map(|i| (i.code_id.as_str(), i.status.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("101", "disabled"),
            ("103", "active"),
            ("104", "expired"),
            ("105", "disabled"),
            ("201", "disabled")
        ]
    );
    let statuses: Vec<String> =
        sqlx::query_scalar("SELECT status FROM promotion_code WHERE tenant_id='1' ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        statuses,
        ["disabled", "active", "active", "expired", "disabled", "disabled"]
    );
    let foreign: String = sqlx::query_scalar("SELECT status FROM promotion_code WHERE id='301'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(foreign, "active");
    let row: (String, i64, i64, i64) = sqlx::query_as("SELECT action, subject_count, actor_id, (SELECT COUNT(*) FROM promotion_code WHERE tenant_id='1' AND void_reason='Test leaked batch') FROM promotion_audit_event WHERE trace_id='trace-pool'").fetch_one(&pool).await.unwrap();
    assert_eq!(row, ("codes.bulk_disable".into(), 2, 1001, 2));
    let aggregates: (String, String) = sqlx::query_as("SELECT aggregate_type, aggregate_id FROM promotion_audit_event WHERE trace_id='trace-pool'").fetch_one(&pool).await.unwrap();
    assert_eq!(aggregates, ("promotion_code".into(), "trace-pool".into()));
    // All-unchanged invocation is still auditable, but records zero effective changes.
    let input = PromotionCodeBulkInput {
        code_ids: vec!["105".into(), "999".into()],
        ..input
    };
    let unchanged = repo
        .bulk_disable_codes(&owner, &input, "trace-idempotent".into())
        .await
        .unwrap();
    assert_eq!(unchanged.items[0].status, "disabled");
    let count: i64 = sqlx::query_scalar(
        "SELECT subject_count FROM promotion_audit_event WHERE trace_id='trace-idempotent'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 0);
}
