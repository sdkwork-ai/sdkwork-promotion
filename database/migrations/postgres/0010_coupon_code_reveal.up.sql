-- sdkwork:migration
-- id: 0010_coupon_code_reveal
-- engine: postgres
-- module: promotion
-- purpose: Audited reveal of one wallet coupon's redeemable code, so the admin
--   console can click-to-copy a coupon code exactly like a pool code instead of
--   relying on the masked `couponCode` of the claim list.
--   1. `chk_pae_action` gains `coupons.reveal`: one operator session revealed one
--      `promotion_user_coupon.coupon_code`. The evidence row targets the coupon
--      (`aggregate_type = 'promotion_user_coupon'`) and records
--      `subject_count = 1` when a code was served (0 when the coupon is not in
--      the operator's scope).
--   2. `idx_promotion_user_coupon_code_id` answers the reveal's
--      `(tenant_id, id)` lookup and the code-to-coupon walk used by support and
--      by the discount-application list. It leads with `tenant_id`, matching
--      every other promotion index.
--   The constraint is dropped before it is re-added, so re-running this
--   migration is safe. No table is added, so the contract registries
--   (`database/contract/schema.yaml`, `database/contract/table-registry.json`)
--   need no change.
-- reversible: false
-- rollback: forward-fix (removing `coupons.reveal` from the CHECK would make
--   every already-recorded reveal row violate the constraint; the widening is
--   additive)
-- transactional: true
-- lock: lightweight
-- lock_timeout: 5s
-- statement_timeout: 30s

BEGIN;

CREATE INDEX IF NOT EXISTS idx_promotion_user_coupon_code_id
  ON promotion_user_coupon (tenant_id, code_id);

ALTER TABLE promotion_audit_event DROP CONSTRAINT IF EXISTS chk_pae_action;
ALTER TABLE promotion_audit_event ADD CONSTRAINT chk_pae_action
  CHECK (action IN ('codes.reveal','codes.export','codes.disable','codes.batch_disable',
                    'user_coupons.void','user_coupons.extend','lifecycle.expire',
                    'discount_applications.settle','discount_applications.release',
                    'budget.release_expired','codes.reissue','coupons.reveal'));

COMMIT;
