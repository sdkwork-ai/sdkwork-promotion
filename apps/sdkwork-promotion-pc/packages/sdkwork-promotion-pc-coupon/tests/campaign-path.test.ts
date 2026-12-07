import { describe, expect, it } from 'vitest';

import {
  campaignLandingPath,
  PROMOTION_CAMPAIGN_ROUTE_BASE,
  PROMOTION_CAMPAIGN_ROUTE_PATH,
} from '../src/campaign/campaign-path';

describe('campaign landing route contract', () => {
  it('publishes one route pattern for the PC and H5 renderers', () => {
    expect(PROMOTION_CAMPAIGN_ROUTE_BASE).toBe('/campaigns');
    expect(PROMOTION_CAMPAIGN_ROUTE_PATH).toBe('/campaigns/:campaignId');
  });

  it('builds the landing path the QR code and both renderers share', () => {
    expect(campaignLandingPath('campaign-1')).toBe('/campaigns/campaign-1');
    expect(campaignLandingPath('  campaign-2  ')).toBe('/campaigns/campaign-2');
    // A weird id must never inject another path segment or query string.
    expect(campaignLandingPath('a/b?c=1')).toBe('/campaigns/a%2Fb%3Fc%3D1');
    expect(campaignLandingPath('   ')).toBe('');
  });

  it('keeps the concrete path inside the route pattern mounted by the apps', () => {
    const [base] = PROMOTION_CAMPAIGN_ROUTE_PATH.split('/:');
    expect(campaignLandingPath('campaign-1').startsWith(`${base}/`)).toBe(true);
  });
});
