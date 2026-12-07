import { describe, expect, it } from 'vitest';

import {
  countClaimableCoupons,
  markCouponClaimed,
  normalizeCampaign,
  normalizeCampaignCoupon,
  resolveCampaignPhase,
} from '../src/campaign/campaign-model';

const ACTIVE_WINDOW = {
  startsAt: '2026-12-01T00:00:00Z',
  endsAt: '2026-12-31T00:00:00Z',
};

function coupon(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    couponId: 'offer-1',
    name: '满 100 减 20',
    type: 'DISCOUNT',
    amount: '20.00',
    minConsume: '100.00',
    remainingCount: '10',
    total: '100',
    getLimit: 1,
    stackable: false,
    startTime: ACTIVE_WINDOW.startsAt,
    endTime: ACTIVE_WINDOW.endsAt,
    canReceive: true,
    claimed: false,
    ...overrides,
  };
}

function campaign(coupons: unknown[] = [coupon()]): Record<string, unknown> {
  return {
    id: 'campaign-1',
    campaignNo: 'CAM-1',
    name: '双十二会员活动',
    description: '领券立减',
    status: 'active',
    ...ACTIVE_WINDOW,
    coupons,
  };
}

const NOW = Date.parse('2026-12-10T00:00:00Z');

describe('campaign model', () => {
  it('normalizes the campaign payload into the page model', () => {
    const model = normalizeCampaign(campaign(), { now: NOW });
    expect(model.id).toBe('campaign-1');
    expect(model.name).toBe('双十二会员活动');
    expect(model.phase).toBe('active');
    expect(model.coupons).toHaveLength(1);
    expect(model.coupons[0]).toMatchObject({
      id: 'offer-1',
      couponType: 'DISCOUNT',
      valueText: '20.00',
      minimumAmount: '100.00',
      remainingCount: 10,
      totalCount: 100,
      perUserLimit: 1,
      state: 'claimable',
    });
  });

  it('unwraps the app API resource envelope from the generated SDK', () => {
    // The generated promotion app SDK unwraps the outer `data`, so a campaign
    // read arrives as `{ item }`; a raw wire body arrives as `{ data: { item } }`.
    const wrapped = normalizeCampaign({ item: campaign() }, { now: NOW });
    expect(wrapped.id).toBe('campaign-1');
    expect(wrapped.coupons).toHaveLength(1);
    const raw = normalizeCampaign({ data: { item: campaign() } }, { now: NOW });
    expect(raw.id).toBe('campaign-1');
  });

  it('derives phase from the campaign window and status', () => {
    expect(
      resolveCampaignPhase('scheduled', ACTIVE_WINDOW.startsAt, ACTIVE_WINDOW.endsAt, NOW),
    ).toBe('active');
    expect(
      resolveCampaignPhase(
        'active',
        ACTIVE_WINDOW.startsAt,
        ACTIVE_WINDOW.endsAt,
        Date.parse('2027-01-05T00:00:00Z'),
      ),
    ).toBe('ended');
    expect(
      resolveCampaignPhase(
        'scheduled',
        ACTIVE_WINDOW.startsAt,
        ACTIVE_WINDOW.endsAt,
        Date.parse('2026-11-01T00:00:00Z'),
      ),
    ).toBe('scheduled');
    expect(resolveCampaignPhase('paused', ACTIVE_WINDOW.startsAt, ACTIVE_WINDOW.endsAt, NOW)).toBe('paused');
    expect(resolveCampaignPhase('cancelled', ACTIVE_WINDOW.startsAt, ACTIVE_WINDOW.endsAt, NOW)).toBe('unavailable');
  });

  it('prefers the server claim state and falls back to stock/window guards', () => {
    expect(normalizeCampaignCoupon(coupon({ claimed: true }), { now: NOW }).state).toBe('claimed');
    expect(
      normalizeCampaignCoupon(coupon({ unavailableReason: 'sold_out' }), { now: NOW }).state,
    ).toBe('sold_out');
    expect(
      normalizeCampaignCoupon(
        coupon({ canReceive: false, remainingCount: '0' }),
        { now: NOW },
      ).state,
    ).toBe('sold_out');
    expect(
      normalizeCampaignCoupon(
        coupon({ canReceive: false, endTime: '2026-12-05T00:00:00Z' }),
        { now: NOW },
      ).state,
    ).toBe('ended');
    expect(
      normalizeCampaignCoupon(
        coupon({ canReceive: false, startTime: '2026-12-20T00:00:00Z', endTime: null }),
        { now: NOW },
      ).state,
    ).toBe('not_started');
  });

  it('deduplicates repeated coupon ids and marks a claimed coupon', () => {
    const model = normalizeCampaign(campaign([coupon(), coupon(), coupon({ couponId: 'offer-2', name: '算力礼包' })]), { now: NOW });
    expect(model.coupons.map((item) => item.id)).toEqual(['offer-1', 'offer-2']);
    expect(countClaimableCoupons(model)).toBe(2);
    const updated = markCouponClaimed(model, 'offer-1');
    expect(updated.coupons[0]?.state).toBe('claimed');
    expect(countClaimableCoupons(updated)).toBe(1);
  });

  it('rejects a payload without a campaign id or name', () => {
    expect(() => normalizeCampaign({ name: '缺少 id' }, { now: NOW })).toThrowError(
      /invalid_payload/,
    );
    expect(() => normalizeCampaign({ id: 'campaign-1' }, { now: NOW })).toThrowError(
      /invalid_payload/,
    );
    expect(() => normalizeCampaign('not-an-object', { now: NOW })).toThrowError(
      /invalid_payload/,
    );
  });
});
