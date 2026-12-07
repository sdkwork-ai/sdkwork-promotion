import type { FieldError } from './field-error';
import type { SdkWorkPlatformErrorCode } from './sdk-work-platform-error-code';

export interface ProblemDetail {
  code: SdkWorkPlatformErrorCode;
  detail?: string;
  errors?: FieldError[];
  instance?: string;
  status: number;
  title: string;
  /** Server-owned request correlation id. */
  traceId: string;
  type: string;
  /** Stable SDKWork message key a client can localize instead of rendering `detail` verbatim. Display metadata only; never used for control flow. */
  i18nKey?: string;
  /** BCP 47 locale the server rendered `detail` in. Display metadata only. */
  locale?: string;
  /** Operation that raised the problem, for example `redemptionAttempts.list`. */
  operationId?: string;
}
