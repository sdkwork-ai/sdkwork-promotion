-- sdkwork:migration
-- id: 0013_owner_inclusive_keys
-- engine: postgres
-- module: promotion
-- purpose: Make every promotion business, uniqueness, and idempotency key
--   owner-inclusive by including organization_id alongside tenant_id.
--   1. Tenant-global (`organization_id = '0'`) and organization-owned data no
--      longer collide on one tenant-wide uniqueness pool.
--   2. Existing constraints are dropped and recreated under the same names with
--      `(tenant_id, organization_id, ...)`, so application conflict handling and
--      index names stay stable.
--   No table or column is added; the contract table registries need no change.
-- reversible: false
-- rollback: forward-fix (reverting would re-introduce cross-owner collisions;
--   an old tenant-wide unique key cannot be re-established without dropping
--   an owner's data)
-- transactional: true
-- lock: lightweight
-- lock_timeout: 5s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE promotion_campaign DROP CONSTRAINT IF EXISTS uk_promotion_campaign_no;
ALTER TABLE promotion_campaign ADD CONSTRAINT uk_promotion_campaign_no
    UNIQUE (tenant_id, organization_id, campaign_no);

ALTER TABLE promotion_offer DROP CONSTRAINT IF EXISTS uk_promotion_offer_no;
ALTER TABLE promotion_offer ADD CONSTRAINT uk_promotion_offer_no
    UNIQUE (tenant_id, organization_id, offer_no);

ALTER TABLE promotion_offer_version DROP CONSTRAINT IF EXISTS uk_promotion_offer_version_unique;
ALTER TABLE promotion_offer_version ADD CONSTRAINT uk_promotion_offer_version_unique
    UNIQUE (tenant_id, organization_id, offer_id, version_no);

ALTER TABLE promotion_coupon_stock DROP CONSTRAINT IF EXISTS uk_promotion_coupon_stock_no;
ALTER TABLE promotion_coupon_stock ADD CONSTRAINT uk_promotion_coupon_stock_no
    UNIQUE (tenant_id, organization_id, stock_no);

ALTER TABLE promotion_code_batch DROP CONSTRAINT IF EXISTS uk_promotion_code_batch_no;
ALTER TABLE promotion_code_batch ADD CONSTRAINT uk_promotion_code_batch_no
    UNIQUE (tenant_id, organization_id, batch_no);
ALTER TABLE promotion_code_batch DROP CONSTRAINT IF EXISTS uk_promotion_code_batch_idempotency;
ALTER TABLE promotion_code_batch ADD CONSTRAINT uk_promotion_code_batch_idempotency
    UNIQUE (tenant_id, organization_id, idempotency_key);

ALTER TABLE promotion_code DROP CONSTRAINT IF EXISTS uk_promotion_code_no;
ALTER TABLE promotion_code ADD CONSTRAINT uk_promotion_code_no
    UNIQUE (tenant_id, organization_id, code_no);
ALTER TABLE promotion_code DROP CONSTRAINT IF EXISTS uk_promotion_code_value;
ALTER TABLE promotion_code ADD CONSTRAINT uk_promotion_code_value
    UNIQUE (tenant_id, organization_id, promotion_code);
ALTER TABLE promotion_code DROP CONSTRAINT IF EXISTS uk_promotion_code_hash;
DROP INDEX IF EXISTS uk_promotion_code_hash;
ALTER TABLE promotion_code ADD CONSTRAINT uk_promotion_code_hash
    UNIQUE (tenant_id, organization_id, code_hash);

ALTER TABLE promotion_user_coupon DROP CONSTRAINT IF EXISTS uk_promotion_user_coupon_no;
ALTER TABLE promotion_user_coupon ADD CONSTRAINT uk_promotion_user_coupon_no
    UNIQUE (tenant_id, organization_id, coupon_no);
ALTER TABLE promotion_user_coupon DROP CONSTRAINT IF EXISTS uk_promotion_user_coupon_code;
ALTER TABLE promotion_user_coupon ADD CONSTRAINT uk_promotion_user_coupon_code
    UNIQUE (tenant_id, organization_id, coupon_code);
ALTER TABLE promotion_user_coupon DROP CONSTRAINT IF EXISTS uk_promotion_user_coupon_idempotency;
ALTER TABLE promotion_user_coupon ADD CONSTRAINT uk_promotion_user_coupon_idempotency
    UNIQUE (tenant_id, organization_id, idempotency_key);

ALTER TABLE promotion_distribution_task DROP CONSTRAINT IF EXISTS uk_promotion_distribution_task_no;
ALTER TABLE promotion_distribution_task ADD CONSTRAINT uk_promotion_distribution_task_no
    UNIQUE (tenant_id, organization_id, task_no);
ALTER TABLE promotion_distribution_task DROP CONSTRAINT IF EXISTS uk_promotion_distribution_task_idempotency;
ALTER TABLE promotion_distribution_task ADD CONSTRAINT uk_promotion_distribution_task_idempotency
    UNIQUE (tenant_id, organization_id, idempotency_key);

ALTER TABLE promotion_distribution_record DROP CONSTRAINT IF EXISTS uk_promotion_distribution_record_target;
ALTER TABLE promotion_distribution_record ADD CONSTRAINT uk_promotion_distribution_record_target
    UNIQUE (tenant_id, organization_id, task_id, owner_user_id);

ALTER TABLE promotion_coupon_ledger_entry DROP CONSTRAINT IF EXISTS uk_promotion_coupon_ledger_entry_idempotency;
ALTER TABLE promotion_coupon_ledger_entry ADD CONSTRAINT uk_promotion_coupon_ledger_entry_idempotency
    UNIQUE (tenant_id, organization_id, idempotency_key);

ALTER TABLE promotion_discount_application DROP CONSTRAINT IF EXISTS uk_promotion_discount_application_no;
ALTER TABLE promotion_discount_application ADD CONSTRAINT uk_promotion_discount_application_no
    UNIQUE (tenant_id, organization_id, application_no);
ALTER TABLE promotion_discount_application DROP CONSTRAINT IF EXISTS uk_promotion_discount_application_idempotency;
ALTER TABLE promotion_discount_application ADD CONSTRAINT uk_promotion_discount_application_idempotency
    UNIQUE (tenant_id, organization_id, idempotency_key);

ALTER TABLE promotion_member_card DROP CONSTRAINT IF EXISTS uk_promotion_member_card_no;
ALTER TABLE promotion_member_card ADD CONSTRAINT uk_promotion_member_card_no
    UNIQUE (tenant_id, organization_id, card_no);
ALTER TABLE promotion_member_card DROP CONSTRAINT IF EXISTS uk_promotion_member_card_coupon;
ALTER TABLE promotion_member_card ADD CONSTRAINT uk_promotion_member_card_coupon
    UNIQUE (tenant_id, organization_id, user_coupon_id);

ALTER TABLE promotion_member_card_consumption DROP CONSTRAINT IF EXISTS uk_promotion_member_card_consumption_idempotency;
ALTER TABLE promotion_member_card_consumption ADD CONSTRAINT uk_promotion_member_card_consumption_idempotency
    UNIQUE (tenant_id, organization_id, idempotency_key);

ALTER TABLE promotion_budget_account DROP CONSTRAINT IF EXISTS uk_pba_no;
ALTER TABLE promotion_budget_account ADD CONSTRAINT uk_pba_no
    UNIQUE (tenant_id, organization_id, budget_no);
ALTER TABLE promotion_budget_account DROP CONSTRAINT IF EXISTS uk_pba_stock;
ALTER TABLE promotion_budget_account ADD CONSTRAINT uk_pba_stock
    UNIQUE (tenant_id, organization_id, stock_id);

ALTER TABLE promotion_budget_ledger_entry DROP CONSTRAINT IF EXISTS uk_pble_idem;
ALTER TABLE promotion_budget_ledger_entry ADD CONSTRAINT uk_pble_idem
    UNIQUE (tenant_id, organization_id, idempotency_key);

CREATE INDEX IF NOT EXISTS idx_pca_org_code
    ON promotion_code_redemption_attempt (tenant_id, organization_id, code_id, occurred_at DESC);
CREATE INDEX IF NOT EXISTS idx_promotion_user_coupon_org_offer
    ON promotion_user_coupon (tenant_id, organization_id, offer_id, status);
CREATE INDEX IF NOT EXISTS idx_promotion_member_card_consumption_org_card
    ON promotion_member_card_consumption (tenant_id, organization_id, card_id, occurred_at DESC);

COMMIT;
