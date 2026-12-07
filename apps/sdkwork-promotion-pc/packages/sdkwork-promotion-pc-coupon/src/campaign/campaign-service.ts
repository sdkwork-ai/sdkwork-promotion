/**
 * Campaign landing-page service.
 *
 * The package owns the data flow (`UI → service → injected SDK port`) and never
 * creates an HTTP client or an auth header itself: the hosting application
 * injects a port backed by the generated `@sdkwork/promotion-app-sdk` client.
 * That keeps the same page usable from the promotion PC shell, the Cloud Router
 * PC portal, and the Cloud Router H5 renderer without any of them re-implementing
 * the coupon rules.
 */
import {
  classifyPromotionCampaignError,
  PromotionCampaignError,
} from './campaign-error';
import {
  markCouponClaimed,
  normalizeCampaign,
  type PromotionCampaign,
} from './campaign-model';

/**
 * Minimal transport surface the page depends on.
 *
 * It is intentionally structural: the generated app SDK client satisfies it
 * (`promotions.campaigns.retrieve` / `promotions.userCoupons.claims.create`), and
 * tests can satisfy it with an in-memory double.
 */
export interface PromotionCampaignApiPort {
  retrieveCampaign(campaignId: string, options?: { signal?: AbortSignal }): Promise<unknown>;
  claimCoupon(
    offerId: string,
    options?: { signal?: AbortSignal; requestNo?: string },
  ): Promise<unknown>;
}

export interface PromotionCampaignServiceOptions {
  /** Errors a claim with this message reports as "already claimed" are mapped. */
  readonly now?: () => number;
  /** Idempotency request number factory; injectable for deterministic tests. */
  readonly requestNo?: () => string;
}

export interface PromotionCampaignClaimAllResult {
  readonly campaign: PromotionCampaign;
  readonly claimedCount: number;
  readonly failures: readonly PromotionCampaignError[];
}

export interface PromotionCampaignService {
  /** Loads and normalizes one campaign landing payload. */
  loadCampaign(campaignId: string, options?: { signal?: AbortSignal }): Promise<PromotionCampaign>;
  /**
   * Claims one coupon and returns the refreshed campaign.
   *
   * A failed refresh after a successful claim falls back to the optimistic
   * `claimed` state instead of reporting the claim as failed: the coupon exists
   * in the member's wallet at that point, and telling the member otherwise would
   * invite a duplicate claim.
   */
  claimCoupon(
    campaign: PromotionCampaign,
    couponId: string,
    options?: { signal?: AbortSignal },
  ): Promise<PromotionCampaign>;
  /**
   * Claims every currently claimable coupon, one at a time (bounded work; the
   * app API applies per-user stock limits per request).
   */
  claimAll(
    campaign: PromotionCampaign,
    options?: {
      signal?: AbortSignal;
      /** Called after every settled claim with `(claimedSoFar, total)`. */
      onProgress?: (claimed: number, total: number) => void;
    },
  ): Promise<PromotionCampaignClaimAllResult>;
}

function defaultRequestNo(): string {
  const random = Math.random().toString(36).slice(2, 10);
  return `campaign-claim-${Date.now()}-${random}`;
}

function isAbortError(error: unknown): boolean {
  return (
    (error instanceof Error && error.name === 'AbortError')
    || (typeof error === 'object'
      && error !== null
      && (error as { code?: unknown }).code === 'CANCELLED')
  );
}

/** Creates the campaign landing-page service over an injected SDK port. */
export function createPromotionCampaignService(
  port: PromotionCampaignApiPort,
  options: PromotionCampaignServiceOptions = {},
): PromotionCampaignService {
  const now = options.now ?? (() => Date.now());
  const requestNo = options.requestNo ?? defaultRequestNo;

  const service: PromotionCampaignService = {
    async loadCampaign(campaignId, loadOptions) {
      const id = campaignId.trim();
      if (!id) {
        throw new PromotionCampaignError('invalid_payload');
      }
      let payload: unknown;
      try {
        payload = await port.retrieveCampaign(id, { signal: loadOptions?.signal });
      } catch (error) {
        if (isAbortError(error)) {
          throw error;
        }
        throw classifyPromotionCampaignError(error);
      }
      try {
        return normalizeCampaign(payload, { now: now() });
      } catch (error) {
        if (error instanceof PromotionCampaignError) {
          throw error;
        }
        throw new PromotionCampaignError('invalid_payload', { cause: error });
      }
    },

    async claimCoupon(campaign, couponId, claimOptions) {
      const coupon = campaign.coupons.find((item) => item.id === couponId);
      if (!coupon) {
        throw new PromotionCampaignError('invalid_payload');
      }
      if (coupon.state === 'claimed') {
        throw new PromotionCampaignError('already_claimed');
      }
      if (coupon.state !== 'claimable') {
        throw new PromotionCampaignError(
          coupon.state === 'sold_out'
            ? 'sold_out'
            : coupon.state === 'not_started'
              ? 'not_started'
              : 'ended',
        );
      }
      try {
        await port.claimCoupon(coupon.id, {
          requestNo: requestNo(),
          signal: claimOptions?.signal,
        });
      } catch (error) {
        if (isAbortError(error)) {
          throw error;
        }
        throw classifyPromotionCampaignError(error);
      }
      try {
        return await service.loadCampaign(campaign.id, { signal: claimOptions?.signal });
      } catch (error) {
        if (isAbortError(error)) {
          throw error;
        }
        return markCouponClaimed(campaign, coupon.id);
      }
    },

    async claimAll(campaign, claimOptions) {
      let current = campaign;
      let claimedCount = 0;
      const failures: PromotionCampaignError[] = [];
      const targets = campaign.coupons.filter((coupon) => coupon.state === 'claimable');
      for (const target of targets) {
        if (claimOptions?.signal?.aborted) {
          break;
        }
        try {
          current = await service.claimCoupon(current, target.id, claimOptions);
          claimedCount += 1;
        } catch (error) {
          const failure = classifyPromotionCampaignError(error);
          if (failure.failure === 'already_claimed') {
            current = markCouponClaimed(current, target.id);
            claimOptions?.onProgress?.(claimedCount, targets.length);
            continue;
          }
          failures.push(failure);
          claimOptions?.onProgress?.(claimedCount, targets.length);
          continue;
        }
        claimOptions?.onProgress?.(claimedCount, targets.length);
      }
      return { campaign: current, claimedCount, failures };
    },
  };

  return service;
}
