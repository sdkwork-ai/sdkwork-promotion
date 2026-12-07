import type { ReactNode } from 'react';

import type { PromotionCampaignCopy } from '../campaign-copy';
import {
  formatCampaignAmount,
  formatCampaignCurrency,
  formatCampaignDate,
} from '../campaign-format';
import type { PromotionCampaign, PromotionCampaignCoupon } from '../campaign-model';

export interface CampaignHeroProps {
  readonly campaign: PromotionCampaign;
  readonly copy: PromotionCampaignCopy;
  readonly locale: string;
  /** Live countdown block owned by the page (it needs the ticker). */
  readonly countdown?: ReactNode;
}

/**
 * Campaign identity block: name, description, status, schedule, and the live
 * countdown. Everything an offline QR-code visitor needs to trust the page at a
 * glance lives here.
 */
export function CampaignHero({ campaign, copy, locale, countdown }: CampaignHeroProps) {
  const startsAt = formatCampaignDate(campaign.startsAt, locale);
  const endsAt = campaign.endsAt ? formatCampaignDate(campaign.endsAt, locale) : '';
  return (
    <section className="sdk-campaign__hero" aria-labelledby="sdk-campaign-title">
      <div className="sdk-campaign__hero-main">
        <div className="sdk-campaign__headline">
          <span className="sdk-campaign__eyebrow">{copy.heroEyebrow}</span>
          <h1 id="sdk-campaign-title" className="sdk-campaign__title">
            {campaign.name}
          </h1>
          {campaign.description ? (
            <p className="sdk-campaign__desc">{campaign.description}</p>
          ) : null}
          <div className="sdk-campaign__meta">
            <span className={`sdk-campaign__status sdk-campaign__status--${campaign.phase}`}>
              <span className="sdk-campaign__status-dot" aria-hidden="true" />
              {copy.phase[campaign.phase]}
            </span>
            {campaign.campaignNo ? (
              <span className="sdk-campaign__chip">{copy.campaignNo(campaign.campaignNo)}</span>
            ) : null}
            {startsAt ? (
              <span className="sdk-campaign__chip">
                {endsAt ? copy.schedule(startsAt, endsAt) : startsAt}
              </span>
            ) : null}
          </div>
        </div>
        {countdown ? <div className="sdk-campaign__countdown">{countdown}</div> : null}
      </div>
    </section>
  );
}

export interface CampaignCouponCardProps {
  readonly coupon: PromotionCampaignCoupon;
  readonly copy: PromotionCampaignCopy;
  readonly locale: string;
  readonly busy: boolean;
  readonly onClaim: (coupon: PromotionCampaignCoupon) => void;
}

function couponValueDisplay(
  coupon: PromotionCampaignCoupon,
  copy: PromotionCampaignCopy,
  locale: string,
): { amount: string; unit: string } {
  const isBenefit = coupon.couponType === 'GIFT' || coupon.benefitKind !== null;
  if (isBenefit) {
    const kind = coupon.benefitKind;
    return {
      amount: formatCampaignAmount(coupon.valueText, locale),
      unit: kind ? copy.benefitUnit[kind] : '',
    };
  }
  return {
    amount: formatCampaignCurrency(coupon.valueText, coupon.currencyCode, locale),
    unit: '',
  };
}

/**
 * One coupon ticket.
 *
 * The ticket mirrors common Chinese membership-coupon layouts: a value panel,
 * a perforated divider, the offer terms, and one primary action whose label is
 * the coupon state. Unclaimable states stay visible but are never actionable.
 */
export function CampaignCouponCard({
  coupon,
  copy,
  locale,
  busy,
  onClaim,
}: CampaignCouponCardProps) {
  const { amount, unit } = couponValueDisplay(coupon, copy, locale);
  const isBenefit = coupon.couponType === 'GIFT' || coupon.benefitKind !== null;
  const claimable = coupon.state === 'claimable';
  const claimed = coupon.state === 'claimed';
  const muted = coupon.state === 'sold_out' || coupon.state === 'ended';
  const condition = coupon.minimumAmount
    ? copy.threshold(formatCampaignCurrency(coupon.minimumAmount, coupon.currencyCode, locale))
    : copy.noThreshold;
  const validFrom = formatCampaignDate(coupon.validFrom, locale);
  const validUntil = coupon.validUntil
    ? formatCampaignDate(coupon.validUntil, locale)
    : '';
  const validity = validUntil
    ? copy.validUntil(validUntil)
    : validFrom
      ? copy.validFromLabel(validFrom)
      : '';
  const stateLabel = copy.couponState[coupon.state];
  const className = [
    'sdk-coupon',
    claimed ? 'sdk-coupon--claimed' : '',
    muted ? 'sdk-coupon--muted' : '',
  ]
    .filter(Boolean)
    .join(' ');
  const stockLabel =
    coupon.remainingCount === null
      ? copy.unlimited
      : coupon.remainingCount <= 0
        ? copy.couponState.sold_out
        : copy.remaining(coupon.remainingCount);

  return (
    <li className={className}>
      <div
        className={`sdk-coupon__value${isBenefit ? ' sdk-coupon__value--gift' : ''}`}
        aria-label={`${amount}${unit ? ` ${unit}` : ''}`}
      >
        <span className="sdk-coupon__amount">
          {amount}
          {unit ? <small>{unit}</small> : null}
        </span>
        <span className="sdk-coupon__value-label">{condition}</span>
      </div>
      <span className="sdk-coupon__notch sdk-coupon__notch--top" aria-hidden="true" />
      <span className="sdk-coupon__notch sdk-coupon__notch--bottom" aria-hidden="true" />
      <div className="sdk-coupon__body">
        {coupon.state === 'claimed' ? (
          <span className="sdk-coupon__stamp">{stateLabel}</span>
        ) : null}
        <h3 className="sdk-coupon__name">{coupon.name}</h3>
        {coupon.description ? <p className="sdk-coupon__desc">{coupon.description}</p> : null}
        <div className="sdk-coupon__facts">
          {validity ? <span className="sdk-coupon__fact">{validity}</span> : null}
          <span className="sdk-coupon__fact">
            {coupon.stackable ? copy.stackable : copy.exclusive}
          </span>
          <span className="sdk-coupon__fact">{copy.perUserLimit(coupon.perUserLimit)}</span>
        </div>
        <div className="sdk-coupon__foot">
          <span
            className={`sdk-coupon__stock${claimable ? '' : ' sdk-coupon__stock--calm'}`}
          >
            {stockLabel}
          </span>
          <button
            type="button"
            className={`sdk-coupon__action${claimable ? '' : ' sdk-coupon__action--quiet'}`}
            disabled={!claimable || busy}
            aria-busy={busy && claimable}
            onClick={() => onClaim(coupon)}
          >
            {busy && claimable ? copy.claiming : claimable ? copy.claim : stateLabel}
          </button>
        </div>
      </div>
    </li>
  );
}
