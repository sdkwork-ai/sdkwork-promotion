/**
 * Campaign landing-page model and wire normalizer.
 *
 * The page is opened by scanning a printed QR code, so it must survive a wire
 * payload that is older, newer, or partially populated. Every field is read
 * defensively here; React components only ever see `PromotionCampaign`.
 */
import { PromotionCampaignError } from './campaign-error';

/** Lifecycle phase the landing page renders. */
export type PromotionCampaignPhase =
  | 'active'
  | 'scheduled'
  | 'paused'
  | 'ended'
  | 'unavailable';

/** Per-coupon claim state shown on the coupon ticket. */
export type PromotionCouponState =
  | 'claimable'
  | 'claimed'
  | 'sold_out'
  | 'not_started'
  | 'ended';

/** Coupon value family, mirroring `CouponBenefit` on the app API. */
export type PromotionCouponBenefitKind =
  | 'token_bank_credit'
  | 'points_credit'
  | 'cash_credit'
  | 'subscription';

export interface PromotionCampaignCoupon {
  readonly id: string;
  readonly name: string;
  readonly description: string | null;
  /** `DISCOUNT` (money off), `GIFT` (asset grant), or `UNKNOWN`. */
  readonly couponType: 'DISCOUNT' | 'GIFT' | 'UNKNOWN';
  readonly benefitKind: PromotionCouponBenefitKind | null;
  /** Major-unit decimal string for a discount (for example `20.00`). */
  readonly valueText: string;
  readonly currencyCode: string;
  /** Minimum spend in major units, or `null` when there is no threshold. */
  readonly minimumAmount: string | null;
  readonly remainingCount: number | null;
  readonly totalCount: number | null;
  readonly perUserLimit: number;
  readonly stackable: boolean;
  readonly validFrom: string;
  readonly validUntil: string | null;
  readonly claimFrom: string | null;
  readonly claimUntil: string | null;
  readonly state: PromotionCouponState;
}

export interface PromotionCampaign {
  readonly id: string;
  readonly campaignNo: string;
  readonly name: string;
  readonly description: string | null;
  readonly status: string;
  readonly phase: PromotionCampaignPhase;
  readonly startsAt: string;
  readonly endsAt: string | null;
  readonly coupons: readonly PromotionCampaignCoupon[];
}

export interface NormalizeCampaignOptions {
  /** Milliseconds since epoch; injectable so tests are deterministic. */
  readonly now?: number;
}

type UnknownRecord = Record<string, unknown>;

function asRecord(value: unknown): UnknownRecord | null {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
    ? (value as UnknownRecord)
    : null;
}

function asArray(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [];
}

/**
 * Unwraps the resource envelope of the app API.
 *
 * The generated promotion app SDK unwraps the outer `data` of a
 * `SdkWorkApiResponse`, so a single-resource read arrives as `{ item }` (and a
 * host that passes the raw wire body arrives as `{ data: { item } }`). The page
 * model is built from the item either way; accepting a bare item keeps the
 * fixture shape obvious in tests and in the marketing preview.
 */
function unwrapResourceItem(value: unknown): unknown {
  const record = asRecord(value);
  if (!record) {
    return value;
  }
  if (record['item'] !== undefined) {
    return record['item'];
  }
  const data = asRecord(record['data']);
  if (data && data['item'] !== undefined) {
    return data['item'];
  }
  return value;
}

function text(value: unknown): string {
  if (typeof value === 'string') {
    return value.trim();
  }
  if (typeof value === 'number' && Number.isFinite(value)) {
    return String(value);
  }
  return '';
}

function optionalText(value: unknown): string | null {
  const normalized = text(value);
  return normalized ? normalized : null;
}

function integer(value: unknown): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) {
    return Math.trunc(value);
  }
  if (typeof value === 'string' && value.trim()) {
    const parsed = Number(value);
    return Number.isFinite(parsed) ? Math.trunc(parsed) : null;
  }
  return null;
}

function boolean(value: unknown): boolean {
  return value === true || value === 'true' || value === 1 || value === '1';
}

function instant(value: unknown): number | null {
  const raw = text(value);
  if (!raw) {
    return null;
  }
  const millis = Date.parse(raw.includes('T') ? raw : raw.replace(' ', 'T') + 'Z');
  return Number.isFinite(millis) ? millis : null;
}

/**
 * Resolves the campaign phase from its persisted status and window.
 *
 * The admin state machine can lag the clock (a campaign still `scheduled` after
 * its start), so the window decides between `scheduled`, `active`, and `ended`;
 * only paused/unavailable are taken from the persisted status.
 */
export function resolveCampaignPhase(
  status: string,
  startsAt: string,
  endsAt: string | null,
  now: number,
): PromotionCampaignPhase {
  const normalized = status.trim().toLowerCase();
  if (normalized === 'paused' || normalized === 'draft' || normalized === 'archived') {
    return 'paused';
  }
  if (normalized === 'cancelled') {
    return 'unavailable';
  }
  const starts = instant(startsAt);
  const ends = instant(endsAt);
  if (ends !== null && now > ends) {
    return 'ended';
  }
  if (starts !== null && now < starts) {
    return 'scheduled';
  }
  if (normalized === 'ended') {
    return 'ended';
  }
  return 'active';
}

const COUPON_STATES: ReadonlySet<string> = new Set([
  'claimed',
  'sold_out',
  'not_started',
  'ended',
]);

/**
 * Resolves one coupon's claim state.
 *
 * The server owns the decision (`claimed` + the machine-readable
 * `unavailableReason`), but a page rendered from a stale response must still not
 * offer a claim that cannot succeed, so the local window and stock counters act
 * as a fallback.
 */
export function resolveCouponState(
  wire: UnknownRecord,
  now: number,
): PromotionCouponState {
  if (boolean(wire.claimed)) {
    return 'claimed';
  }
  const reason = text(wire.unavailableReason).toLowerCase();
  if (COUPON_STATES.has(reason)) {
    return reason as PromotionCouponState;
  }
  if (boolean(wire.canReceive)) {
    return 'claimable';
  }
  const remaining = integer(wire.remainingCount);
  if (remaining !== null && remaining <= 0) {
    return 'sold_out';
  }
  const claimStarts = instant(wire.claimStartTime);
  const claimEnds = instant(wire.claimEndTime);
  if (claimEnds !== null && now > claimEnds) {
    return 'ended';
  }
  if (claimStarts !== null && now < claimStarts) {
    return 'not_started';
  }
  const starts = instant(wire.startTime);
  const ends = instant(wire.endTime);
  if (ends !== null && now > ends) {
    return 'ended';
  }
  if (starts !== null && now < starts) {
    return 'not_started';
  }
  return 'sold_out';
}

function resolveBenefitKind(value: unknown): PromotionCouponBenefitKind | null {
  const normalized = text(value).toLowerCase();
  switch (normalized) {
    case 'token_bank_credit':
    case 'points_credit':
    case 'cash_credit':
    case 'subscription':
      return normalized;
    default:
      return null;
  }
}

function resolveCouponType(value: unknown): 'DISCOUNT' | 'GIFT' | 'UNKNOWN' {
  const normalized = text(value).toUpperCase();
  if (normalized === 'DISCOUNT' || normalized === 'GIFT') {
    return normalized;
  }
  return 'UNKNOWN';
}

/** Normalizes one coupon entry of the campaign landing payload. */
export function normalizeCampaignCoupon(
  value: unknown,
  options: NormalizeCampaignOptions = {},
): PromotionCampaignCoupon {
  const wire = asRecord(value);
  if (!wire) {
    throw new PromotionCampaignError('invalid_payload');
  }
  const id = text(wire.couponId) || text(wire.id);
  const name = text(wire.name);
  if (!id || !name) {
    throw new PromotionCampaignError('invalid_payload');
  }
  const now = options.now ?? Date.now();
  return {
    id,
    name,
    description: optionalText(wire.description),
    couponType: resolveCouponType(wire.type),
    benefitKind: resolveBenefitKind(wire.benefitKind),
    valueText: text(wire.amount) || '0',
    currencyCode: text(wire.benefitCurrencyCode) || 'CNY',
    minimumAmount: optionalText(wire.minConsume),
    remainingCount: integer(wire.remainingCount),
    totalCount: integer(wire.total),
    perUserLimit: integer(wire.getLimit) ?? 1,
    stackable: boolean(wire.stackable),
    validFrom: text(wire.startTime),
    validUntil: optionalText(wire.endTime),
    claimFrom: optionalText(wire.claimStartTime),
    claimUntil: optionalText(wire.claimEndTime),
    state: resolveCouponState(wire, now),
  };
}

/** Normalizes the campaign landing payload into the page model. */
export function normalizeCampaign(
  value: unknown,
  options: NormalizeCampaignOptions = {},
): PromotionCampaign {
  const wire = asRecord(unwrapResourceItem(value));
  if (!wire) {
    throw new PromotionCampaignError('invalid_payload');
  }
  const id = text(wire.id);
  const name = text(wire.name);
  if (!id || !name) {
    throw new PromotionCampaignError('invalid_payload');
  }
  const now = options.now ?? Date.now();
  const startsAt = text(wire.startsAt);
  const endsAt = optionalText(wire.endsAt);
  const coupons = asArray(wire.coupons)
    .map((coupon) => normalizeCampaignCoupon(coupon, { now }))
    .filter((coupon, index, all) => all.findIndex((item) => item.id === coupon.id) === index);
  return {
    id,
    campaignNo: text(wire.campaignNo),
    name,
    description: optionalText(wire.description),
    status: text(wire.status),
    phase: resolveCampaignPhase(text(wire.status), startsAt, endsAt, now),
    startsAt,
    endsAt,
    coupons,
  };
}

/** Returns the copy of a campaign with one coupon marked as claimed. */
export function markCouponClaimed(
  campaign: PromotionCampaign,
  couponId: string,
): PromotionCampaign {
  return {
    ...campaign,
    coupons: campaign.coupons.map((coupon) =>
      coupon.id === couponId && coupon.state !== 'claimed'
        ? { ...coupon, state: 'claimed' as const }
        : coupon,
    ),
  };
}

/** Number of coupons whose claim action is currently available. */
export function countClaimableCoupons(campaign: PromotionCampaign): number {
  return campaign.coupons.filter((coupon) => coupon.state === 'claimable').length;
}
