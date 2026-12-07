/**
 * Locale-aware formatting helpers for the campaign landing page.
 *
 * Values arrive as server strings (major-unit decimals and RFC 3339 instants).
 * Formatting never throws: a malformed value falls back to its trimmed raw text
 * so a QR-code visitor still sees the campaign copy instead of a blank card.
 */

function trim(value: string | null | undefined): string {
  return (value ?? '').trim();
}

/** Parses an RFC 3339 instant or the canonical server form `YYYY-MM-DD HH:MM:SS`. */
export function parseInstant(value: string | null | undefined): number | null {
  const raw = trim(value);
  if (!raw) {
    return null;
  }
  const normalized = raw.includes('T') ? raw : `${raw.replace(' ', 'T')}Z`;
  const millis = Date.parse(normalized);
  return Number.isFinite(millis) ? millis : null;
}

function formatDecimal(value: string): string {
  const raw = trim(value);
  if (!raw) {
    return '0';
  }
  const parsed = Number(raw);
  if (!Number.isFinite(parsed)) {
    return raw;
  }
  const rounded = Math.round(parsed * 100) / 100;
  return Number.isInteger(rounded) ? String(rounded) : rounded.toFixed(2).replace(/0+$/, '').replace(/\.$/, '');
}

/** Formats a major-unit decimal amount (`20.00` → `20`). */
export function formatCampaignAmount(value: string, locale: string): string {
  const raw = trim(value);
  if (!raw) {
    return '0';
  }
  const parsed = Number(raw);
  if (!Number.isFinite(parsed)) {
    return raw;
  }
  try {
    return new Intl.NumberFormat(locale, {
      minimumFractionDigits: 0,
      maximumFractionDigits: 2,
    }).format(parsed);
  } catch {
    return formatDecimal(raw);
  }
}

/** Formats a discount amount with its currency (`¥20`, `$20`, …). */
export function formatCampaignCurrency(
  value: string,
  currencyCode: string,
  locale: string,
): string {
  const raw = trim(value);
  if (!raw) {
    return '0';
  }
  const parsed = Number(raw);
  if (!Number.isFinite(parsed)) {
    return raw;
  }
  try {
    return new Intl.NumberFormat(locale, {
      style: 'currency',
      currency: trim(currencyCode) || 'CNY',
      minimumFractionDigits: 0,
      maximumFractionDigits: 2,
    }).format(parsed);
  } catch {
    return `${formatCampaignAmount(raw, locale)} ${trim(currencyCode)}`.trim();
  }
}

/** Formats a campaign instant as a short date; unparseable values keep their text. */
export function formatCampaignDate(value: string | null | undefined, locale: string): string {
  const raw = trim(value);
  if (!raw) {
    return '';
  }
  const millis = parseInstant(raw);
  if (millis === null) {
    return raw;
  }
  try {
    return new Intl.DateTimeFormat(locale, {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
    }).format(new Date(millis));
  } catch {
    return raw.slice(0, 10);
  }
}

/** Formats a campaign instant as a date and time; unparseable values keep their text. */
export function formatCampaignDateTime(value: string | null | undefined, locale: string): string {
  const raw = trim(value);
  if (!raw) {
    return '';
  }
  const millis = parseInstant(raw);
  if (millis === null) {
    return raw;
  }
  try {
    return new Intl.DateTimeFormat(locale, {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }).format(new Date(millis));
  } catch {
    return raw;
  }
}

export interface CampaignCountdownPart {
  readonly value: string;
  readonly unit: string;
}

/**
 * Splits a remaining duration into the largest two meaningful units.
 *
 * A campaign that ends in three days shows `3 天 04 时`; one ending in twelve
 * minutes shows `12 分 30 秒`. Returning at most two parts keeps the countdown
 * legible on a 360 px viewport without a layout shift.
 */
export function splitCampaignCountdown(
  remainingMs: number,
  labels: { day: string; hour: string; minute: string; second: string },
): CampaignCountdownPart[] {
  const totalSeconds = Math.max(0, Math.floor(remainingMs / 1000));
  const days = Math.floor(totalSeconds / 86_400);
  const hours = Math.floor((totalSeconds % 86_400) / 3_600);
  const minutes = Math.floor((totalSeconds % 3_600) / 60);
  const seconds = totalSeconds % 60;
  const two = (value: number) => String(value).padStart(2, '0');
  if (days > 0) {
    return [
      { value: String(days), unit: labels.day },
      { value: two(hours), unit: labels.hour },
    ];
  }
  if (hours > 0) {
    return [
      { value: String(hours), unit: labels.hour },
      { value: two(minutes), unit: labels.minute },
    ];
  }
  return [
    { value: String(minutes), unit: labels.minute },
    { value: two(seconds), unit: labels.second },
  ];
}
