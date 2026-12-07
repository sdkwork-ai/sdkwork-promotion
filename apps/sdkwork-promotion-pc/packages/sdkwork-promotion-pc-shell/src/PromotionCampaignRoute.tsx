import { useMemo } from 'react';
import { useNavigate, useParams } from 'react-router-dom';

import {
  createPromotionCampaignService,
  PromotionCampaignDetailPage,
} from '@sdkwork/promotion-pc-coupon/campaign';

import { createPromotionCampaignSdkPort } from './campaignSdkPort';

/**
 * Public campaign landing route of the promotion PC shell.
 *
 * A printed QR code opens `/campaigns/{campaignId}`; the shell resolves the
 * id from the path and renders the campaign's coupon offers. The route sits
 * outside the coupon-centre layout because the landing page owns its own
 * full-viewport hero and bottom actions.
 */
export function PromotionCampaignRoute() {
  const { campaignId } = useParams<{ campaignId: string }>();
  const navigate = useNavigate();
  const service = useMemo(
    () => createPromotionCampaignService(createPromotionCampaignSdkPort()),
    [],
  );

  if (!campaignId) {
    return null;
  }

  return (
    <PromotionCampaignDetailPage
      campaignId={campaignId}
      service={service}
      locale={typeof navigator === 'undefined' ? 'zh-CN' : navigator.language}
      variant="pc"
      onBack={() => navigate('/coupon')}
    />
  );
}
