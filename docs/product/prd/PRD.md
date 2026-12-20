# Promotion PRD

Status: active
Owner: SDKWork maintainers
Application: promotion
Updated: 2026-07-08
Specs: REQUIREMENTS_SPEC.md, DOCUMENTATION_SPEC.md

## 1. Background And Problem

Coupons and promotional offers require isolated validation, redemption, and ledger-facing read logic.

This repository is a T1 commerce capability building block. It is self-contained with its own domain logic, persistence, HTTP route builders, standalone gateway, PC application root, and IAM middleware for the promotion capability.

## 2. Target Users

Marketing operators, buyers applying coupons, and pricing and offer integrators.

## 3. Goals And Non-Goals

### Goals

- Own promotion SQL, coupon routes, offer routes, pricing routes, and promotion ledger workflows.
- Keep promotion domain commands separate from order pricing orchestration at the T1 standalone gateway.
- Provide PC promotion surfaces for coupon, offer, and pricing workflows through generated or composed SDK/service boundaries.
- Provide backend-admin campaign CRUD, versioned coupon benefits, stock batches, code generation, direct distribution, claims, and ledger audit through the generated backend SDK.
- Fail closed for checkout and promotion mutation workflows when a real backend or dependency service is unavailable.

### Non-Goals

- Order persistence ownership.
- Payment settlement ownership.
- Account wallet ownership.

## 4. Scope

- Promotion campaigns, versioned coupon benefits, stock and code batches, direct distribution tasks, user coupons, coupon ledger, discount applications, offer display, and pricing promotion surfaces.
- Wallet balances, points lots, exchange-rate catalogs and wallet ledger reads are owned by `sdkwork-account`; promotion no longer exposes `/app/v3/api/wallet/*`.
- App promotion router covering promotion campaigns, user coupons, member cards, discount applications and redemption flows.
- Common TypeScript contracts and service ports under `apps/sdkwork-promotion-common/packages/`.
- PC application packages under `apps/sdkwork-promotion-pc/packages/`.

Primary API prefixes:

- App: `/app/v3/api/promotions`
- Backend: `/backend/v3/api/promotions`

Migration status: complete for active promotion ownership. Release workflow governance remains a pre-launch gap until `agent.workflow.json` and `.github/workflows/package.yml` are approved and added.

## 5. User Scenarios

- A buyer lists available coupons and applies one during checkout orchestrated by the order capability.
- A buyer views their coupon wallet through the promotion app router.
- A PC user opens coupon, offer, and pricing pages without feature packages bypassing SDK/service boundaries.
- A marketing operator creates a campaign and coupon benefit, allocates stock, generates a bounded code batch, or issues coupons directly to selected users.
- A marketing auditor reviews masked codes, user coupon claims, distribution outcomes, stock ledger entries, and discount applications within the current tenant and organization.

## 6. Success Metrics

- Promotion SQL and HTTP routes are owned exclusively in `sdkwork-promotion`.
- Coupon routes are served from `sdkwork-routes-promotion-app-api`.
- PC feature packages consume SDKWork APIs through composed SDK/service boundaries and pass package typecheck.
- Repository verification passes for API envelopes, pagination, SDK imports, package scripts, and application composition.

## 7. Phases

- Phase 1 (complete): domain service, SQL, and app promotion router owned in `sdkwork-promotion`.
- Phase 2 (complete): retired commerce wallet exchange HTTP routes removed from promotion; the account wallet APIs are owned by `sdkwork-account`.
- Phase 3 (in progress): PC package dependency closure, service contract alignment, and documentation cleanup.
- Phase 3a (complete): backend-admin campaign, coupon inventory, code batch, distribution, claim, and ledger management closure.
- Phase 4 (requires human release review): GitHub packaging workflow and release evidence.

## 8. Linked Requirements

- Repository standards: `../sdkwork-specs/README.md`
- Component contract: `specs/component.spec.json`
- Machine contracts: local `specs/`, `apis/`, and `sdks/`
- Canon architecture: `docs/architecture/tech/TECH_ARCHITECTURE.md`

## 9. Open Questions

- Release packaging target matrix and publication policy require human review before adding workflow governance files.
