import { useEffect, useState } from 'react';

import type { PromotionCampaignCopy } from '../campaign-copy';
import { parseInstant, splitCampaignCountdown } from '../campaign-format';

export interface CampaignCountdownProps {
  /** Label rendered before the counters (`Ends in` / `Starts in`). */
  readonly label: string;
  /** RFC 3339 instant the countdown counts down to. */
  readonly targetIso: string;
  readonly copy: PromotionCampaignCopy;
}

/**
 * Live countdown rendered as two large counters.
 *
 * It ticks once per second while mounted; the interval is cleared on unmount and
 * never starts during server rendering, where `window` does not exist.
 */
export function CampaignCountdown({ label, targetIso, copy }: CampaignCountdownProps) {
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    if (typeof window === 'undefined') {
      return undefined;
    }
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  const target = parseInstant(targetIso);
  if (target === null) {
    return null;
  }
  const remaining = target - now;
  if (remaining <= 0) {
    return <span className="sdk-campaign__countdown-ended">{copy.countdownEnded}</span>;
  }
  const parts = splitCampaignCountdown(remaining, {
    day: copy.unitDay,
    hour: copy.unitHour,
    minute: copy.unitMinute,
    second: copy.unitSecond,
  });
  return (
    <>
      <span className="sdk-campaign__countdown-label">{label}</span>
      {parts.map((part) => (
        <span key={`${part.unit}-${part.value}`} className="sdk-campaign__countdown-part">
          <span className="sdk-campaign__countdown-value">{part.value}</span>
          <span className="sdk-campaign__countdown-unit">{part.unit}</span>
        </span>
      ))}
    </>
  );
}
