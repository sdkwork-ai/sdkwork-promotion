-- sdkwork:migration
-- id: 0012_coupon_redemption_scope
-- engine: postgres
-- module: promotion
-- purpose: Decouple coupon ownership from redemption eligibility.
--   1. Organization-created coupons default to GLOBAL redemption scope, so
--      the platform tenant scope (`organization_id = '0'`) and other
--      organizations can redeem them without rewriting the issuer.
--   2. Operators can narrow redemption to named organizations
--      (`SPECIFIED_ORGANIZATIONS`) or only the issuing organization
--      (`CURRENT_ORGANIZATION`).
--   3. `redemption_city_codes_json` stores an optional city allow-list. An
--      empty list means no city restriction; a non-empty list requires the
--      redemption request to supply a matching `cityCode`.
--   Existing offers migrate to GLOBAL with no city restriction, preserving
--   their current redeemability while fixing the organization-0 bug.
-- reversible: false
-- rollback: forward-fix (restoring the old organization-only lookup would
--   make GLOBAL coupons owned by organizations unusable again)
-- transactional: true
-- lock: lightweight
-- lock_timeout: 5s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE promotion_offer
    ADD COLUMN IF NOT EXISTS redemption_scope VARCHAR(32) NOT NULL DEFAULT 'GLOBAL';
ALTER TABLE promotion_offer
    ADD COLUMN IF NOT EXISTS redemption_organization_ids_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE promotion_offer
    ADD COLUMN IF NOT EXISTS redemption_city_codes_json TEXT NOT NULL DEFAULT '[]';

ALTER TABLE promotion_offer DROP CONSTRAINT IF EXISTS chk_promotion_offer_redemption_scope;
ALTER TABLE promotion_offer ADD CONSTRAINT chk_promotion_offer_redemption_scope
    CHECK (redemption_scope IN ('GLOBAL', 'SPECIFIED_ORGANIZATIONS', 'CURRENT_ORGANIZATION'));

CREATE INDEX IF NOT EXISTS idx_promotion_offer_redemption_scope
    ON promotion_offer (tenant_id, redemption_scope, status);

COMMIT;
