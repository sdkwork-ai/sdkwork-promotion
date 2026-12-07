import { describe, expect, it, vi } from 'vitest';

import { classifyPromotionCampaignError } from '../src/campaign/campaign-error';
import { normalizeCampaign } from '../src/campaign/campaign-model';
import { createPromotionCampaignService } from '../src/campaign/campaign-service';

const NOW = Date.parse('2026-12-10T00:00:00Z');

function payload(overrides: Record<string, unknown> = {}) {
  return {
    id: 'campaign-1',
    campaignNo: 'CAM-1',
    name: '双十二会员活动',
    status: 'active',
    startsAt: '2026-12-01T00:00:00Z',
    endsAt: '2026-12-31T00:00:00Z',
    coupons: [
      {
        couponId: 'offer-1',
        name: '满 100 减 20',
        type: 'DISCOUNT',
        amount: '20.00',
        minConsume: '100.00',
        remainingCount: '10',
        getLimit: 1,
        canReceive: true,
        claimed: false,
      },
      {
        couponId: 'offer-2',
        name: '算力礼包',
        type: 'GIFT',
        benefitKind: 'token_bank_credit',
        amount: '500',
        remainingCount: '5',
        getLimit: 1,
        canReceive: true,
        claimed: false,
      },
    ],
    ...overrides,
  };
}

describe('campaign service', () => {
  it('loads and normalizes a campaign', async () => {
    const port = {
      retrieveCampaign: vi.fn().mockResolvedValue(payload()),
      claimCoupon: vi.fn(),
    };
    const service = createPromotionCampaignService(port, { now: () => NOW });
    const campaign = await service.loadCampaign('campaign-1');
    expect(campaign.coupons).toHaveLength(2);
    expect(port.retrieveCampaign).toHaveBeenCalledWith('campaign-1', { signal: undefined });
  });

  it('maps a missing campaign to a not_found failure', async () => {
    const port = {
      retrieveCampaign: vi.fn().mockRejectedValue({ httpStatus: 404, message: 'not found' }),
      claimCoupon: vi.fn(),
    };
    const service = createPromotionCampaignService(port);
    await expect(service.loadCampaign('missing')).rejects.toMatchObject({
      failure: 'not_found',
    });
  });

  it('claims a coupon and refreshes the campaign', async () => {
    const port = {
      retrieveCampaign: vi
        .fn()
        .mockResolvedValueOnce(payload())
        .mockResolvedValueOnce(
          payload({
            coupons: [
              {
                couponId: 'offer-1',
                name: '满 100 减 20',
                type: 'DISCOUNT',
                amount: '20.00',
                remainingCount: '9',
                getLimit: 1,
                canReceive: false,
                claimed: true,
              },
            ],
          }),
        ),
      claimCoupon: vi.fn().mockResolvedValue({ id: 'user-coupon-1' }),
    };
    const service = createPromotionCampaignService(port, {
      now: () => NOW,
      requestNo: () => 'req-1',
    });
    const campaign = await service.loadCampaign('campaign-1');
    const updated = await service.claimCoupon(campaign, 'offer-1');
    expect(port.claimCoupon).toHaveBeenCalledWith('offer-1', {
      requestNo: 'req-1',
      signal: undefined,
    });
    expect(updated.coupons[0]?.state).toBe('claimed');
  });

  it('keeps the claim when the refresh after a claim fails', async () => {
    const port = {
      retrieveCampaign: vi
        .fn()
        .mockResolvedValueOnce(payload())
        .mockRejectedValueOnce({ code: 'NETWORK_ERROR', message: 'offline' }),
      claimCoupon: vi.fn().mockResolvedValue({ id: 'user-coupon-1' }),
    };
    const service = createPromotionCampaignService(port, { now: () => NOW });
    const campaign = await service.loadCampaign('campaign-1');
    const updated = await service.claimCoupon(campaign, 'offer-1');
    expect(updated.coupons[0]?.state).toBe('claimed');
  });

  it('refuses to claim a coupon that is not claimable', async () => {
    const port = {
      retrieveCampaign: vi.fn(),
      claimCoupon: vi.fn(),
    };
    const service = createPromotionCampaignService(port, { now: () => NOW });
    const campaign = normalizeCampaign(
      payload({
        coupons: [
          {
            couponId: 'offer-1',
            name: '已抢光',
            type: 'DISCOUNT',
            amount: '20.00',
            remainingCount: '0',
            canReceive: false,
            claimed: false,
          },
        ],
      }),
      { now: NOW },
    );
    await expect(service.claimCoupon(campaign, 'offer-1')).rejects.toMatchObject({
      failure: 'sold_out',
    });
    expect(port.claimCoupon).not.toHaveBeenCalled();
  });

  it('claims every claimable coupon one at a time', async () => {
    const port = {
      retrieveCampaign: vi.fn().mockResolvedValue(payload()),
      claimCoupon: vi.fn().mockResolvedValue({ id: 'user-coupon' }),
    };
    const service = createPromotionCampaignService(port, { now: () => NOW });
    const campaign = await service.loadCampaign('campaign-1');
    const progress: number[] = [];
    const result = await service.claimAll(campaign, {
      onProgress: (claimed) => progress.push(claimed),
    });
    expect(result.claimedCount).toBe(2);
    expect(result.failures).toHaveLength(0);
    expect(port.claimCoupon).toHaveBeenCalledTimes(2);
    expect(progress).toEqual([1, 2]);
  });

  it('classifies SDK errors into the closed failure set', () => {
    expect(classifyPromotionCampaignError({ code: 'UNAUTHORIZED' }).failure).toBe(
      'authentication_required',
    );
    expect(classifyPromotionCampaignError({ httpStatus: 403 }).failure).toBe('forbidden');
    expect(
      classifyPromotionCampaignError({ problem: { detail: 'coupon already claimed' } }).failure,
    ).toBe('already_claimed');
    expect(
      classifyPromotionCampaignError({ message: 'insufficient stock' }).failure,
    ).toBe('sold_out');
    expect(classifyPromotionCampaignError(new Error('boom')).failure).toBe('unknown');
  });
});
