import type { NoData } from './no-data';

/** Promotions campaigns retrieve result schema exposed by Cloud Router. */
export interface PromotionsCampaignsRetrieveResult {
  code: 0;
  data: unknown & NoData;
  /** Server-owned request correlation id. */
  traceId: string;
}
