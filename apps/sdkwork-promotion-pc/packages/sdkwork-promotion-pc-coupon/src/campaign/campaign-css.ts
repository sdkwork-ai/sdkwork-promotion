/**
 * Campaign landing-page stylesheet.
 *
 * The stylesheet is authored as a string and rendered by the page inside a
 * scoped `<style>` element instead of being imported as a CSS module: the page
 * is consumed by the promotion PC shell, the Cloud Router PC portal, and the
 * Cloud Router H5 renderer, each with a different bundler and Tailwind scan set.
 * A self-contained stylesheet keeps the ticket layout identical on every host.
 *
 * Every selector is namespaced with `sdk-campaign` / `sdk-coupon` so the page can
 * never leak styles into a hosting application.
 */
export const PROMOTION_CAMPAIGN_PAGE_STYLE_ID = 'sdkwork-promotion-campaign-page-styles';

export const PROMOTION_CAMPAIGN_PAGE_CSS = `
.sdk-campaign {
  --sdk-ink: #1f1b16;
  --sdk-muted: #7a7168;
  --sdk-line: rgba(31, 27, 22, 0.09);
  --sdk-card: #ffffff;
  --sdk-brand: #e4572e;
  --sdk-brand-strong: #c0391a;
  --sdk-gold: #f0b429;
  min-height: 100vh;
  /* Host renderers may pin the application root to the viewport height (the H5
     shell sets #root to height 100% with overflow hidden). The page then owns
     its own scroll so the coupon list and the sticky bottom action stay
     reachable instead of being clipped. On a document-scrolling host the
     percentage height resolves to auto and the page flows normally. */
  height: 100%;
  overflow-y: auto;
  padding: clamp(16px, 3vw, 48px) clamp(12px, 4vw, 40px) 64px;
  background:
    radial-gradient(1200px 520px at 12% -10%, rgba(228, 87, 46, 0.16), transparent 62%),
    radial-gradient(900px 460px at 92% 0%, rgba(240, 180, 41, 0.14), transparent 58%),
    linear-gradient(180deg, #fffaf5 0%, #fbf5ef 42%, #f7f2ec 100%);
  color: var(--sdk-ink);
  font-family: "Inter", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", system-ui, -apple-system, sans-serif;
  -webkit-font-smoothing: antialiased;
  box-sizing: border-box;
}
.sdk-campaign *,
.sdk-campaign *::before,
.sdk-campaign *::after {
  box-sizing: border-box;
}
.sdk-campaign__shell {
  width: 100%;
  max-width: 1060px;
  margin: 0 auto;
}
.sdk-campaign__topbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 18px;
  min-height: 36px;
}
.sdk-campaign__back {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--sdk-line);
  background: rgba(255, 255, 255, 0.72);
  color: var(--sdk-ink);
  border-radius: 999px;
  padding: 7px 14px 7px 11px;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  transition: background 160ms ease, transform 160ms ease;
}
.sdk-campaign__back:hover { background: #fff; transform: translateX(-1px); }
.sdk-campaign__brand {
  font-size: 11px;
  letter-spacing: 0.24em;
  text-transform: uppercase;
  color: var(--sdk-muted);
  font-weight: 700;
}
.sdk-campaign__hero {
  position: relative;
  overflow: hidden;
  border-radius: clamp(20px, 2.6vw, 30px);
  padding: clamp(22px, 3.4vw, 42px);
  color: #fff;
  background:
    radial-gradient(680px 320px at 88% 0%, rgba(240, 180, 41, 0.32), transparent 66%),
    linear-gradient(118deg, #211813 0%, #462116 54%, #7d2f15 100%);
  box-shadow: 0 34px 80px -48px rgba(96, 36, 12, 0.9);
}
.sdk-campaign__hero::after {
  content: "";
  position: absolute;
  inset: auto -60px -120px auto;
  width: 320px;
  height: 320px;
  border-radius: 50%;
  background: radial-gradient(circle, rgba(255, 196, 128, 0.24), transparent 68%);
  pointer-events: none;
}
.sdk-campaign__hero-main {
  position: relative;
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: clamp(16px, 3vw, 36px);
  z-index: 1;
}
.sdk-campaign__headline { flex: 1 1 320px; min-width: 0; }
.sdk-campaign__eyebrow {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.2em;
  text-transform: uppercase;
  color: #ffd9a8;
}
.sdk-campaign__eyebrow::before {
  content: "";
  width: 22px;
  height: 1px;
  background: rgba(255, 217, 168, 0.65);
}
.sdk-campaign__title {
  margin: 12px 0 0;
  font-size: clamp(25px, 3.6vw, 42px);
  line-height: 1.14;
  font-weight: 800;
  letter-spacing: -0.01em;
  word-break: break-word;
}
.sdk-campaign__desc {
  margin: 12px 0 0;
  max-width: 620px;
  font-size: clamp(13px, 1.2vw, 14.5px);
  line-height: 1.65;
  color: rgba(255, 255, 255, 0.76);
  white-space: pre-line;
}
.sdk-campaign__meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 18px;
}
.sdk-campaign__chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border-radius: 999px;
  border: 1px solid rgba(255, 255, 255, 0.18);
  background: rgba(255, 255, 255, 0.06);
  padding: 6px 12px;
  font-size: 11.5px;
  font-weight: 500;
  color: rgba(255, 255, 255, 0.86);
}
.sdk-campaign__status {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border-radius: 999px;
  padding: 6px 13px;
  font-size: 12px;
  font-weight: 700;
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
}
.sdk-campaign__status-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #7ef2b0;
  box-shadow: 0 0 0 3px rgba(126, 242, 176, 0.22);
}
.sdk-campaign__status--scheduled .sdk-campaign__status-dot { background: #ffd166; box-shadow: 0 0 0 3px rgba(255, 209, 102, 0.22); }
.sdk-campaign__status--paused .sdk-campaign__status-dot,
.sdk-campaign__status--ended .sdk-campaign__status-dot,
.sdk-campaign__status--unavailable .sdk-campaign__status-dot { background: #c9c2bb; box-shadow: none; }
.sdk-campaign__countdown { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.sdk-campaign__countdown-label {
  font-size: 11px;
  letter-spacing: 0.14em;
  text-transform: uppercase;
  color: rgba(255, 255, 255, 0.58);
  margin-right: 2px;
}
.sdk-campaign__countdown-part {
  min-width: 62px;
  padding: 8px 10px;
  border-radius: 14px;
  text-align: center;
  background: rgba(255, 255, 255, 0.09);
  border: 1px solid rgba(255, 255, 255, 0.14);
  backdrop-filter: blur(2px);
}
.sdk-campaign__countdown-value {
  display: block;
  font-size: 21px;
  font-weight: 750;
  font-variant-numeric: tabular-nums;
  line-height: 1.1;
}
.sdk-campaign__countdown-unit {
  display: block;
  margin-top: 2px;
  font-size: 10.5px;
  color: rgba(255, 255, 255, 0.6);
}
.sdk-campaign__countdown-ended {
  font-size: 13px;
  color: rgba(255, 255, 255, 0.72);
  font-weight: 600;
}
.sdk-campaign__section { margin-top: clamp(24px, 3vw, 34px); }
.sdk-campaign__section-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}
.sdk-campaign__section-title {
  margin: 0;
  font-size: 17px;
  font-weight: 750;
  letter-spacing: -0.01em;
}
.sdk-campaign__section-meta { font-size: 12.5px; color: var(--sdk-muted); }
.sdk-campaign__grid {
  display: grid;
  gap: 14px;
  margin-top: 16px;
  grid-template-columns: repeat(auto-fill, minmax(310px, 1fr));
  list-style: none;
  padding: 0;
}
.sdk-campaign__empty {
  margin-top: 16px;
  padding: 40px 20px;
  text-align: center;
  border-radius: 20px;
  border: 1px dashed rgba(31, 27, 22, 0.16);
  background: rgba(255, 255, 255, 0.6);
  color: var(--sdk-muted);
  font-size: 13.5px;
}
.sdk-campaign__footer {
  margin-top: 28px;
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--sdk-muted);
  text-align: center;
}

/* --- coupon ticket --- */
.sdk-coupon {
  position: relative;
  display: flex;
  min-height: 138px;
  border-radius: 20px;
  background: var(--sdk-card);
  border: 1px solid var(--sdk-line);
  box-shadow: 0 22px 44px -36px rgba(40, 26, 16, 0.5);
  overflow: hidden;
  transition: transform 180ms ease, box-shadow 180ms ease;
}
.sdk-coupon:hover {
  transform: translateY(-2px);
  box-shadow: 0 28px 54px -34px rgba(40, 26, 16, 0.55);
}
.sdk-coupon__value {
  position: relative;
  flex: 0 0 124px;
  width: 124px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 5px;
  padding: 18px 12px;
  background: linear-gradient(158deg, #fff4ea 0%, #ffe2d0 100%);
  color: #b43310;
}
.sdk-coupon__value--gift {
  background: linear-gradient(158deg, #eef7ff 0%, #d9ecff 100%);
  color: #1c4d84;
}
.sdk-coupon__amount {
  font-size: clamp(26px, 3vw, 32px);
  font-weight: 800;
  line-height: 1;
  letter-spacing: -0.02em;
  font-variant-numeric: tabular-nums;
  display: flex;
  align-items: baseline;
  gap: 2px;
}
.sdk-coupon__amount small { font-size: 13px; font-weight: 700; }
.sdk-coupon__value-label {
  font-size: 10.5px;
  font-weight: 600;
  letter-spacing: 0.05em;
  color: rgba(31, 27, 22, 0.55);
  text-align: center;
}
.sdk-coupon__body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 15px 16px 13px;
  border-left: 1px dashed rgba(31, 27, 22, 0.16);
}
.sdk-coupon__notch {
  position: absolute;
  left: 118px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: #fbf5ef;
  border: 1px solid var(--sdk-line);
  z-index: 2;
}
.sdk-coupon__notch--top { top: -8px; }
.sdk-coupon__notch--bottom { bottom: -8px; }
.sdk-coupon__name {
  margin: 0;
  font-size: 14.5px;
  font-weight: 750;
  line-height: 1.35;
  padding-right: 44px;
  word-break: break-word;
}
.sdk-coupon__desc {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.55;
  color: var(--sdk-muted);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.sdk-coupon__facts {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 9px;
  font-size: 11px;
  color: var(--sdk-muted);
}
.sdk-coupon__fact { display: inline-flex; align-items: center; gap: 4px; }
.sdk-coupon__fact + .sdk-coupon__fact::before {
  content: "";
  width: 3px;
  height: 3px;
  border-radius: 50%;
  background: rgba(31, 27, 22, 0.22);
}
.sdk-coupon__foot {
  margin-top: auto;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.sdk-coupon__stock {
  font-size: 11.5px;
  font-weight: 650;
  color: #a8550f;
}
.sdk-coupon__stock--calm { color: var(--sdk-muted); font-weight: 500; }
.sdk-coupon__action {
  border: 0;
  border-radius: 999px;
  padding: 8px 17px;
  font-size: 12.5px;
  font-weight: 700;
  font-family: inherit;
  color: #fff;
  background: linear-gradient(135deg, #f0642f 0%, #d63b14 100%);
  box-shadow: 0 12px 24px -14px rgba(214, 59, 20, 0.95);
  cursor: pointer;
  transition: transform 150ms ease, box-shadow 150ms ease, opacity 150ms ease;
  white-space: nowrap;
}
.sdk-coupon__action:hover:not(:disabled) { transform: translateY(-1px); box-shadow: 0 16px 28px -14px rgba(214, 59, 20, 1); }
.sdk-coupon__action:disabled { cursor: not-allowed; opacity: 0.55; box-shadow: none; }
.sdk-coupon__action--quiet {
  color: var(--sdk-ink);
  background: rgba(31, 27, 22, 0.06);
  box-shadow: none;
}
.sdk-coupon__action:focus-visible,
.sdk-campaign__back:focus-visible,
.sdk-campaign__claim-all:focus-visible,
.sdk-campaign__retry:focus-visible,
.sdk-campaign__signin:focus-visible {
  outline: 2px solid #ffffff;
  outline-offset: 2px;
  box-shadow: 0 0 0 4px rgba(228, 87, 46, 0.55);
}
.sdk-coupon__stamp {
  position: absolute;
  top: 10px;
  right: 10px;
  transform: rotate(-8deg);
  border: 1px solid rgba(31, 27, 22, 0.18);
  border-radius: 6px;
  padding: 2px 7px;
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: rgba(31, 27, 22, 0.5);
  background: rgba(255, 255, 255, 0.72);
}
.sdk-coupon--claimed .sdk-coupon__value { filter: saturate(0.55); }
.sdk-coupon--claimed .sdk-coupon__name { color: rgba(31, 27, 22, 0.62); }
.sdk-coupon--muted .sdk-coupon__value { filter: grayscale(0.7); opacity: 0.8; }
.sdk-coupon--muted .sdk-coupon__name { color: rgba(31, 27, 22, 0.55); }

/* --- state surfaces --- */
.sdk-campaign__error {
  margin-top: 22px;
  border-radius: 20px;
  border: 1px solid rgba(192, 57, 26, 0.22);
  background: rgba(255, 245, 241, 0.9);
  padding: 22px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  align-items: flex-start;
}
.sdk-campaign__error-title { font-size: 14px; font-weight: 750; color: #8f2a12; }
.sdk-campaign__error-detail { font-size: 12.5px; color: #8f5a48; line-height: 1.6; }
.sdk-campaign__trace { font-size: 10.5px; color: rgba(31, 27, 22, 0.42); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.sdk-campaign__retry {
  border: 1px solid rgba(192, 57, 26, 0.35);
  background: #fff;
  color: #a8321a;
  border-radius: 999px;
  padding: 7px 16px;
  font-size: 12.5px;
  font-weight: 650;
  cursor: pointer;
  font-family: inherit;
}
.sdk-campaign__skeleton {
  border-radius: 20px;
  background: linear-gradient(90deg, rgba(255, 255, 255, 0.65) 25%, rgba(255, 255, 255, 0.95) 37%, rgba(255, 255, 255, 0.65) 63%);
  background-size: 400% 100%;
  animation: sdk-campaign-shimmer 1.4s ease infinite;
}
.sdk-campaign__skeleton--hero { height: clamp(190px, 24vw, 236px); margin-bottom: 22px; }
.sdk-campaign__skeleton--ticket { height: 138px; }
@keyframes sdk-campaign-shimmer {
  0% { background-position: 100% 50%; }
  100% { background-position: 0 50%; }
}

/* --- toast --- */
.sdk-campaign__toast {
  position: fixed;
  left: 50%;
  bottom: 26px;
  transform: translateX(-50%);
  z-index: 60;
  max-width: min(520px, calc(100vw - 32px));
  border-radius: 14px;
  padding: 11px 18px;
  font-size: 12.5px;
  font-weight: 600;
  line-height: 1.5;
  color: #fff;
  background: rgba(33, 24, 19, 0.94);
  box-shadow: 0 20px 40px -24px rgba(0, 0, 0, 0.7);
  animation: sdk-campaign-toast-in 200ms ease;
  text-align: center;
}
.sdk-campaign__toast--success { background: rgba(22, 101, 52, 0.96); }
.sdk-campaign__toast--warning { background: rgba(133, 77, 14, 0.96); }
@keyframes sdk-campaign-toast-in {
  from { opacity: 0; transform: translate(-50%, 8px); }
  to { opacity: 1; transform: translate(-50%, 0); }
}

/* --- signature block --- */
.sdk-campaign__signin {
  margin-top: 22px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  border-radius: 18px;
  border: 1px solid rgba(228, 87, 46, 0.22);
  background: rgba(255, 255, 255, 0.82);
  padding: 14px 18px;
  font-size: 12.5px;
  color: var(--sdk-ink);
}
.sdk-campaign__signin button {
  border: 0;
  border-radius: 999px;
  background: linear-gradient(135deg, #f0642f 0%, #d63b14 100%);
  color: #fff;
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 700;
  padding: 8px 18px;
  cursor: pointer;
}
.sdk-campaign__claim-all {
  border: 0;
  border-radius: 999px;
  padding: 11px 26px;
  font-family: inherit;
  font-size: 13.5px;
  font-weight: 750;
  color: #fff;
  background: linear-gradient(135deg, #f0642f 0%, #d63b14 100%);
  box-shadow: 0 18px 32px -18px rgba(214, 59, 20, 1);
  cursor: pointer;
}
.sdk-campaign__claim-all:disabled { cursor: not-allowed; opacity: 0.6; box-shadow: none; }

/* --- mobile (H5) layout --- */
.sdk-campaign--mobile {
  padding: 14px 12px 132px;
}
.sdk-campaign--mobile .sdk-campaign__topbar { margin-bottom: 12px; }
.sdk-campaign--mobile .sdk-campaign__hero { border-radius: 22px; padding: 22px 18px; }
.sdk-campaign--mobile .sdk-campaign__title { font-size: 24px; }
.sdk-campaign--mobile .sdk-campaign__desc { font-size: 12.5px; }
.sdk-campaign--mobile .sdk-campaign__hero-main { flex-direction: column; gap: 18px; }
.sdk-campaign--mobile .sdk-campaign__headline { flex: 0 0 auto; }
.sdk-campaign--mobile .sdk-campaign__countdown { width: 100%; }
.sdk-campaign--mobile .sdk-campaign__countdown-part { flex: 1; min-width: 0; }
.sdk-campaign--mobile .sdk-campaign__grid { grid-template-columns: 1fr; gap: 12px; }
.sdk-campaign--mobile .sdk-coupon { min-height: 124px; border-radius: 18px; }
.sdk-campaign--mobile .sdk-coupon__value { flex-basis: 104px; width: 104px; padding: 14px 8px; }
.sdk-campaign--mobile .sdk-coupon__amount { font-size: 26px; }
.sdk-campaign--mobile .sdk-coupon__notch { left: 98px; }
.sdk-campaign--mobile .sdk-coupon__body { padding: 13px 13px 12px; }
.sdk-campaign--mobile .sdk-coupon__name { font-size: 14px; }
.sdk-campaign__bottom-bar {
  position: fixed;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 20;
  margin: 0;
  padding: 12px 14px calc(12px + env(safe-area-inset-bottom, 0px));
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  background: rgba(255, 250, 245, 0.94);
  border-top: 1px solid var(--sdk-line);
  box-shadow: 0 -18px 40px -32px rgba(60, 35, 20, 0.55);
  backdrop-filter: blur(10px);
}
.sdk-campaign__bottom-bar-meta { font-size: 12px; color: var(--sdk-muted); line-height: 1.4; }
.sdk-campaign__bottom-bar-meta strong { display: block; font-size: 14px; color: var(--sdk-ink); }
.sdk-campaign__bottom-bar .sdk-campaign__claim-all { padding: 11px 22px; }

@media (prefers-reduced-motion: reduce) {
  .sdk-campaign *,
  .sdk-campaign *::before,
  .sdk-campaign *::after {
    animation-duration: 0.001ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.001ms !important;
  }
}
`;
