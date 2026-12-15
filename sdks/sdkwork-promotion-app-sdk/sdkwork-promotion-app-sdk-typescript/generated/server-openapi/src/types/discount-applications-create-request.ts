export interface DiscountApplicationsCreateRequest {
  orderId: string;
  userCouponId: string;
  /** Current city code for city-restricted wallet coupons. */
  cityCode?: string;
}
