-- sdkwork:migration
-- id: 0011_coupon_redemption_reversal
-- engine: postgres
-- module: promotion
-- purpose: Evidence for reversing the coupon-code redemption one order consumed.
--   1. `chk_pae_action` gains `coupon_redemptions.reverse`: the order refund
--      workflow reversed one redemption. The evidence row targets the wallet
--      coupon (`aggregate_type = 'promotion_user_coupon'`) the redemption wrote
--      and records the restored state, the reverted benefit snapshot, the order,
--      and the reason in `detail_json`.
--   2. `idx_pca_order` answers the reversal's order lookup
--      (`tenant_id, order_id, occurred_at DESC`): the redemption attempt row is
--      the authoritative order -> wallet-coupon link, and no existing index leads
--      with `order_id`.
--   The constraint is dropped before it is re-added, so re-running this
--   migration is safe. No table or column is added, so the contract registries
--   (`database/contract/schema.yaml`, `database/contract/table-registry.json`)
--   need no change.
-- reversible: false
-- rollback: forward-fix (removing `coupon_redemptions.reverse` from the CHECK
--   would make every already-recorded reversal row violate the constraint; the
--   widening is additive)
-- transactional: true
-- lock: lightweight
-- lock_timeout: 5s
-- statement_timeout: 30s

BEGIN;

CREATE INDEX IF NOT EXISTS idx_pca_order
  ON promotion_code_redemption_attempt (tenant_id, order_id, occurred_at DESC);

ALTER TABLE promotion_audit_event DROP CONSTRAINT IF EXISTS chk_pae_action;
ALTER TABLE promotion_audit_event ADD CONSTRAINT chk_pae_action
  CHECK (action IN ('codes.reveal','codes.export','codes.disable','codes.batch_disable',
                    'user_coupons.void','user_coupons.extend','lifecycle.expire',
                    'discount_applications.settle','discount_applications.release',
                    'budget.release_expired','codes.reissue','coupons.reveal',
                    'coupon_redemptions.reverse'));

COMMIT;
