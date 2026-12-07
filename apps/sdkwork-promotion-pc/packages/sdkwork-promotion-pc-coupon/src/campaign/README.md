# Campaign landing page (`@sdkwork/promotion-pc-coupon/campaign`)

Public campaign landing page for SDKWork Promotion, rendered on PC and H5.

## What it is

One campaign can host several coupon offers. The page loads the campaign
anonymously (a printed QR code is scanned before sign-in), lists every coupon
with its terms and claim state, and claims coupons through the hosting
application's promotion app SDK.

## Contract

```ts
import {
  createPromotionCampaignService,
  PromotionCampaignDetailPage,
  type PromotionCampaignApiPort,
} from '@sdkwork/promotion-pc-coupon/campaign';

const port: PromotionCampaignApiPort = {
  retrieveCampaign: (campaignId, options) =>
    client.promotions.campaigns.retrieve(campaignId, options),
  claimCoupon: (offerId, options) =>
    client.promotions.userCoupons.claims.create(
      { offerId, requestNo: options?.requestNo },
      options,
    ),
};

<PromotionCampaignDetailPage
  campaignId={campaignId}
  service={createPromotionCampaignService(port)}
  locale={locale}
  variant={isMobile ? 'mobile' : 'pc'}
  onSignIn={() => navigate('/sign-in', { state: { from: location.pathname } })}
/>
```

The generated `@sdkwork/promotion-app-sdk` client satisfies `PromotionCampaignApiPort`
structurally; the page never assembles raw HTTP or auth headers
(`APP_SDK_INTEGRATION_SPEC.md` §4, `FRONTEND_SPEC.md` §6).

## Route

Hosting renderers mount the page at `/campaigns/:campaignId`:

- promotion PC shell: desktop layout;
- Cloud Router PC portal: desktop layout;
- Cloud Router H5 renderer: mobile layout (QR-code scans land here).

## States

`claimable`, `claimed`, `sold_out`, `not_started`, and `ended` are rendered from
the server's `claimed` / `canReceive` / `unavailableReason` fields, with the
campaign window and stock counters as a local fallback for stale payloads.

## Verification

```bash
pnpm typecheck
pnpm test:vitest
```
