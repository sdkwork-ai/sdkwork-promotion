import type { PromotionCampaignCopy } from '../campaign-copy';

export interface CampaignSkeletonProps {
  readonly copy: PromotionCampaignCopy;
}

/** Perceived-performance placeholder shown while the campaign payload loads. */
export function CampaignSkeleton({ copy }: CampaignSkeletonProps) {
  return (
    <div aria-busy="true" aria-label={copy.loadingAria} role="status">
      <div className="sdk-campaign__skeleton sdk-campaign__skeleton--hero" />
      <ul className="sdk-campaign__grid" aria-hidden="true">
        {[0, 1, 2].map((index) => (
          <li key={index} className="sdk-campaign__skeleton sdk-campaign__skeleton--ticket" />
        ))}
      </ul>
      <span className="sdk-campaign__section-meta">{copy.loading}</span>
    </div>
  );
}

export interface CampaignErrorStateProps {
  readonly copy: PromotionCampaignCopy;
  readonly message: string;
  readonly traceId: string | null;
  readonly onRetry: () => void;
}

/** Terminal load failure with an explicit retry affordance. */
export function CampaignErrorState({ copy, message, traceId, onRetry }: CampaignErrorStateProps) {
  return (
    <div className="sdk-campaign__error" role="alert">
      <span className="sdk-campaign__error-title">{copy.errorTitle}</span>
      <span className="sdk-campaign__error-detail">{message}</span>
      {traceId ? <span className="sdk-campaign__trace">{copy.traceLabel(traceId)}</span> : null}
      <button type="button" className="sdk-campaign__retry" onClick={onRetry}>
        {copy.retry}
      </button>
    </div>
  );
}

export interface CampaignToast {
  readonly id: number;
  readonly tone: 'success' | 'warning';
  readonly message: string;
}

export interface CampaignToastHostProps {
  readonly toast: CampaignToast | null;
}

/** Announced claim feedback (`aria-live`); the page owns the dismissal timer. */
export function CampaignToastHost({ toast }: CampaignToastHostProps) {
  return (
    <div aria-live="polite">
      {toast ? (
        <div className={`sdk-campaign__toast sdk-campaign__toast--${toast.tone}`}>
          {toast.message}
        </div>
      ) : null}
    </div>
  );
}
