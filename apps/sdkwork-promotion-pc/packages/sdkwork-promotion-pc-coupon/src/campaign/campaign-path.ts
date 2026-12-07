/**
 * Public campaign landing route contract.
 *
 * One path is shared by every surface that can open a campaign:
 *
 * - the campaign QR code / copied link built by the marketing admin console,
 * - the Cloud Router PC renderer route,
 * - the Cloud Router H5 renderer route (the phone that scans the QR code), and
 * - the promotion PC shell route.
 *
 * Keeping the pattern here means the link and the routes cannot drift: both
 * renderers mount `PROMOTION_CAMPAIGN_ROUTE_PATH`, and the marketing console
 * builds `campaignLandingPath(id)` from the same base.
 */

/** Route base shared by the link builder and both renderers. */
export const PROMOTION_CAMPAIGN_ROUTE_BASE = '/campaigns';

/** React Router pattern mounted by the PC and H5 renderers. */
export const PROMOTION_CAMPAIGN_ROUTE_PATH = `${PROMOTION_CAMPAIGN_ROUTE_BASE}/:campaignId`;

/**
 * Path of one campaign landing page (`/campaigns/{campaignId}`).
 *
 * The id is URL-encoded so an unexpectedly shaped id can never inject another
 * path segment or query string into a printed QR code.
 *
 * @param campaignId - campaign id taken from the campaigns list row.
 * @returns the landing path, or `''` when the id is blank.
 */
export function campaignLandingPath(campaignId: string): string {
  const id = campaignId.trim();
  return id ? `${PROMOTION_CAMPAIGN_ROUTE_BASE}/${encodeURIComponent(id)}` : '';
}
