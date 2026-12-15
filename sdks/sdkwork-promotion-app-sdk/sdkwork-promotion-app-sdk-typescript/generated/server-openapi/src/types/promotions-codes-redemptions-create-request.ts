/** Promotions codes redemptions create request schema exposed by Cloud Router. */
export interface PromotionsCodesRedemptionsCreateRequest {
  /** Channel field on promotions codes redemptions create request. */
  channel?: string;
  /** Code field on promotions codes redemptions create request. */
  code: string;
  /** Current city code supplied by the caller. Required only when the coupon has a city allow-list. */
  cityCode?: string;
}
