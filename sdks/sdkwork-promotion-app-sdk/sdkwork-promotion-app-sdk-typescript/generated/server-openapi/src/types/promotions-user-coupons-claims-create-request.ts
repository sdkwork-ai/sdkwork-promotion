/** Claim one promotion offer for the authenticated subject. */
export interface PromotionsUserCouponsClaimsCreateRequest {
  /** Promotion offer id to claim. */
  offerId: string;
  /** Optional idempotency request number supplied by the client. */
  requestNo?: string;
  /** Optional claim source, for example points_exchange. */
  sourceType?: string;
}
