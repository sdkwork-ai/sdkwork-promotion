/**
 * Generated-SDK adapter for the public campaign landing page.
 *
 * The landing page package owns the coupon rules and only asks for a transport
 * port; this shell binds that port to the SDKWork promotion app service the
 * shell already configures in `main.tsx`, so the route never assembles raw HTTP
 * or an auth header (`APP_SDK_INTEGRATION_SPEC.md` §4).
 */
import type { PromotionCampaignApiPort } from '@sdkwork/promotion-pc-coupon/campaign';
import { getSdkworkPromotionService } from '@sdkwork/promotion-service';

/** Creates the campaign landing-page transport port over the promotion app service. */
export function createPromotionCampaignSdkPort(): PromotionCampaignApiPort {
  return {
    retrieveCampaign: (campaignId, options) =>
      getSdkworkPromotionService().promotions.campaigns.retrieve(campaignId, options),
    claimCoupon: (offerId, options) =>
      getSdkworkPromotionService().promotions.userCoupons.claims.create(
        {
          offerId,
          ...(options?.requestNo ? { requestNo: options.requestNo } : {}),
        },
        { signal: options?.signal },
      ),
  };
}
