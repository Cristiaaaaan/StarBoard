// ECharts wrappers. Every chart re-reads the CSS palette on render, so the
// theme toggle only needs refreshAll().

import { t, label } from './i18n.js';
import { clock, dateTime, duration, num } from './fmt.js';

const ec = window.echarts;
const registry = new Set();

export function css(name) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

export function palette() {
  const names = ['text', 'muted', 'faint', 'grid', 'border', 'card', 'dl', 'ul', 'lat', 'loss', 'power', 'ok', 'warn', 'bad', 'info'];
  return Object.fromEntries(names.map((n) => [n, css(`--${n}`)]));
}

export function alpha(color, a) {
  if (color.startsWith('#')) {
    const n = parseInt(color.slice(1), 16);
    return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${a})`;
  }
  return color;
}

const fade = (color, top = 0.38) =>
  new ec.graphic.LinearGradient(0, 0, 0, 1, [
    { offset: 0, color: alpha(color, top) },
    { offset: 1, color: alpha(color, 0) },
  ]);

/** Creates a chart whose option is rebuilt from `build(palette, data)`. */
export function chart(el, build) {
  const inst = ec.init(el, null, { renderer: 'canvas' });
  new ResizeObserver(() => inst.resize()).observe(el);
  let data = null;
  const api = {
    inst,
    set(d) {
      data = d;
      inst.setOption(build(palette(), d), { notMerge: true, lazyUpdate: true });
    },
    refresh() {
      if (data) api.set(data);
    },
  };
  registry.add(api);
  return api;
}

export function refreshAll() {
  for (const c of registry) c.refresh();
}

// ------------------------------------------------------------ shared bits

const tooltip = (p, extra = {}) => ({
  trigger: 'axis',
  backgroundColor: p.card,
  borderColor: p.border,
  textStyle: { color: p.text, fontSize: 12 },
  axisPointer: { type: 'line', lineStyle: { color: p.faint, type: 'dashed' } },
  confine: true,
  ...extra,
});

const valueAxis = (p, extra = {}) => ({
  type: 'value',
  splitLine: { lineStyle: { color: p.grid } },
  axisLabel: { color: p.muted, fontSize: 11 },
  axisLine: { show: false },
  axisTick: { show: false },
  ...extra,
});

const timeAxis = (p, fmt = (v) => clock(v)) => ({
  type: 'time',
  axisLabel: { color: p.muted, fontSize: 11, formatter: fmt, hideOverlap: true },
  axisLine: { lineStyle: { color: p.border } },
  axisTick: { show: false },
  splitLine: { show: false },
});

const line = (name, color, data, extra = {}) => ({
  name,
  type: 'line',
  data,
  showSymbol: false,
  sampling: 'lttb',
  connectNulls: false,
  lineStyle: { width: 1.7, color },
  itemStyle: { color },
  areaStyle: { color: fade(color) },
  emphasis: { disabled: true },
  ...extra,
});

const grid = { left: 8, right: 12, top: 14, bottom: 6, containLabel: true };

const fmtTip = (rows, unitOf) => {
  if (!rows.length) return '';
  const head = clock(rows[0].value[0], true);
  const body = rows
    .map((r) => `${r.marker}${r.seriesName} <b style="float:right;margin-left:16px">${r.value[1] == null ? '—' : num(r.value[1], 1)} ${unitOf(r)}</b>`)
    .join('<br>');
  return `${head}<br>${body}`;
};

// ------------------------------------------------------------ builders

/** d = { dl: [[t, Mbps]], ul: [[t, Mbps]] } */
export const throughput = (p, d) => ({
  animation: false,
  grid,
  tooltip: tooltip(p, { formatter: (rows) => fmtTip(rows, () => 'Mbps') }),
  xAxis: timeAxis(p),
  yAxis: valueAxis(p, { axisLabel: { color: p.muted, fontSize: 11, formatter: (v) => `${v}` }, name: 'Mbps', nameTextStyle: { color: p.faint, fontSize: 11, align: 'left' } }),
  series: [line(t('chart.download'), p.dl, d.dl), line(t('chart.upload'), p.ul, d.ul)],
});

/** d = { lat: [[t, ms|null]], loss: [[t, %]] } */
export const latency = (p, d) => ({
  animation: false,
  grid,
  tooltip: tooltip(p, { formatter: (rows) => fmtTip(rows, (r) => (r.seriesIndex === 0 ? 'ms' : '%')) }),
  xAxis: timeAxis(p),
  yAxis: [
    valueAxis(p, { name: 'ms', nameTextStyle: { color: p.faint, fontSize: 11, align: 'left' }, scale: true }),
    valueAxis(p, { max: 100, min: 0, splitLine: { show: false }, axisLabel: { color: p.faint, fontSize: 10, formatter: '{value}%' } }),
  ],
  series: [
    line(t('chart.latency'), p.lat, d.lat, { areaStyle: { color: fade(p.lat, 0.22) } }),
    { name: t('chart.loss'), type: 'bar', yAxisIndex: 1, data: d.loss, barWidth: 2, barMinHeight: 0, itemStyle: { color: alpha(p.loss, 0.85) }, emphasis: { disabled: true } },
  ],
});

/** values: numbers (nulls allowed) */
export const spark = (color) => (p, values) => ({
  animation: false,
  grid: { left: 0, right: 0, top: 4, bottom: 0 },
  xAxis: { type: 'category', show: false, boundaryGap: false },
  yAxis: { type: 'value', show: false, scale: true },
  series: [{ type: 'line', data: values, showSymbol: false, smooth: 0.3, lineStyle: { width: 1.4, color: p[color] }, areaStyle: { color: fade(p[color], 0.28) }, silent: true }],
});

/** v: 0..1 */
export const ring = (p, v) => ({
  animation: true,
  series: [{
    type: 'gauge', startAngle: 90, endAngle: -270, min: 0, max: 1, radius: '100%',
    progress: { show: true, roundCap: true, width: 7, itemStyle: { color: v >= 0.75 ? p.ok : v >= 0.4 ? p.warn : p.bad } },
    axisLine: { lineStyle: { width: 7, color: [[1, p.grid]] } },
    pointer: { show: false }, axisTick: { show: false }, splitLine: { show: false }, axisLabel: { show: false },
    detail: { show: false }, data: [{ value: v }],
  }],
});

/** d = { bins: [[from, count]], width, marks: [[label, ms]] } */
export const histogram = (p, d) => ({
  animation: false,
  grid: { left: 8, right: 12, top: 22, bottom: 4, containLabel: true },
  tooltip: tooltip(p, {
    trigger: 'item',
    formatter: (r) => `${num(r.value[0], 0)}–${num(r.value[0] + d.width, 0)} ms<br><b>${r.value[1]}</b> s`,
  }),
  xAxis: valueAxis(p, { scale: true, splitLine: { show: false }, axisLabel: { color: p.muted, fontSize: 11, formatter: '{value} ms' } }),
  yAxis: valueAxis(p, { axisLabel: { show: false }, splitLine: { show: false } }),
  series: [{
    type: 'bar', data: d.bins.map(([x, c]) => [x + d.width / 2, c]), barWidth: '88%',
    itemStyle: { color: fade(p.lat, 0.9), borderRadius: [3, 3, 0, 0] },
    markLine: {
      symbol: 'none', silent: true,
      label: { color: p.muted, fontSize: 10, formatter: (m) => m.name },
      lineStyle: { color: p.faint, type: 'dashed' },
      data: d.marks.map(([name, x]) => ({ name, xAxis: x })),
    },
  }],
});

const LANES = ['outage', 'dish', 'network', 'router', 'client'];
export function laneOf(reason) {
  if (reason.startsWith('OUTAGE_')) return 'outage';
  if (reason.startsWith('UT_ALERT_')) return 'dish';
  if (reason.startsWith('CLIENT_') || reason.startsWith('MESH_')) return 'client';
  if (reason.startsWith('ROUTER_')) return 'router';
  return 'network';
}

/** d = { events, start, end } */
export const timeline = (p, d) => {
  const sevColor = { WARNING: p.bad, CAUTION: p.warn, ADVISORY: p.info };
  const used = LANES.filter((l) => d.events.some((e) => laneOf(e.reason) === l));
  const lanes = used.length ? used : ['outage'];
  const data = d.events.map((e) => ({
    value: [lanes.indexOf(laneOf(e.reason)), e.start_ms, e.start_ms + e.duration_s * 1000, e.duration_s],
    event: e,
    itemStyle: { color: sevColor[e.severity] ?? p.muted },
  }));
  return {
    animation: false,
    grid: { left: 8, right: 16, top: 8, bottom: 6, containLabel: true },
    tooltip: {
      trigger: 'item', backgroundColor: p.card, borderColor: p.border, textStyle: { color: p.text, fontSize: 12 }, confine: true,
      formatter: (r) => `<b>${label(r.data.event.reason)}</b><br>${dateTime(r.data.event.start_ms)} · ${duration(r.data.event.duration_s)}<br>${t(`sev.${r.data.event.severity}`)}`,
    },
    xAxis: { ...timeAxis(p, (v) => dateTime(v)), min: d.start, max: d.end, splitLine: { show: true, lineStyle: { color: p.grid } } },
    yAxis: {
      type: 'category', data: lanes.map((l) => t(`events.lane.${l}`)), inverse: true,
      axisLabel: { color: p.muted, fontSize: 11 }, axisLine: { show: false }, axisTick: { show: false },
      splitLine: { show: true, lineStyle: { color: p.grid } },
    },
    dataZoom: [{ type: 'inside', xAxisIndex: 0, filterMode: 'weakFilter' }],
    series: [{
      type: 'custom',
      encode: { x: [1, 2], y: 0 },
      data,
      renderItem: (params, api) => {
        const lane = api.value(0);
        const a = api.coord([api.value(1), lane]);
        const b = api.coord([api.value(2), lane]);
        const h = api.size([0, 1])[1] * 0.46;
        const w = Math.max(b[0] - a[0], 4);
        return {
          type: 'rect',
          shape: { x: a[0] - (w === 4 ? 2 : 0), y: a[1] - h / 2, width: w, height: h, r: 2 },
          style: api.style(),
        };
      },
    }],
  };
};

/** Time-of-day labels up to a day of data, date + time beyond. */
const longAxis = (p, points) => {
  const span = points.length ? points[points.length - 1].t - points[0].t : 0;
  return timeAxis(p, (v) => (span > 86400 ? dateTime(v) : clock(v)));
};

/** points: MinutePoint[] (t in seconds) */
export const longThroughput = (p, points) => {
  const at = (k) => points.map((x) => [x.t * 1000, x[k] / 1e6]);
  return {
    animation: false,
    grid,
    tooltip: tooltip(p, { formatter: (rows) => fmtTip(rows, () => 'Mbps') }),
    legend: { show: false },
    xAxis: longAxis(p, points),
    yAxis: valueAxis(p, { name: 'Mbps', nameTextStyle: { color: p.faint, fontSize: 11, align: 'left' } }),
    series: [
      line(t('chart.download'), p.dl, at('dl')),
      line(t('chart.upload'), p.ul, at('ul')),
      line(`${t('chart.download')} ${t('chart.peak')}`, alpha(p.dl, 0.45), at('dl_max'), { areaStyle: undefined, lineStyle: { width: 1, type: 'dashed', color: alpha(p.dl, 0.45) } }),
    ],
  };
};

export const longLatency = (p, points) => ({
  animation: false,
  grid,
  tooltip: tooltip(p, { formatter: (rows) => fmtTip(rows, (r) => (r.seriesIndex === 1 ? '%' : 'ms')) }),
  xAxis: longAxis(p, points),
  yAxis: [
    valueAxis(p, { name: 'ms', nameTextStyle: { color: p.faint, fontSize: 11, align: 'left' }, scale: true }),
    valueAxis(p, { min: 0, splitLine: { show: false }, axisLabel: { color: p.faint, fontSize: 10, formatter: '{value}%' } }),
  ],
  series: [
    line(t('chart.latency'), p.lat, points.map((x) => [x.t * 1000, x.lat]), { areaStyle: { color: fade(p.lat, 0.2) } }),
    { name: t('chart.loss'), type: 'bar', yAxisIndex: 1, barMaxWidth: 4, data: points.map((x) => [x.t * 1000, +(x.drop * 100).toFixed(2)]), itemStyle: { color: alpha(p.loss, 0.8) } },
  ],
});

/** d = [[t, W]] */
export const power = (p, d) => ({
  animation: false,
  grid,
  tooltip: tooltip(p, { formatter: (rows) => fmtTip(rows, () => 'W') }),
  xAxis: timeAxis(p),
  yAxis: valueAxis(p, { scale: true, axisLabel: { color: p.muted, fontSize: 11, formatter: '{value} W' } }),
  series: [line(t('chart.power'), p.power, d)],
});

/** pairs: [[stage, seconds]] */
export const boot = (p, pairs) => {
  const rows = pairs.filter(([, s]) => s > 0).sort((a, b) => a[1] - b[1]);
  return {
    animation: false,
    grid: { left: 8, right: 34, top: 4, bottom: 4, containLabel: true },
    tooltip: { trigger: 'item', backgroundColor: p.card, borderColor: p.border, textStyle: { color: p.text, fontSize: 12 }, formatter: (r) => `${r.name}: <b>${r.value} s</b>` },
    xAxis: { type: 'value', show: false },
    yAxis: { type: 'category', inverse: true, data: rows.map(([k]) => label(k)), axisLabel: { color: p.muted, fontSize: 11 }, axisLine: { show: false }, axisTick: { show: false } },
    series: [{
      type: 'bar', data: rows.map(([, s]) => s), barWidth: 9,
      itemStyle: { borderRadius: 5, color: new ec.graphic.LinearGradient(0, 0, 1, 0, [{ offset: 0, color: alpha(p.dl, 0.25) }, { offset: 1, color: p.dl }]) },
      label: { show: true, position: 'right', color: p.muted, fontSize: 11, formatter: '{c} s' },
    }],
  };
};

/** results: SpeedResult[] */
export const speedHistory = (p, results) => ({
  animation: false,
  grid: { left: 8, right: 8, top: 10, bottom: 4, containLabel: true },
  tooltip: {
    trigger: 'axis', backgroundColor: p.card, borderColor: p.border, textStyle: { color: p.text, fontSize: 12 }, confine: true,
    formatter: (rows) => `${dateTime(results[rows[0].dataIndex].t_ms)}<br>${rows.map((r) => `${r.marker}${r.seriesName} <b>${num(r.value, 1)} Mbps</b>`).join('<br>')}`,
  },
  xAxis: { type: 'category', data: results.map((r) => dateTime(r.t_ms)), axisLabel: { show: false }, axisTick: { show: false }, axisLine: { lineStyle: { color: p.border } } },
  yAxis: valueAxis(p, { axisLabel: { color: p.muted, fontSize: 10 } }),
  series: [
    { name: t('chart.download'), type: 'bar', data: results.map((r) => r.download_mbps), itemStyle: { color: p.dl, borderRadius: [3, 3, 0, 0] }, barMaxWidth: 12 },
    { name: t('chart.upload'), type: 'bar', data: results.map((r) => r.upload_mbps), itemStyle: { color: p.ul, borderRadius: [3, 3, 0, 0] }, barMaxWidth: 12 },
  ],
});
