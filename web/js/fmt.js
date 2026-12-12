// Number, time and unit formatting shared by every panel.

import { t, lang } from './i18n.js';

export const DASH = '—';

const isNum = (v) => typeof v === 'number' && Number.isFinite(v);

export function num(v, digits = 1) {
  if (!isNum(v)) return DASH;
  return v.toLocaleString(lang(), { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

/** Bits per second → Mbps (value only). */
export const mbps = (bps) => (isNum(bps) ? bps / 1e6 : null);

/** Adaptive rate text: "842 kbps", "23.4 Mbps". */
export function rate(bps) {
  if (!isNum(bps)) return { value: DASH, unit: '' };
  if (bps < 1e6) return { value: num(bps / 1e3, 0), unit: 'kbps' };
  return { value: num(bps / 1e6, bps < 1e8 ? 1 : 0), unit: 'Mbps' };
}

export function pct(fraction, digits = 1) {
  return isNum(fraction) ? `${num(fraction * 100, digits)}%` : DASH;
}

/** Seconds → "2g 14h 03m" / "14h 03m" / "3m 12s". */
export function duration(seconds) {
  if (!isNum(seconds)) return DASH;
  const s = Math.max(0, Math.round(seconds));
  const d = Math.floor(s / 86400);
  const h = Math.floor((s % 86400) / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const dd = t('unit.day');
  const pad = (n) => String(n).padStart(2, '0');
  if (d > 0) return `${d}${dd} ${h}h ${pad(m)}m`;
  if (h > 0) return `${h}h ${pad(m)}m`;
  if (m > 0) return `${m}m ${pad(sec)}s`;
  return seconds < 10 && seconds % 1 ? `${num(seconds, 1)}s` : `${sec}s`;
}

export function clock(ms, withSeconds = false) {
  if (!isNum(ms) || ms <= 0) return DASH;
  return new Date(ms).toLocaleTimeString(lang(), {
    hour: '2-digit',
    minute: '2-digit',
    second: withSeconds ? '2-digit' : undefined,
  });
}

export function dateTime(ms) {
  if (!isNum(ms) || ms <= 0) return DASH;
  return new Date(ms).toLocaleString(lang(), {
    day: '2-digit',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function ago(ms, now = Date.now()) {
  if (!isNum(ms) || ms <= 0) return DASH;
  return t('time.ago', { d: duration((now - ms) / 1000) });
}

export function deg(v, digits = 1) {
  return isNum(v) ? `${num(v, digits)}°` : DASH;
}

/** Quantile of a sorted array (linear interpolation). */
export function quantile(sorted, q) {
  if (!sorted.length) return null;
  const pos = (sorted.length - 1) * q;
  const lo = Math.floor(pos);
  const hi = Math.ceil(pos);
  return sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo);
}

export function escapeHtml(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
}
