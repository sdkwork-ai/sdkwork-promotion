# SDKWork Promotion Changelog

Status: active
Owner: SDKWork maintainers
Specs: DOCUMENTATION_SPEC.md, RELEASE_SPEC.md

## Unreleased

### Changed

- Registered the coupon-redemption domain error block `61101`–`61118` for the
  promotion app API per `API_SPEC.md` section 15.3. Preview rejections now
  preserve the numeric cause code on `ProblemDetail.code` with an explicit
  HTTP status, title, client-safe detail, `i18nKey`, and `traceId`.
- The repository distinguishes an unknown code (`61101`) from a code scoped to
  another organization (`61102`), an inactive/disabled code (`61105`), a
  not-yet-started code (`61103`), and an expired code (`61104`). Codes in
  another tenant remain indistinguishable from an unknown code.
- The support evidence ledger now stores the corresponding stable
  `failure_code` values (`code_organization_mismatch`, `code_not_started`,
  `code_disabled`, `code_expired`, and `benefit_changed` are new); the API error
  carrier is the typed `PromotionCodeRedemptionFailure` catalog rather than
  message matching at the route.
- The backend admin contract now enumerates every persisted `failureCode`
  value (including previously omitted already-redeemed, rate-limited, and
  audience codes); the CloudRouter admin redemption-attempt view labels the new
  codes instead of falling back to raw strings.
- Coupon ownership (`promotion_offer.organization_id`) is now decoupled from
  redemption eligibility. All offers carry `redemptionScope`,
  `redemptionOrganizationIds`, and `redemptionCityCodes`; migration
  `0012_coupon_redemption_scope` adds these columns and migrates existing
  organization-created coupons to `GLOBAL` so they remain redeemable by tenant
  scope `organization_id=0`. For newly created offers, omission is resolved
  from the creator: tenant-level/system super administrators
  (`organization_id=0`) default to `GLOBAL`; organization users default to
  `CURRENT_ORGANIZATION`. Explicit scope always wins.
  `CURRENT_ORGANIZATION` restricts use to the issuing organization,
  `SPECIFIED_ORGANIZATIONS` accepts multiple organization ids (including `0`),
  and a non-empty city list requires a matching `cityCode`. Claim, catalog,
  wallet visibility, code redemption, and wallet discount application all use
  the same rule. New error codes `61119` (`city_required`) and `61120`
  (`city_not_eligible`) are added to the redemption evidence taxonomy.

### Coupon redemption error registry

| Code | Symbol | HTTP | Cause |
| --- | --- | --- | --- |
| `61101` | `PROMOTION_CODE_UNAVAILABLE` | `409` | Code is unknown or unavailable in the caller's tenant/scope |
| `61102` | `PROMOTION_CODE_ORGANIZATION_MISMATCH` | `409` | Code belongs to another organization |
| `61103` | `PROMOTION_CODE_NOT_STARTED` | `409` | Validity window has not started |
| `61104` | `PROMOTION_CODE_EXPIRED` | `409` | Validity window has ended |
| `61105` | `PROMOTION_CODE_DISABLED` | `409` | Code/stock/offer is disabled or unpublished |
| `61106` | `PROMOTION_CODE_ISSUE_LIMIT_REACHED` | `409` | Campaign stock or code issue cap is exhausted |
| `61107` | `PROMOTION_CODE_ALREADY_REDEEMED` | `409` | Another account already redeemed the single-use code |
| `61108` | `PROMOTION_CODE_ALREADY_REDEEMED_BY_SUBJECT` | `409` | This account already redeemed the single-use code |
| `61109` | `PROMOTION_CODE_SUBJECT_LIMIT_REACHED` | `409` | This account reached the per-user cap |
| `61110` | `PROMOTION_CODE_IDEMPOTENCY_CONFLICT` | `409` | The idempotency key is bound to a different coupon request |
| `61111` | `PROMOTION_CODE_REDEMPTION_IN_PROGRESS` | `409` | Another request with the same idempotency key is running |
| `61112` | `PROMOTION_CODE_BENEFIT_INVALID` | `422` | Offer benefit configuration is invalid |
| `61113` | `PROMOTION_CODE_RATE_LIMITED` | `429` | Too many failed redemption attempts |
| `61114` | `PROMOTION_CLAIMED_COUPON_NOT_REDEEMABLE` | `409` | A wallet coupon is no longer redeemable |
| `61115` | `PROMOTION_CLAIMED_COUPON_EXPIRED` | `409` | A wallet coupon has expired |
| `61116` | `PROMOTION_CODE_AUDIENCE_NOT_ELIGIBLE` | `409` | The account fails the campaign audience rule |
| `61117` | `PROMOTION_CODE_BENEFIT_DELIVERY_FAILED` | `503` | Coupon consumed, order created, benefit delivery failed (retry safe) |
| `61118` | `PROMOTION_CODE_BENEFIT_CHANGED` | `409` | Server-side benefit changed between preview and redemption |
| `61119` | `PROMOTION_CODE_CITY_REQUIRED` | `409` | Coupon has a city allow-list and the request omitted `cityCode` |
| `61120` | `PROMOTION_CODE_CITY_NOT_ELIGIBLE` | `409` | Supplied `cityCode` is outside the coupon's city allow-list |

OpenAPI authority: `apis/app-api/promotion/sdkwork-promotion-app-api.openapi.json`.
Machine-readable definition: `sdkwork-contract-service`'s
`PromotionCodeRedemptionFailure` in `sdkwork-account`.

### Verification

- `cargo test -p sdkwork-commerce-promotion-repository-sqlx --lib`
- `cargo check -p sdkwork-routes-promotion-app-api`
- `node ../sdkwork-specs/tools/check-api-operation-patterns.mjs --workspace .`
- `node ../sdkwork-specs/tools/check-api-response-envelope.mjs --workspace .`
