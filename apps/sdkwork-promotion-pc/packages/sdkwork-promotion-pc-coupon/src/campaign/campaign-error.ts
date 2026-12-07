/**
 * Typed failure for campaign landing-page reads and claims.
 *
 * The generated app SDK throws `SdkError` instances (or plain errors in a
 * misconfigured host). The landing page must explain every outcome, so the
 * failure is normalized once, at the service boundary, into this closed set.
 */
export type PromotionCampaignFailure =
  | 'authentication_required'
  | 'forbidden'
  | 'not_found'
  | 'sold_out'
  | 'already_claimed'
  | 'not_started'
  | 'ended'
  | 'network'
  | 'invalid_payload'
  | 'unknown';

export interface PromotionCampaignErrorOptions {
  readonly httpStatus?: number | null;
  readonly traceId?: string | null;
  readonly detail?: string | null;
  readonly cause?: unknown;
}

type UnknownRecord = Record<string, unknown>;

function asRecord(value: unknown): UnknownRecord | null {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
    ? (value as UnknownRecord)
    : null;
}

function readText(value: unknown): string {
  return typeof value === 'string' ? value.trim() : '';
}

function readNumber(value: unknown): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) {
    return value;
  }
  if (typeof value === 'string' && value.trim()) {
    const parsed = Number(value);
    return Number.isFinite(parsed) ? parsed : null;
  }
  return null;
}

export class PromotionCampaignError extends Error {
  public readonly failure: PromotionCampaignFailure;
  public readonly httpStatus: number | null;
  public readonly traceId: string | null;
  public readonly detail: string | null;

  public constructor(
    failure: PromotionCampaignFailure,
    options: PromotionCampaignErrorOptions = {},
  ) {
    super(failure, options.cause === undefined ? undefined : { cause: options.cause });
    this.name = 'PromotionCampaignError';
    this.failure = failure;
    this.httpStatus = options.httpStatus ?? null;
    this.traceId = options.traceId ?? null;
    this.detail = options.detail ?? null;
    Object.setPrototypeOf(this, new.target.prototype);
  }
}

/** Reads a nested `problem` record from an SDK error without trusting its type. */
function readProblem(error: unknown): UnknownRecord | null {
  return asRecord(asRecord(error)?.problem);
}

/**
 * Classifies an SDK/host error into the landing page's closed failure set.
 *
 * Classification order matters: an HTTP 401 on a claim means "sign in first",
 * while a 409 "already claimed" is a successful-looking outcome the page reports
 * inline, and a transport failure must never be shown as a business rejection.
 */
export function classifyPromotionCampaignError(error: unknown): PromotionCampaignError {
  if (error instanceof PromotionCampaignError) {
    return error;
  }
  const record = asRecord(error);
  const problem = readProblem(error);
  const sdkCode = readText(record?.code).toUpperCase();
  const httpStatus =
    readNumber(record?.httpStatus)
    ?? readNumber(problem?.status)
    ?? readNumber(record?.status)
    ?? readNumber(record?.statusCode);
  const traceId =
    readText(record?.traceId) || readText(problem?.traceId) || null;
  const message =
    readText(problem?.detail)
    || readText(record?.message)
    || readText(asRecord(record?.cause)?.message);
  const lowerMessage = message.toLowerCase();

  if (
    sdkCode === 'UNAUTHORIZED'
    || sdkCode === 'TOKEN_EXPIRED'
    || sdkCode === 'TOKEN_INVALID'
    || httpStatus === 401
  ) {
    return new PromotionCampaignError('authentication_required', { httpStatus, traceId, detail: message || null, cause: error });
  }
  if (sdkCode === 'FORBIDDEN' || httpStatus === 403) {
    return new PromotionCampaignError('forbidden', { httpStatus, traceId, detail: message || null, cause: error });
  }
  if (sdkCode === 'NOT_FOUND' || httpStatus === 404) {
    return new PromotionCampaignError('not_found', { httpStatus, traceId, detail: message || null, cause: error });
  }
  if (
    sdkCode === 'NETWORK_ERROR'
    || sdkCode === 'TIMEOUT'
    || sdkCode === 'SERVICE_UNAVAILABLE'
    || sdkCode === 'BAD_GATEWAY'
    || sdkCode === 'GATEWAY_TIMEOUT'
    || lowerMessage.includes('network error')
    || lowerMessage.includes('failed to fetch')
  ) {
    return new PromotionCampaignError('network', { httpStatus, traceId, detail: message || null, cause: error });
  }
  if (lowerMessage.includes('already claimed') || lowerMessage.includes('already received')) {
    return new PromotionCampaignError('already_claimed', { httpStatus, traceId, detail: message || null, cause: error });
  }
  if (
    lowerMessage.includes('sold out')
    || lowerMessage.includes('out of stock')
    || lowerMessage.includes('insufficient stock')
    || lowerMessage.includes('no remaining')
  ) {
    return new PromotionCampaignError('sold_out', { httpStatus, traceId, detail: message || null, cause: error });
  }
  if (lowerMessage.includes('not started') || lowerMessage.includes('not yet')) {
    return new PromotionCampaignError('not_started', { httpStatus, traceId, detail: message || null, cause: error });
  }
  if (lowerMessage.includes('has ended') || lowerMessage.includes('expired')) {
    return new PromotionCampaignError('ended', { httpStatus, traceId, detail: message || null, cause: error });
  }
  return new PromotionCampaignError('unknown', { httpStatus, traceId, detail: message || null, cause: error });
}
