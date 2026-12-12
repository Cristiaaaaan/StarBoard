// StarBoard front end: one SSE stream for live state, plus REST fetches for
// the 15-minute history, the obstruction map, long-term metrics and speed
// test results.

import { t, setLang, lang, applyStatic, label } from './i18n.js';
import { num, pct, duration, ago, quantile, mbps, DASH } from './fmt.js';
import * as C from './charts.js';
import * as P from './panels.js';
import { drawSky } from './skymap.js';

const $ = (id) => document.getElementById(id);
const HISTORY_LEN = 900;
const SPARK_LEN = 120;

const state = {
  snap: null,
  live: [], // { seq, t, lat, drop, dl, ul, pw }
  events: [],
  logStart: 0,
  eventCount: -1,
  map: null,
  mapFetched: null,
  hours: Number(localStorage.getItem('sb.hours')) || 24,
  speedLast: undefined,
  lastTick: 0,
};

const charts = {
  throughput: C.chart($('chart-throughput'), C.throughput),
  latency: C.chart($('chart-latency'), C.latency),
  events: C.chart($('chart-events'), C.timeline),
  longTp: C.chart($('chart-long-tp'), C.longThroughput),
  longLat: C.chart($('chart-long-lat'), C.longLatency),
  dist: C.chart($('chart-dist'), C.histogram),
  power: C.chart($('chart-power'), C.power),
  boot: C.chart($('chart-boot'), C.boot),
  speed: C.chart($('chart-speed'), C.speedHistory),
  sparkLat: C.chart(document.querySelector('[data-kpi="latency"] .kpi-spark'), C.spark('lat')),
  sparkDl: C.chart(document.querySelector('[data-kpi="download"] .kpi-spark'), C.spark('dl')),
  sparkUl: C.chart(document.querySelector('[data-kpi="upload"] .kpi-spark'), C.spark('ul')),
  sparkLoss: C.chart(document.querySelector('[data-kpi="loss"] .kpi-spark'), C.spark('loss')),
  ring: C.chart(document.querySelector('[data-kpi="signal"] .kpi-ring'), C.ring),
};

async function getJson(url) {
  const r = await fetch(url, { cache: 'no-store' });
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  return r.json();
}

// ------------------------------------------------------------ data loading

async function loadHistory() {
  try {
    const h = await getJson('/api/history');
    const n = h.drop_rate.length;
    const first = h.current - n;
    state.live = h.drop_rate.map((drop, i) => ({
      seq: first + i,
      t: h.fetched_ms - (n - 1 - i) * 1000,
      lat: h.latency_ms[i],
      drop,
      dl: h.downlink_bps[i],
      ul: h.uplink_bps[i],
      pw: h.power_w[i] ?? null,
    }));
    state.events = h.events;
    state.logStart = h.log_start_ms;
    renderLive();
    renderEvents();
  } catch {
    /* dish not reached yet: the next tick retries */
  }
}

async function loadMap() {
  try {
    state.map = await getJson('/api/obstruction-map');
  } catch {
    state.map = null;
  }
  renderSky();
}

async function loadLongTerm() {
  try {
    const points = await getJson(`/api/metrics?hours=${state.hours}`);
    const empty = points.length === 0;
    $('long-empty').hidden = !empty;
    $('chart-long-tp').hidden = empty;
    $('chart-long-lat').hidden = empty;
    $('long-meta').textContent = empty ? '' : t('longterm.points', { n: points.length });
    if (!empty) {
      charts.longTp.set(points);
      charts.longLat.set(points);
    }
  } catch {
    /* retried on the next interval */
  }
}

async function loadSpeedResults() {
  try {
    const results = await getJson('/api/speedtest');
    $('chart-speed').hidden = results.length === 0;
    if (results.length) charts.speed.set(results.slice(-24));
  } catch {
    /* retried when the next result arrives */
  }
}

// ------------------------------------------------------------ tick handling

function ingestTail(snap) {
  const tail = snap.tail;
  if (!tail.length) return;
  const newest = tail[tail.length - 1].seq;
  const last = state.live.length ? state.live[state.live.length - 1].seq : null;
  if (last == null || tail[0].seq > last + 1 || newest < last) {
    loadHistory();
    return;
  }
  for (const s of tail) {
    if (s.seq <= last) continue;
    state.live.push({
      seq: s.seq,
      t: snap.now_ms - (newest - s.seq) * 1000,
      lat: s.latency_ms,
      drop: s.drop_rate,
      dl: s.downlink_bps,
      ul: s.uplink_bps,
      pw: s.power_w,
    });
  }
  if (state.live.length > HISTORY_LEN) state.live.splice(0, state.live.length - HISTORY_LEN);
}

function onTick(snap) {
  state.snap = snap;
  state.lastTick = Date.now();
  ingestTail(snap);
  if (snap.event_count !== state.eventCount) {
    state.eventCount = snap.event_count;
    loadHistory();
  }
  if (snap.map_fetched_ms !== state.mapFetched) {
    state.mapFetched = snap.map_fetched_ms;
    if (snap.map_fetched_ms) loadMap();
  }
  const lastSpeed = snap.speedtest.last?.t_ms ?? null;
  if (lastSpeed !== state.speedLast) {
    state.speedLast = lastSpeed;
    loadSpeedResults();
  }
  render();
}

// ------------------------------------------------------------ rendering

function renderStatus() {
  const el = $('status');
  const snap = state.snap;
  let st = 'connecting';
  let text = t('status.connecting');
  let meta = '';
  if (snap && Date.now() - state.lastTick < 6000) {
    const s = snap.dish.status;
    if (!s) {
      st = 'offline';
      text = t('status.offline');
      meta = snap.dish.last_ok_ms ? t('status.updated', { t: ago(snap.dish.last_ok_ms) }) : snap.dish.addr;
    } else if (s.outage) {
      st = 'outage';
      text = `${t('status.outage')}: ${label(s.outage.cause)}`;
      meta = duration(s.outage.duration_s);
    } else {
      st = 'online';
      text = t('status.online');
      meta = `${s.hardware_version} · ${snap.dish.addr}`;
    }
  }
  el.dataset.state = st;
  $('status-text').textContent = text;
  $('status-meta').textContent = meta;
}

function renderKpis() {
  const s = state.snap?.dish.status;
  const stale = !s;
  const recent = state.live.slice(-SPARK_LEN);
  P.setKpi('latency', s?.latency_ms != null ? num(s.latency_ms, 1) : DASH, 'ms', s ? `${t('chart.latency_max')} 2 min: ${num(Math.max(...recent.map((x) => x.lat ?? 0)), 0)} ms` : '', stale);
  P.rateKpi('download', s?.downlink_bps, stale);
  P.rateKpi('upload', s?.uplink_bps, stale);
  P.setKpi('loss', s ? num(s.drop_rate * 100, s.drop_rate > 0 ? 1 : 0) : DASH, '%', null, stale).classList.toggle('bad', (s?.drop_rate ?? 0) > 0);
  P.setKpi('signal', s ? num(s.signal_quality * 100, 0) : DASH, '%', s ? P.signalHint(s) : '', stale);
  P.setKpi('uptime', s ? duration(s.uptime_s) : DASH, '', s ? t('kpi.uptime_hint', { n: s.bootcount }) : '', stale);
  charts.sparkLat.set(recent.map((x) => x.lat));
  charts.sparkDl.set(recent.map((x) => x.dl));
  charts.sparkUl.set(recent.map((x) => x.ul));
  charts.sparkLoss.set(recent.map((x) => x.drop * 100));
  charts.ring.set(s ? s.signal_quality : 0);
}

function legend(id, items) {
  $(id).innerHTML = items.map(([color, name, value]) => `<span><i style="background:var(--${color})"></i>${name}<b>${value}</b></span>`).join('');
}

function latencyStats() {
  const lats = state.live.map((x) => x.lat).filter((x) => x != null).sort((a, b) => a - b);
  if (!lats.length) return null;
  return {
    n: state.live.length,
    min: lats[0],
    max: lats[lats.length - 1],
    p50: quantile(lats, 0.5),
    p90: quantile(lats, 0.9),
    p99: quantile(lats, 0.99),
    loss: state.live.reduce((a, x) => a + x.drop, 0) / state.live.length,
    sorted: lats,
  };
}

function renderDistribution(stats) {
  P.distFacts(stats);
  if (!stats) return;
  const lo = Math.floor(stats.min);
  const hi = Math.ceil(quantile(stats.sorted, 0.995));
  const width = Math.max(0.5, Math.ceil((hi - lo) / 32 / 0.5) * 0.5);
  const bins = new Map();
  for (const v of stats.sorted) {
    if (v > hi) break;
    const b = lo + Math.floor((v - lo) / width) * width;
    bins.set(b, (bins.get(b) ?? 0) + 1);
  }
  charts.dist.set({
    bins: [...bins.entries()],
    width,
    marks: [[t('dist.p50'), stats.p50], ['P90', stats.p90]],
  });
}

function renderLive() {
  const live = state.live;
  const dl = live.map((x) => [x.t, mbps(x.dl)]);
  const ul = live.map((x) => [x.t, mbps(x.ul)]);
  charts.throughput.set({ dl, ul });
  charts.latency.set({
    lat: live.map((x) => [x.t, x.lat]),
    loss: live.map((x) => [x.t, +(x.drop * 100).toFixed(1)]),
  });
  const avg = (k) => live.reduce((a, x) => a + (x[k] ?? 0), 0) / Math.max(1, live.length);
  legend('tp-legend', [
    ['dl', t('chart.download'), `${num(mbps(avg('dl')), 1)} Mbps ${t('chart.avg')}`],
    ['ul', t('chart.upload'), `${num(mbps(avg('ul')), 1)} Mbps ${t('chart.avg')}`],
  ]);
  const stats = latencyStats();
  legend('lat-legend', [
    ['lat', t('dist.p50'), stats ? `${num(stats.p50, 1)} ms` : DASH],
    ['loss', t('chart.loss'), stats ? pct(stats.loss, 2) : DASH],
  ]);
  renderDistribution(stats);
  const pw = live.filter((x) => x.pw != null);
  P.powerFacts(pw.map((x) => x.pw));
  if (pw.length) charts.power.set(pw.map((x) => [x.t, x.pw]));
}

function renderEvents() {
  const now = state.snap?.now_ms ?? Date.now();
  P.eventList(state.events, state.logStart, now);
  charts.events.set({ events: state.events, start: state.logStart || now - 86400000, end: now });
}

function renderSky() {
  const s = state.snap?.dish.status;
  $('sky-empty').hidden = Boolean(state.map);
  drawSky($('sky'), state.map, s?.alignment);
  P.skyFacts(s, state.map);
}

let bootKey = '';
function render() {
  const snap = state.snap;
  const s = snap.dish.status;
  renderStatus();
  renderKpis();
  renderLive();
  renderSky();
  P.alerts(snap);
  P.alignment(s);
  P.system(s);
  P.router(snap.router);
  P.speed(snap.speedtest, runSpeedTest);
  if (s) {
    const key = JSON.stringify(s.init_durations) + lang();
    if (key !== bootKey) {
      bootKey = key;
      charts.boot.set(s.init_durations);
    }
  }
  $('footer').textContent = t('footer.source', { dish: snap.dish.addr, router: snap.router?.addr ?? '—' });
}

// ------------------------------------------------------------ actions

async function runSpeedTest() {
  const r = await fetch('/api/speedtest', { method: 'POST' });
  if (r.ok || r.status === 409) {
    state.snap.speedtest.running = state.snap.speedtest.running ?? { phase: 'latency', mbps: 0, started_ms: Date.now() };
    P.speed(state.snap.speedtest, runSpeedTest);
  }
}

async function setSchedule(minutes) {
  await fetch('/api/speedtest/schedule', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ every_min: minutes }),
  });
}

function setupControls() {
  for (const b of document.querySelectorAll('[data-lang]')) {
    b.setAttribute('aria-pressed', String(b.dataset.lang === lang()));
    b.onclick = () => {
      setLang(b.dataset.lang);
      for (const x of document.querySelectorAll('[data-lang]')) x.setAttribute('aria-pressed', String(x.dataset.lang === lang()));
      applyStatic();
      bootKey = '';
      C.refreshAll();
      if (state.snap) {
        P.speedSelect(state.snap.speedtest.every_min, setSchedule);
        render();
        renderEvents();
      }
      loadLongTerm();
    };
  }
  $('theme-toggle').onclick = () => {
    const next = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = next;
    localStorage.setItem('sb.theme', next);
    C.refreshAll();
    renderSky();
  };
  for (const b of document.querySelectorAll('[data-hours]')) {
    b.setAttribute('aria-pressed', String(Number(b.dataset.hours) === state.hours));
    b.onclick = () => {
      state.hours = Number(b.dataset.hours);
      localStorage.setItem('sb.hours', String(state.hours));
      for (const x of document.querySelectorAll('[data-hours]')) x.setAttribute('aria-pressed', String(x === b));
      loadLongTerm();
    };
  }
}

function connect() {
  const es = new EventSource('/api/stream');
  let first = true;
  es.addEventListener('tick', (e) => {
    const snap = JSON.parse(e.data);
    if (!snap.dish) return;
    if (first) {
      first = false;
      P.speedSelect(snap.speedtest.every_min, setSchedule);
    }
    onTick(snap);
  });
}

document.documentElement.lang = lang();
applyStatic();
setupControls();
loadHistory();
loadLongTerm();
connect();
setInterval(loadLongTerm, 60_000);
setInterval(renderStatus, 2000);
