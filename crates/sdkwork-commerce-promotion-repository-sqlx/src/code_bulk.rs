//! Pool administration with explicit targets and exact-match filters.
use sdkwork_commerce_promotion_service::{
    PromotionAdminListQuery, PromotionAdminPage, PromotionAdminScope, PromotionCodeBatchItem,
    PromotionCodeBulkInput, PromotionCodeBulkItem, PromotionCodeBulkOutcome, PromotionCodeItem,
    CODE_AUDIT_AGGREGATE_TYPE, CODE_BULK_DISABLE_AUDIT_ACTION,
};
use sdkwork_contract_service::CommerceServiceError;
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use crate::promotion_admin::{decode_error, storage_error};
use crate::promotion_admin_management::{insert_audit_event, update_audit_subject_count};

#[derive(Clone, Copy)]
enum PoolKind {
    Code,
    Batch,
}

fn add_filters(
    builder: &mut QueryBuilder<Postgres>,
    kind: PoolKind,
    scope: &PromotionAdminScope,
    query: &PromotionAdminListQuery,
) {
    let code = matches!(kind, PoolKind::Code);
    let alias = if code { "p." } else { "" };
    builder
        .push(" WHERE ")
        .push(alias)
        .push("tenant_id = ")
        .push_bind(scope.tenant_id.to_string())
        .push(" AND ")
        .push(alias)
        .push("organization_id = ")
        .push_bind(scope.organization_id.to_string());
    if let Some(search) = query.query.as_deref() {
        let pattern = format!("%{}%", search.to_ascii_lowercase());
        builder.push(" AND (LOWER(");
        if code {
            builder.push("COALESCE(p.promotion_code, '')) LIKE ");
        } else {
            builder.push("batch_no) LIKE ");
        }
        builder.push_bind(pattern.clone());
        if code {
            builder
                .push(" OR LOWER(p.code_no) LIKE ")
                .push_bind(pattern);
        }
        builder.push(")");
    }
    if let Some(status) = query.status.as_deref() {
        builder
            .push(" AND ")
            .push(alias)
            .push("status = ")
            .push_bind(status.to_owned());
    }
    if let Some(batch) = query.code_batch_id {
        if code {
            builder
                .push(" AND p.code_batch_id = ")
                .push_bind(batch.to_string());
        } else {
            builder.push(" AND id = ").push_bind(batch.to_string());
        }
    }
    if let Some(stock) = query.stock_id {
        builder
            .push(" AND ")
            .push(alias)
            .push("stock_id = ")
            .push_bind(stock.to_string());
    }
    if let Some(no) = query.batch_no.as_deref() {
        if code {
            builder.push(" AND p.code_batch_id IN (SELECT b.id FROM promotion_code_batch b WHERE b.tenant_id = p.tenant_id AND b.organization_id = p.organization_id AND b.batch_no = ").push_bind(no.to_owned()).push(")");
        } else {
            builder.push(" AND batch_no = ").push_bind(no.to_owned());
        }
    }
    if let Some(offer) = query.offer_id {
        let offer = offer.to_string();
        if code {
            builder.push(" AND (p.offer_id IN (SELECT s.offer_id FROM promotion_coupon_stock s WHERE s.tenant_id = p.tenant_id AND s.organization_id = p.organization_id AND s.id = p.stock_id AND s.offer_id = ").push_bind(offer.clone())
                .push(") OR p.offer_id IN (SELECT o.id FROM promotion_offer o WHERE o.tenant_id = p.tenant_id AND o.organization_id = p.organization_id AND o.id = ").push_bind(offer).push("))");
        } else {
            builder.push(" AND stock_id IN (SELECT s.id FROM promotion_coupon_stock s WHERE s.tenant_id = ").push(alias).push("tenant_id AND s.organization_id = ").push(alias).push("organization_id AND s.offer_id = ").push_bind(offer).push(")");
        }
    }
    if let Some(usage) = query.usage_status.as_deref().filter(|_| code) {
        let used = "EXISTS (SELECT 1 FROM promotion_code_redemption_attempt a WHERE a.tenant_id = p.tenant_id AND a.organization_id = p.organization_id AND a.code_id = p.id AND a.outcome = 'succeeded')";
        builder.push(match usage {
            "used" => format!(" AND {used}"),
            "claimed" => format!(" AND p.claimed_quantity > 0 AND NOT {used}"),
            _ => format!(" AND p.claimed_quantity <= 0 AND NOT {used}"),
        });
    }
}

pub(crate) async fn list_pool_codes(
    pool: &PgPool,
    scope: &PromotionAdminScope,
    query: &PromotionAdminListQuery,
) -> Result<PromotionAdminPage<PromotionCodeItem>, CommerceServiceError> {
    let mut count = QueryBuilder::new("SELECT COUNT(*) FROM promotion_code p");
    add_filters(&mut count, PoolKind::Code, scope, query);
    let mut page = QueryBuilder::new("SELECT p.id, p.stock_id, p.offer_id, p.code_no, p.promotion_code, p.code_type, p.max_claims, p.claimed_quantity, CAST(p.starts_at AS TEXT) AS starts_at, CAST(p.expires_at AS TEXT) AS expires_at, p.status, (SELECT MAX(a.occurred_at) FROM promotion_code_redemption_attempt a WHERE a.tenant_id = p.tenant_id AND a.organization_id = p.organization_id AND a.code_id = p.id AND a.outcome = 'succeeded') AS used_at FROM promotion_code p");
    add_filters(&mut page, PoolKind::Code, scope, query);
    page.push(" ORDER BY p.created_at DESC, p.id DESC LIMIT ")
        .push_bind(query.page_size)
        .push(" OFFSET ")
        .push_bind(query.offset());
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(pool)
        .await
        .map_err(|e| storage_error("count promotion codes", e))?;
    let rows = page
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| storage_error("list promotion codes", e))?;
    let items = rows
        .into_iter()
        .map(|row| {
            let text = |name| {
                row.try_get::<String, _>(name)
                    .map_err(|e| decode_error(name, e))
            };
            let num = |name| {
                row.try_get::<i32, _>(name)
                    .map_err(|e| decode_error(name, e))
            };
            let maybe = |name| {
                row.try_get::<Option<String>, _>(name)
                    .map_err(|e| decode_error(name, e))
            };
            let claimed = num("claimed_quantity")?;
            let used = maybe("used_at")?;
            let usage = if used.is_some() {
                "used"
            } else if claimed > 0 {
                "claimed"
            } else {
                "unclaimed"
            };
            Ok(PromotionCodeItem {
                id: text("id")?,
                stock_id: text("stock_id")?,
                offer_id: text("offer_id")?,
                code_no: text("code_no")?,
                promotion_code: text("promotion_code")?,
                code_type: text("code_type")?,
                max_claims: num("max_claims")?,
                claimed_quantity: claimed,
                starts_at: maybe("starts_at")?,
                expires_at: maybe("expires_at")?,
                status: text("status")?,
                usage_status: usage.to_owned(),
                used_at: used,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PromotionAdminPage {
        items,
        total_items: total,
    })
}

pub(crate) async fn list_pool_batches(
    pool: &PgPool,
    scope: &PromotionAdminScope,
    query: &PromotionAdminListQuery,
) -> Result<PromotionAdminPage<PromotionCodeBatchItem>, CommerceServiceError> {
    let mut count = QueryBuilder::new("SELECT COUNT(*) FROM promotion_code_batch");
    add_filters(&mut count, PoolKind::Batch, scope, query);
    let mut page = QueryBuilder::new("SELECT id,stock_id,offer_id,batch_no,code_type,requested_quantity,generated_quantity,code_length,code_prefix,CAST(starts_at AS TEXT) AS starts_at,CAST(expires_at AS TEXT) AS expires_at,status,CAST(created_at AS TEXT) AS created_at FROM promotion_code_batch");
    add_filters(&mut page, PoolKind::Batch, scope, query);
    page.push(" ORDER BY created_at DESC, id DESC LIMIT ")
        .push_bind(query.page_size)
        .push(" OFFSET ")
        .push_bind(query.offset());
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(pool)
        .await
        .map_err(|e| storage_error("count code batches", e))?;
    let rows = page
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| storage_error("list code batches", e))?;
    let items = rows
        .into_iter()
        .map(|row| {
            let text = |name| {
                row.try_get::<String, _>(name)
                    .map_err(|e| decode_error(name, e))
            };
            Ok(PromotionCodeBatchItem {
                id: text("id")?,
                stock_id: text("stock_id")?,
                offer_id: text("offer_id")?,
                batch_no: text("batch_no")?,
                code_type: text("code_type")?,
                requested_quantity: row
                    .try_get("requested_quantity")
                    .map_err(|e| decode_error("requested_quantity", e))?,
                generated_quantity: row
                    .try_get("generated_quantity")
                    .map_err(|e| decode_error("generated_quantity", e))?,
                code_length: row
                    .try_get("code_length")
                    .map_err(|e| decode_error("code_length", e))?,
                code_prefix: text("code_prefix")?,
                starts_at: row
                    .try_get("starts_at")
                    .map_err(|e| decode_error("starts_at", e))?,
                expires_at: row
                    .try_get("expires_at")
                    .map_err(|e| decode_error("expires_at", e))?,
                status: text("status")?,
                created_at: text("created_at")?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PromotionAdminPage {
        items,
        total_items: total,
    })
}

pub(crate) async fn disable_codes_bulk(
    pool: &PgPool,
    scope: &PromotionAdminScope,
    input: &PromotionCodeBulkInput,
    trace_id: &str,
) -> Result<PromotionCodeBulkOutcome, CommerceServiceError> {
    let reason = input.validate()?;
    let tenant = scope.tenant_id.to_string();
    let organization = scope.organization_id.to_string();
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| storage_error("begin bulk code disable", e))?;
    let detail_json = serde_json::json!({"codeIds": input.code_ids}).to_string();
    let audit_id = insert_audit_event(
        &mut tx,
        scope,
        CODE_BULK_DISABLE_AUDIT_ACTION,
        CODE_AUDIT_AGGREGATE_TYPE,
        trace_id,
        Some(&detail_json),
        trace_id,
    )
    .await?;
    let rows = sqlx::query("SELECT id, status, claimed_quantity FROM promotion_code WHERE tenant_id=$1 AND organization_id=$2 AND id IN (SELECT jsonb_array_elements_text($3::jsonb)) ORDER BY id FOR UPDATE")
        .bind(&tenant).bind(&organization).bind(serde_json::to_string(&input.code_ids).map_err(|e| storage_error("encode bulk targets", sqlx::Error::Protocol(e.to_string())))?)
        .fetch_all(&mut *tx).await.map_err(|e| storage_error("lock bulk codes", e))?;
    let mut items = Vec::with_capacity(input.code_ids.len());
    let mut candidates = Vec::with_capacity(input.code_ids.len());
    let mut rejected = Vec::new();
    for id in &input.code_ids {
        let Some(row) = rows
            .iter()
            .find(|r| r.try_get::<String, _>("id").is_ok_and(|value| value == *id))
        else {
            rejected.push(id.clone());
            continue;
        };
        let status: String = row
            .try_get("status")
            .map_err(|e| decode_error("status", e))?;
        let claimed: i32 = row
            .try_get("claimed_quantity")
            .map_err(|e| decode_error("claimed_quantity", e))?;
        let eligible = status == "active" && claimed == 0;
        items.push(PromotionCodeBulkItem {
            code_id: id.clone(),
            status: if eligible {
                "disabled".to_owned()
            } else {
                status
            },
        });
        if eligible {
            candidates.push(id.as_str());
        }
    }
    if !candidates.is_empty() {
        let mut update = QueryBuilder::<Postgres>::new("UPDATE promotion_code SET status='disabled', voided_at=TO_CHAR(CURRENT_TIMESTAMP AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS'), void_reason=");
        update.push_bind(reason.clone()).push(", version=version+1, updated_at=TO_CHAR(CURRENT_TIMESTAMP AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS') WHERE tenant_id=").push_bind(tenant.clone()).push(" AND organization_id=").push_bind(organization.clone()).push(" AND status='active' AND COALESCE(claimed_quantity,0)=0 AND id IN (");
        let mut sep = update.separated(", ");
        for id in candidates.iter().map(|id| id.to_string()) {
            sep.push_bind(id);
        }
        let affected = update
            .push(")")
            .build()
            .execute(&mut *tx)
            .await
            .map_err(|e| storage_error("disable promotion codes", e))?
            .rows_affected() as i64;
        if affected != candidates.len() as i64 {
            return Err(CommerceServiceError::conflict(
                "code state changed during bulk disable",
            ));
        }
    }
    update_audit_subject_count(&mut tx, &audit_id, scope, candidates.len() as i64).await?;
    tx.commit()
        .await
        .map_err(|e| storage_error("commit bulk code disable", e))?;
    Ok(PromotionCodeBulkOutcome {
        items,
        rejected_ids: rejected,
    })
}
