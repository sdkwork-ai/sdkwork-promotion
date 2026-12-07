import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import {
  createPromotionCampaignService,
  PromotionCampaignDetailPage,
} from '../src/campaign';

const NOW = Date.parse('2026-12-10T00:00:00Z');

function payload(coupons: unknown[] = defaultCoupons()) {
  return {
    id: 'campaign-1',
    campaignNo: 'CAM-1',
    name: '双十二会员活动',
    description: '领券立减，先到先得',
    status: 'active',
    startsAt: '2026-12-01T00:00:00Z',
    endsAt: '2026-12-31T00:00:00Z',
    coupons,
  };
}

function defaultCoupons(): unknown[] {
  return [
    {
      couponId: 'offer-1',
      name: '满 100 减 20',
      description: '全场通用',
      type: 'DISCOUNT',
      amount: '20.00',
      minConsume: '100.00',
      remainingCount: '10',
      total: '100',
      getLimit: 1,
      stackable: false,
      startTime: '2026-12-01T00:00:00Z',
      endTime: '2026-12-31T00:00:00Z',
      canReceive: true,
      claimed: false,
    },
    {
      couponId: 'offer-2',
      name: '算力礼包',
      type: 'GIFT',
      benefitKind: 'token_bank_credit',
      amount: '500',
      remainingCount: '0',
      getLimit: 1,
      canReceive: false,
      claimed: false,
      unavailableReason: 'sold_out',
    },
  ];
}

function createService(port: {
  retrieveCampaign: ReturnType<typeof vi.fn>;
  claimCoupon: ReturnType<typeof vi.fn>;
}) {
  return createPromotionCampaignService(port, { now: () => NOW, requestNo: () => 'req-1' });
}

describe('promotion campaign detail page', () => {
  it('renders the campaign hero and every coupon ticket', async () => {
    const port = {
      retrieveCampaign: vi.fn().mockResolvedValue(payload()),
      claimCoupon: vi.fn(),
    };
    render(
      <PromotionCampaignDetailPage
        campaignId="campaign-1"
        service={createService(port)}
        locale="zh-CN"
      />,
    );
    expect(screen.getByLabelText('正在加载活动详情')).toBeInTheDocument();
    expect(await screen.findByText('双十二会员活动')).toBeInTheDocument();
    expect(screen.getByText('满 100 减 20')).toBeInTheDocument();
    expect(screen.getByText('算力礼包')).toBeInTheDocument();
    expect(screen.getByText('满 ¥100 可用')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '已抢光' })).toBeDisabled();
    expect(screen.getByRole('button', { name: '立即领取' })).toBeEnabled();
  });

  it('claims a coupon and refreshes the coupon state', async () => {
    const port = {
      retrieveCampaign: vi
        .fn()
        .mockResolvedValueOnce(payload())
        .mockResolvedValueOnce(
          payload([
            {
              ...(defaultCoupons()[0] as Record<string, unknown>),
              claimed: true,
              canReceive: false,
              remainingCount: '9',
            },
          ]),
        ),
      claimCoupon: vi.fn().mockResolvedValue({ id: 'user-coupon-1' }),
    };
    render(
      <PromotionCampaignDetailPage
        campaignId="campaign-1"
        service={createService(port)}
        locale="zh-CN"
      />,
    );
    fireEvent.click(await screen.findByRole('button', { name: '立即领取' }));
    await waitFor(() => expect(port.claimCoupon).toHaveBeenCalled());
    expect(await screen.findByText(/领取成功/)).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '已领取' })).toBeDisabled(),
    );
  });

  it('reports a load failure and retries', async () => {
    const port = {
      retrieveCampaign: vi
        .fn()
        .mockRejectedValueOnce({ httpStatus: 404 })
        .mockResolvedValueOnce(payload()),
      claimCoupon: vi.fn(),
    };
    render(
      <PromotionCampaignDetailPage
        campaignId="campaign-1"
        service={createService(port)}
        locale="zh-CN"
      />,
    );
    expect(await screen.findByText('活动不存在或已下线')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '重新加载' }));
    expect(await screen.findByText('双十二会员活动')).toBeInTheDocument();
  });

  it('renders the mobile claim-all bar for the H5 layout', async () => {
    const port = {
      retrieveCampaign: vi.fn().mockResolvedValue(payload()),
      claimCoupon: vi.fn(),
    };
    render(
      <PromotionCampaignDetailPage
        campaignId="campaign-1"
        service={createService(port)}
        locale="zh-CN"
        variant="mobile"
      />,
    );
    expect(await screen.findByRole('button', { name: '一键领取' })).toBeInTheDocument();
    // The summary is rendered both in the section header and in the sticky
    // bottom bar, so the mobile layout must show it at least once.
    expect(screen.getAllByText('共 2 张优惠券，1 张可领取').length).toBeGreaterThanOrEqual(1);
  });

  it('asks the visitor to sign in when a claim needs credentials', async () => {
    const onSignIn = vi.fn();
    const port = {
      retrieveCampaign: vi.fn().mockResolvedValue(payload()),
      claimCoupon: vi.fn().mockRejectedValue({ code: 'UNAUTHORIZED' }),
    };
    render(
      <PromotionCampaignDetailPage
        campaignId="campaign-1"
        service={createService(port)}
        locale="zh-CN"
        onSignIn={onSignIn}
      />,
    );
    fireEvent.click(await screen.findByRole('button', { name: '立即领取' }));
    const signInButton = await screen.findByRole('button', { name: '去登录' });
    fireEvent.click(signInButton);
    expect(onSignIn).toHaveBeenCalledTimes(1);
  });
});
