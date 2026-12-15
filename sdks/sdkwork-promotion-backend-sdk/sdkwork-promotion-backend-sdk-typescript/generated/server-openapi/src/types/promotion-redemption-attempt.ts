/** One code-redemption attempt (success or failure). Append-only evidence: rows are never updated or deleted. The submitted code itself is never stored or returned, only its display mask and last four characters. */
export interface PromotionRedemptionAttempt {
  /** Attempt id (TEXT). */
  id: string;
  /** Resolved promotion code id; null when the submission never matched a code. */
  codeId?: string | null;
  /** Last four characters of the trimmed submitted code. Never the redeemable value. */
  submittedCodeSuffix: string;
  /** Display mask of the trimmed submitted code: first four and last four characters for codes of nine or more (`3C76A1B2C3D44E21` -> `3C76****4E21`), `****` for shorter ones. Display only; never the redeemable value. */
  submittedCodeMasked: string;
  /** Subject that submitted the code, for example `user`. */
  subjectType: string;
  /** Subject id that submitted the code. */
  subjectId: string;
  /** Closed outcome vocabulary. */
  outcome: 'succeeded' | 'failed';
  /** Closed failure taxonomy; always present when `outcome` is `failed` and null when it is `succeeded`. */
  failureCode?: 'code_unavailable' | 'code_organization_mismatch' | 'code_not_started' | 'code_expired' | 'code_disabled' | 'issue_limit_reached' | 'code_already_redeemed' | 'code_already_redeemed_by_subject' | 'per_user_limit_reached' | 'idempotency_conflict' | 'redemption_in_progress' | 'benefit_invalid' | 'rate_limited' | 'coupon_not_redeemable' | 'coupon_expired' | 'audience_not_eligible' | 'benefit_delivery_failed' | 'benefit_changed' | 'internal_error' | null | 'city_required' | 'city_not_eligible';
  /** Human-readable rejection message, truncated to 512 characters. Classification lives in the failure code, so clients must not parse this text. */
  failureDetail?: string | null;
  /** Granted benefit kind on success (`points_credit`, `token_bank_credit`, `cash_credit`, `subscription`). */
  benefitKind?: string | null;
  /** Granted amount as a decimal string in the smallest currency unit, or granted points for `points_credit`. */
  grantedAmount?: string | null;
  /** Currency of `grantedAmount`. */
  currencyCode?: string | null;
  /** Caller request number that produced the attempt. */
  requestNo: string;
  /** Order the code was redeemed against, when the attempt came from an order. */
  orderId?: string | null;
  /** Trace id captured from the redemption command. Empty when the caller supplied none. */
  traceId: string;
  /** Instant the attempt was evaluated (server form `YYYY-MM-DD HH:MM:SS`). */
  occurredAt: string;
}
