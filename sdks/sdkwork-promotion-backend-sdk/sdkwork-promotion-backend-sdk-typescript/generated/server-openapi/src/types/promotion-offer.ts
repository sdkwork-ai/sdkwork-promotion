import type { PromotionCouponBenefit } from './promotion-coupon-benefit';

export interface PromotionOffer {
  id: string;
  offerNo: string;
  offerCode?: string | null;
  offerType: string;
  audienceScope: string;
  combinability: string;
  goodsScope: string;
  displayName: string;
  description?: string | null;
  priority: number;
  startsAt: string;
  endsAt?: string | null;
  status: 'active' | 'disabled';
  updatedAt: string;
  campaignId?: string | null;
  /** Discount calculation mode. Allowed values: `FIXED` (fixed amount off), `PERCENTAGE` (percentage off; `discountValue` is the percentage), `NONE` (benefit-only coupon; no order discount). Input is case-insensitive; the stored value is upper case. */
  discountType?: string | null;
  /** Discount value. `FIXED`: the amount off in decimal major units. `PERCENTAGE`: the percentage in the range (0, 100], where `12.5` means 12.50%. `NONE`: must be `0`. Plain non-negative decimal with at most 2 fraction digits: no sign, exponent, comma, or extra precision. */
  discountValue?: string | null;
  /** Minimum order amount this coupon requires, in decimal major units (`0` means no minimum). Plain non-negative decimal with at most 2 fraction digits. */
  minimumAmount?: string | null;
  /** Optional cap on a `PERCENTAGE` discount, in decimal major units. Must be greater than `0`, and is rejected for `FIXED` and `NONE`. */
  maximumDiscountAmount?: string | null;
  currencyCode?: string | null;
  couponBenefit?: PromotionCouponBenefit | null;
  version: string;
  /** Resolved redemption scope persisted on the offer. Existing pre-migration offers were migrated to GLOBAL; new offers default by creator as GLOBAL for tenant-level/system super administrators and CURRENT_ORGANIZATION for organization users. */
  redemptionScope: 'GLOBAL' | 'SPECIFIED_ORGANIZATIONS' | 'CURRENT_ORGANIZATION';
  /** Allowed organization ids when redemptionScope is SPECIFIED_ORGANIZATIONS; may include 0 for tenant-level redemption. */
  redemptionOrganizationIds: string[];
  /** Optional city allow-list. Empty means no city restriction; otherwise redemption requires a matching cityCode. */
  redemptionCityCodes: string[];
}
