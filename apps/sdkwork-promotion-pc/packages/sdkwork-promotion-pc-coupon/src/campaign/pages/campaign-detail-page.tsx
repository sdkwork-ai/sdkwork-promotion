import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { PROMOTION_CAMPAIGN_PAGE_CSS } from '../campaign-css';
import {
  classifyPromotionCampaignError,
  type PromotionCampaignFailure,
} from '../campaign-error';
import {
  countClaimableCoupons,
  markCouponClaimed,
  type PromotionCampaign,
} from '../campaign-model';
import { createPromotionCampaignCopy } from '../campaign-copy';
import type { PromotionCampaignService } from '../campaign-service';
import { CampaignCountdown } from '../components/campaign-countdown';
import { CampaignCouponCard, CampaignHero } from '../components/campaign-hero';
import {
  CampaignErrorState,
  CampaignSkeleton,
  CampaignToastHost,
  type CampaignToast,
} from '../components/campaign-states';

export type PromotionCampaignPageVariant = 'pc' | 'mobile';

export interface PromotionCampaignDetailPageProps {
  /** Campaign id taken from the route (`/campaigns/:campaignId`). */
  readonly campaignId: string;
  readonly service: PromotionCampaignService;
  /** Host locale tag (`zh-CN`, `en`, …). Defaults to `zh-CN`. */
  readonly locale?: string;
  /** `mobile` renders the H5 layout; `pc` (default) the desktop layout. */
  readonly variant?: PromotionCampaignPageVariant;
  readonly onBack?: () => void;
  /**
   * Sign-in hand-off. The host navigates to its own sign-in flow and returns to
   * this URL afterwards; the page only asks the visitor to sign in.
   */
  readonly onSignIn?: () => void;
  readonly className?: string;
}

type LoadPhase = 'loading' | 'ready' | 'error';

const TOAST_DURATION_MS = 4200;

function failureMessage(
  failure: PromotionCampaignFailure,
  copy: ReturnType<typeof createPromotionCampaignCopy>,
): string {
  return copy.failure[failure];
}

/**
 * Public campaign landing page (PC and H5 layouts).
 *
 * Route contract: `/campaigns/:campaignId` on the hosting renderer. The page
 * loads the campaign anonymously, renders every coupon of the campaign, and
 * claims coupons through the injected service. A scan on a phone lands on the
 * H5 renderer, which is why both layouts share this component and its data flow.
 */
export function PromotionCampaignDetailPage({
  campaignId,
  service,
  locale,
  variant = 'pc',
  onBack,
  onSignIn,
  className,
}: PromotionCampaignDetailPageProps) {
  const copy = useMemo(() => createPromotionCampaignCopy(locale), [locale]);
  const [phase, setPhase] = useState<LoadPhase>('loading');
  const [campaign, setCampaign] = useState<PromotionCampaign | null>(null);
  const [failure, setFailure] = useState<PromotionCampaignFailure>('unknown');
  const [traceId, setTraceId] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [claimingCouponId, setClaimingCouponId] = useState<string | null>(null);
  const [claimingAll, setClaimingAll] = useState(false);
  const [claimAllDone, setClaimAllDone] = useState(0);
  const [claimAllTotal, setClaimAllTotal] = useState(0);
  const [toast, setToast] = useState<CampaignToast | null>(null);
  const [authRequired, setAuthRequired] = useState(false);
  const toastCounter = useRef(0);

  const retry = useCallback(() => {
    setPhase('loading');
    setReloadKey((current) => current + 1);
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    setPhase('loading');
    setFailure('unknown');
    setTraceId(null);
    setAuthRequired(false);
    service
      .loadCampaign(campaignId, { signal: controller.signal })
      .then((loaded) => {
        if (controller.signal.aborted) {
          return;
        }
        setCampaign(loaded);
        setPhase('ready');
      })
      .catch((error: unknown) => {
        if (controller.signal.aborted) {
          return;
        }
        const classified = classifyPromotionCampaignError(error);
        setFailure(classified.failure);
        setTraceId(classified.traceId);
        setPhase('error');
      });
    return () => controller.abort();
  }, [campaignId, reloadKey, service]);

  useEffect(() => {
    if (!toast) {
      return undefined;
    }
    const timer = window.setTimeout(() => setToast(null), TOAST_DURATION_MS);
    return () => window.clearTimeout(timer);
  }, [toast]);

  const pushToast = useCallback((tone: CampaignToast['tone'], message: string) => {
    toastCounter.current += 1;
    setToast({ id: toastCounter.current, tone, message });
  }, []);

  const handleClaim = useCallback(
    async (couponId: string) => {
      const current = campaign;
      if (!current || claimingCouponId || claimingAll) {
        return;
      }
      const coupon = current.coupons.find((item) => item.id === couponId);
      if (!coupon) {
        return;
      }
      setClaimingCouponId(couponId);
      try {
        const updated = await service.claimCoupon(current, couponId);
        setCampaign(updated);
        pushToast('success', copy.claimSuccess(coupon.name));
      } catch (error: unknown) {
        const classified = classifyPromotionCampaignError(error);
        if (classified.failure === 'already_claimed') {
          setCampaign((previous) =>
            previous ? markCouponClaimed(previous, couponId) : previous,
          );
          pushToast('warning', copy.claimAlready);
        } else if (classified.failure === 'authentication_required') {
          setAuthRequired(true);
          pushToast('warning', failureMessage(classified.failure, copy));
        } else {
          pushToast('warning', failureMessage(classified.failure, copy));
        }
      } finally {
        setClaimingCouponId(null);
      }
    },
    [campaign, claimingAll, claimingCouponId, copy, pushToast, service],
  );

  const handleClaimAll = useCallback(async () => {
    const current = campaign;
    if (!current || claimingAll || claimingCouponId) {
      return;
    }
    const targets = current.coupons.filter((coupon) => coupon.state === 'claimable');
    if (targets.length === 0) {
      return;
    }
    setClaimingAll(true);
    setClaimAllDone(0);
    setClaimAllTotal(targets.length);
    try {
      const result = await service.claimAll(current, {
        onProgress: (claimed, total) => {
          setClaimAllDone(claimed);
          setClaimAllTotal(total);
        },
      });
      setCampaign(result.campaign);
      if (result.claimedCount > 0) {
        pushToast('success', copy.claimAllSuccess(result.claimedCount));
      } else if (result.failures.length === 0) {
        pushToast('warning', copy.claimAlready);
      } else {
        if (result.failures.some((item) => item.failure === 'authentication_required')) {
          setAuthRequired(true);
        }
        const firstFailure = result.failures[0];
        if (firstFailure !== undefined) {
          pushToast('warning', failureMessage(firstFailure.failure, copy));
        }
      }
    } finally {
      setClaimingAll(false);
    }
  }, [campaign, claimingAll, claimingCouponId, copy, pushToast, service]);

  const claimableCount = campaign ? countClaimableCoupons(campaign) : 0;
  const showCountdown =
    campaign !== null && (campaign.phase === 'active' || campaign.phase === 'scheduled');
  const countdownTarget =
    campaign !== null && campaign.phase === 'scheduled'
      ? campaign.startsAt
      : campaign?.endsAt ?? '';
  const countdownLabel =
    campaign?.phase === 'scheduled' ? copy.countdownStarts : copy.countdownEnds;
  const showSignIn =
    (authRequired || (phase === 'error' && failure === 'authentication_required'))
    && onSignIn !== undefined;

  const rootClassName = [
    'sdk-campaign',
    variant === 'mobile' ? 'sdk-campaign--mobile' : '',
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div className={rootClassName} data-campaign-id={campaignId} data-variant={variant}>
      <style>{PROMOTION_CAMPAIGN_PAGE_CSS}</style>
      <div className="sdk-campaign__shell">
        <div className="sdk-campaign__topbar">
          {onBack ? (
            <button type="button" className="sdk-campaign__back" onClick={onBack}>
              <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
                <path
                  d="M7.5 2 3.5 6l4 4"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.6"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                />
              </svg>
              {copy.back}
            </button>
          ) : (
            <span />
          )}
          <span className="sdk-campaign__brand">SDKWork Promotion</span>
        </div>

        {phase === 'loading' ? <CampaignSkeleton copy={copy} /> : null}

        {phase === 'error' ? (
          <CampaignErrorState
            copy={copy}
            message={failureMessage(failure, copy)}
            traceId={traceId}
            onRetry={retry}
          />
        ) : null}

        {showSignIn ? (
          <div className="sdk-campaign__signin" role="note">
            <span>{copy.signInRequired}</span>
            <button type="button" onClick={onSignIn}>
              {copy.signIn}
            </button>
          </div>
        ) : null}

        {phase === 'ready' && campaign ? (
          <>
            <CampaignHero
              campaign={campaign}
              copy={copy}
              locale={copy.locale}
              countdown={
                showCountdown && countdownTarget ? (
                  <CampaignCountdown
                    label={countdownLabel}
                    targetIso={countdownTarget}
                    copy={copy}
                  />
                ) : null
              }
            />

            <section className="sdk-campaign__section" aria-labelledby="sdk-campaign-coupons">
              <div className="sdk-campaign__section-head">
                <h2 id="sdk-campaign-coupons" className="sdk-campaign__section-title">
                  {copy.couponsTitle}
                </h2>
                <span className="sdk-campaign__section-meta">
                  {copy.couponsSummary(campaign.coupons.length, claimableCount)}
                </span>
              </div>
              {campaign.coupons.length === 0 ? (
                <p className="sdk-campaign__empty">{copy.emptyCoupons}</p>
              ) : (
                <ul className="sdk-campaign__grid" aria-label={copy.couponsTitle}>
                  {campaign.coupons.map((coupon) => (
                    <CampaignCouponCard
                      key={coupon.id}
                      coupon={coupon}
                      copy={copy}
                      locale={copy.locale}
                      busy={
                        claimingCouponId === coupon.id
                        || (claimingAll && coupon.state !== 'claimed')
                      }
                      onClaim={(target) => void handleClaim(target.id)}
                    />
                  ))}
                </ul>
              )}
            </section>

            <p className="sdk-campaign__footer">{copy.footerNote}</p>

            {variant === 'mobile' && claimableCount > 0 ? (
              <div className="sdk-campaign__bottom-bar">
                <span className="sdk-campaign__bottom-bar-meta">
                  <strong>{copy.couponState.claimable}</strong>
                  {copy.couponsSummary(campaign.coupons.length, claimableCount)}
                </span>
                <button
                  type="button"
                  className="sdk-campaign__claim-all"
                  disabled={claimingAll || claimingCouponId !== null}
                  aria-busy={claimingAll}
                  onClick={() => void handleClaimAll()}
                >
                  {claimingAll
                    ? copy.claimAllProgress(claimAllDone, claimAllTotal)
                    : copy.claimAll}
                </button>
              </div>
            ) : null}

            {variant === 'pc' && claimableCount > 0 ? (
              <div className="sdk-campaign__signin" role="group" aria-label={copy.claimAll}>
                <span>{copy.couponsSummary(campaign.coupons.length, claimableCount)}</span>
                <button
                  type="button"
                  className="sdk-campaign__claim-all"
                  disabled={claimingAll || claimingCouponId !== null}
                  aria-busy={claimingAll}
                  onClick={() => void handleClaimAll()}
                >
                  {claimingAll
                    ? copy.claimAllProgress(claimAllDone, claimAllTotal)
                    : copy.claimAll}
                </button>
              </div>
            ) : null}
          </>
        ) : null}
      </div>
      <CampaignToastHost toast={toast} />
    </div>
  );
}
