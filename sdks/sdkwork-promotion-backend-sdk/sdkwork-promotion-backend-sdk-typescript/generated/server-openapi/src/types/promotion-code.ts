export interface PromotionCode {
  id: string;
  stockId: string;
  offerId: string;
  codeNo: string;
  /** Full redeemable code. It is still stored plaintext in this phase because the audited `codes.reveals.create` / `codeBatches.codeExports.create` operations return it, so it is not removed yet; uniqueness and redemption lookup use the non-reversible hash of `UPPER(TRIM(code))` (`promotion_code.code_hash`) instead of this value. Deprecated as a list-response field: prefer `codeMasked`/`codeLast4` for display and the audited reveal/export operations for the full value. */
  promotionCode: string;
  /** Masked display form of `promotionCode`: the first four and last four characters when the code has at least 9 characters (`3C76****4E21`), otherwise every character except the last two is masked. Never equal to the full code. */
  codeMasked: string;
  /** Last four characters of the code (fewer when the code is shorter). A stable, non-redeemable fragment safe to show or quote to support. */
  codeLast4: string;
  codeType: string;
  maxClaims: number;
  claimedQuantity: number;
  startsAt?: string | null;
  expiresAt?: string | null;
  status: 'active' | 'disabled';
  /** Usage state of this code, derived from the redemption attempt ledger (`promotion_code_redemption_attempt`): `unclaimed` when no claim consumed it, `claimed` when it was claimed but never successfully redeemed, and `used` once at least one redemption attempt succeeded. Always present so the admin usage column and CSV export never conflate "not claimed" with a missing value. */
  usageStatus: 'unclaimed' | 'claimed' | 'used';
  /** Most recent successful redemption time (`promotion_code_redemption_attempt.occurred_at`) for this code; null while the code has never been used. A multi-use code reports its latest redemption. */
  usedAt?: string | null;
}
