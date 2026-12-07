/**
 * Campaign landing-page copy (zh-CN / en-US).
 *
 * The page is a public marketing surface reached from a printed QR code, so it
 * must render without the host application's i18n runtime. Copy lives here as
 * plain functions: the same dictionary serves the PC renderer, the H5 renderer,
 * and the tests.
 */
import type { PromotionCampaignFailure } from './campaign-error';
import type {
  PromotionCouponBenefitKind,
  PromotionCampaignPhase,
  PromotionCouponState,
} from './campaign-model';

export type PromotionCampaignLocale = 'zh-CN' | 'en-US';

export interface PromotionCampaignCopy {
  readonly locale: PromotionCampaignLocale;
  readonly back: string;
  readonly heroEyebrow: string;
  readonly campaignNo: (campaignNo: string) => string;
  readonly phase: Readonly<Record<PromotionCampaignPhase, string>>;
  readonly countdownEnds: string;
  readonly countdownStarts: string;
  readonly countdownEnded: string;
  readonly unitDay: string;
  readonly unitHour: string;
  readonly unitMinute: string;
  readonly unitSecond: string;
  readonly schedule: (from: string, to: string) => string;
  readonly couponsTitle: string;
  readonly couponsSummary: (total: number, claimable: number) => string;
  readonly emptyCoupons: string;
  readonly noThreshold: string;
  readonly threshold: (amount: string) => string;
  readonly validUntil: (date: string) => string;
  readonly validFromLabel: (date: string) => string;
  readonly validRange: (from: string, to: string) => string;
  readonly remaining: (count: number) => string;
  readonly unlimited: string;
  readonly perUserLimit: (count: number) => string;
  readonly stackable: string;
  readonly exclusive: string;
  readonly couponState: Readonly<Record<PromotionCouponState, string>>;
  readonly claim: string;
  readonly claiming: string;
  readonly claimAll: string;
  readonly claimAllProgress: (done: number, total: number) => string;
  readonly claimSuccess: (name: string) => string;
  readonly claimAllSuccess: (count: number) => string;
  readonly claimAlready: string;
  readonly signInRequired: string;
  readonly signIn: string;
  readonly loading: string;
  readonly errorTitle: string;
  readonly retry: string;
  readonly failure: Readonly<Record<PromotionCampaignFailure, string>>;
  readonly traceLabel: (traceId: string) => string;
  readonly footerNote: string;
  readonly benefitUnit: Readonly<Record<PromotionCouponBenefitKind, string>>;
  readonly valueOff: string;
  readonly loadingAria: string;
}

const FAILURES: readonly PromotionCampaignFailure[] = [
  'authentication_required',
  'forbidden',
  'not_found',
  'sold_out',
  'already_claimed',
  'not_started',
  'ended',
  'network',
  'invalid_payload',
  'unknown',
];

function buildFailureCopy(
  values: Omit<Record<PromotionCampaignFailure, string>, never>,
): Record<PromotionCampaignFailure, string> {
  const result = {} as Record<PromotionCampaignFailure, string>;
  for (const failure of FAILURES) {
    result[failure] = values[failure];
  }
  return result;
}

const ZH_CN: PromotionCampaignCopy = {
  locale: 'zh-CN',
  back: '返回',
  heroEyebrow: '会员专享活动',
  campaignNo: (campaignNo) => `活动编号 ${campaignNo}`,
  phase: {
    active: '进行中',
    scheduled: '即将开始',
    paused: '已暂停',
    ended: '已结束',
    unavailable: '不可用',
  },
  countdownEnds: '距结束',
  countdownStarts: '距开始',
  countdownEnded: '活动已结束',
  unitDay: '天',
  unitHour: '时',
  unitMinute: '分',
  unitSecond: '秒',
  schedule: (from, to) => `${from} 至 ${to}`,
  couponsTitle: '活动优惠券',
  couponsSummary: (total, claimable) => `共 ${total} 张优惠券，${claimable} 张可领取`,
  emptyCoupons: '活动暂未配置优惠券，请稍后再来',
  noThreshold: '无门槛',
  threshold: (amount) => `满 ${amount} 可用`,
  validUntil: (date) => `有效期至 ${date}`,
  validFromLabel: (date) => `自 ${date} 起可用`,
  validRange: (from, to) => `${from} 至 ${to}`,
  remaining: (count) => `仅剩 ${count} 张`,
  unlimited: '不限量',
  perUserLimit: (count) => `每人限领 ${count} 张`,
  stackable: '可叠加',
  exclusive: '不可叠加',
  couponState: {
    claimable: '可领取',
    claimed: '已领取',
    sold_out: '已抢光',
    not_started: '未开始',
    ended: '已结束',
  },
  claim: '立即领取',
  claiming: '领取中',
  claimAll: '一键领取',
  claimAllProgress: (done, total) => `领取中 ${done}/${total}`,
  claimSuccess: (name) => `「${name}」领取成功，可在优惠券中心查看`,
  claimAllSuccess: (count) => `已成功领取 ${count} 张优惠券，可在优惠券中心查看`,
  claimAlready: '该优惠券已领取',
  signInRequired: '登录后即可领取优惠券',
  signIn: '去登录',
  loading: '正在加载活动信息',
  errorTitle: '活动加载失败',
  retry: '重新加载',
  failure: buildFailureCopy({
    authentication_required: '请先登录后再领取优惠券',
    forbidden: '当前账号无权领取该优惠券',
    not_found: '活动不存在或已下线',
    sold_out: '优惠券已被抢光，下次再来',
    already_claimed: '该优惠券已领取',
    not_started: '活动尚未开始',
    ended: '活动已结束',
    network: '网络异常，请稍后重试',
    invalid_payload: '活动数据异常，请稍后重试',
    unknown: '操作失败，请稍后重试',
  }),
  traceLabel: (traceId) => `追踪号 ${traceId}`,
  footerNote: '优惠券领取后自动发放至账户，请在优惠券中心查看使用规则。',
  benefitUnit: {
    token_bank_credit: '算力',
    points_credit: '积分',
    cash_credit: '余额',
    subscription: '权益',
  },
  valueOff: '元',
  loadingAria: '正在加载活动详情',
};

const EN_US: PromotionCampaignCopy = {
  locale: 'en-US',
  back: 'Back',
  heroEyebrow: 'Members-only campaign',
  campaignNo: (campaignNo) => `Campaign ${campaignNo}`,
  phase: {
    active: 'Live',
    scheduled: 'Starts soon',
    paused: 'Paused',
    ended: 'Ended',
    unavailable: 'Unavailable',
  },
  countdownEnds: 'Ends in',
  countdownStarts: 'Starts in',
  countdownEnded: 'Campaign ended',
  unitDay: 'd',
  unitHour: 'h',
  unitMinute: 'm',
  unitSecond: 's',
  schedule: (from, to) => `${from} – ${to}`,
  couponsTitle: 'Campaign coupons',
  couponsSummary: (total, claimable) =>
    `${total} ${total === 1 ? 'coupon' : 'coupons'}, ${claimable} available to claim`,
  emptyCoupons: 'No coupons have been configured for this campaign yet.',
  noThreshold: 'No minimum spend',
  threshold: (amount) => `Spend ${amount}`,
  validUntil: (date) => `Valid until ${date}`,
  validFromLabel: (date) => `Valid from ${date}`,
  validRange: (from, to) => `${from} – ${to}`,
  remaining: (count) => `${count} left`,
  unlimited: 'Unlimited',
  perUserLimit: (count) => `Limit ${count} per member`,
  stackable: 'Stackable',
  exclusive: 'Not stackable',
  couponState: {
    claimable: 'Available',
    claimed: 'Claimed',
    sold_out: 'Sold out',
    not_started: 'Not started',
    ended: 'Ended',
  },
  claim: 'Claim now',
  claiming: 'Claiming',
  claimAll: 'Claim all',
  claimAllProgress: (done, total) => `Claiming ${done}/${total}`,
  claimSuccess: (name) => `"${name}" claimed. Find it in your coupon wallet.`,
  claimAllSuccess: (count) => `${count} coupons claimed. Find them in your coupon wallet.`,
  claimAlready: 'This coupon is already claimed',
  signInRequired: 'Sign in to claim campaign coupons',
  signIn: 'Sign in',
  loading: 'Loading campaign',
  errorTitle: 'The campaign could not be loaded',
  retry: 'Try again',
  failure: buildFailureCopy({
    authentication_required: 'Sign in before claiming a coupon',
    forbidden: 'This account cannot claim the coupon',
    not_found: 'The campaign does not exist or is no longer available',
    sold_out: 'This coupon is sold out',
    already_claimed: 'This coupon is already claimed',
    not_started: 'The campaign has not started yet',
    ended: 'The campaign has ended',
    network: 'Network error. Please try again.',
    invalid_payload: 'The campaign data is invalid. Please try again.',
    unknown: 'Something went wrong. Please try again.',
  }),
  traceLabel: (traceId) => `Trace ${traceId}`,
  footerNote: 'Claimed coupons are issued to your account. Check the coupon wallet for usage rules.',
  benefitUnit: {
    token_bank_credit: 'compute credits',
    points_credit: 'points',
    cash_credit: 'balance',
    subscription: 'benefit',
  },
  valueOff: 'off',
  loadingAria: 'Loading campaign details',
};

/**
 * Resolves a host locale tag to one of the two authored dictionaries.
 *
 * The SDKWork locale negotiation uses `Accept-Language` semantics, so the tag
 * arrives as `zh-CN`, `zh-Hans-CN`, `en`, `en-GB`, …; the language primary
 * subtag is the only part this page needs.
 */
export function resolvePromotionCampaignLocale(
  locale: string | undefined | null,
): PromotionCampaignLocale {
  const normalized = (locale ?? '').trim().toLowerCase();
  return normalized.startsWith('zh') ? 'zh-CN' : 'en-US';
}

/** Returns the immutable copy dictionary for a locale tag. */
export function createPromotionCampaignCopy(
  locale: string | undefined | null,
): PromotionCampaignCopy {
  return resolvePromotionCampaignLocale(locale) === 'zh-CN' ? ZH_CN : EN_US;
}
