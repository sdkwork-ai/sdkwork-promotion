/**
 * Public campaign landing page (PC + H5) for SDKWork Promotion.
 *
 * Consumed by:
 * - `@sdkwork/promotion-pc-shell` (`/campaigns/:campaignId`, desktop layout),
 * - `@sdkwork/cloudrouter-pc` (public `/campaigns/:campaignId` route), and
 * - `@sdkwork/cloudrouter-h5` (public `/campaigns/:campaignId` route, mobile layout).
 *
 * The hosting application injects a `PromotionCampaignApiPort` backed by the
 * generated `@sdkwork/promotion-app-sdk` client; this package never creates an
 * HTTP client or an auth header.
 */
export {
  PROMOTION_CAMPAIGN_ROUTE_BASE,
  PROMOTION_CAMPAIGN_ROUTE_PATH,
  campaignLandingPath,
} from './campaign-path';

export {
  classifyPromotionCampaignError,
  PromotionCampaignError,
} from './campaign-error';
export type {
  PromotionCampaignErrorOptions,
  PromotionCampaignFailure,
} from './campaign-error';

export {
  countClaimableCoupons,
  markCouponClaimed,
  normalizeCampaign,
  normalizeCampaignCoupon,
  resolveCampaignPhase,
  resolveCouponState,
} from './campaign-model';
export type {
  NormalizeCampaignOptions,
  PromotionCampaign,
  PromotionCampaignCoupon,
  PromotionCampaignPhase,
  PromotionCouponBenefitKind,
  PromotionCouponState,
} from './campaign-model';

export {
  createPromotionCampaignCopy,
  resolvePromotionCampaignLocale,
} from './campaign-copy';
export type {
  PromotionCampaignCopy,
  PromotionCampaignLocale,
} from './campaign-copy';

export { createPromotionCampaignService } from './campaign-service';
export type {
  PromotionCampaignApiPort,
  PromotionCampaignClaimAllResult,
  PromotionCampaignService,
  PromotionCampaignServiceOptions,
} from './campaign-service';

export {
  formatCampaignAmount,
  formatCampaignCurrency,
  formatCampaignDate,
  formatCampaignDateTime,
  parseInstant,
  splitCampaignCountdown,
} from './campaign-format';
export type { CampaignCountdownPart } from './campaign-format';

export { PROMOTION_CAMPAIGN_PAGE_CSS, PROMOTION_CAMPAIGN_PAGE_STYLE_ID } from './campaign-css';

export { CampaignCountdown } from './components/campaign-countdown';
export type { CampaignCountdownProps } from './components/campaign-countdown';
export { CampaignCouponCard, CampaignHero } from './components/campaign-hero';
export type {
  CampaignCouponCardProps,
  CampaignHeroProps,
} from './components/campaign-hero';

export { PromotionCampaignDetailPage } from './pages/campaign-detail-page';
export type {
  PromotionCampaignDetailPageProps,
  PromotionCampaignPageVariant,
} from './pages/campaign-detail-page';
