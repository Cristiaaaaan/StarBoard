// DOM renderers for the non-chart panels.

import { t, label } from './i18n.js';
import { DASH, num, pct, rate, duration, deg, dateTime, clock, escapeHtml as h } from './fmt.js';

const $ = (id) => document.getElementById(id);
const fact = (k, v) => `<div><dt>${h(k)}</dt><dd>${v}</dd></div>`;
const signed = (v) => `${v > 0 ? '+' : v < 0 ? '−' : ''}${num(Math.abs(v), 1)}°`;

export function setKpi(name, value, unit, hint, stale = false) {
  const el = document.querySelector(`[data-kpi="${name}"]`);
  el.querySelector('.v').textContent = value;
  if (unit != null) el.querySelector('.u').textContent = unit;
  if (hint != null) el.querySelector('.kpi-hint').textContent = hint;
  el.classList.toggle('stale', stale);
  return el;
}

export function alerts(snap) {
  const box = $('alerts');
  const items = [];
  const s = snap.dish.status;
  if (!s && snap.dish.error) items.push({ text: `${t('status.offline')} · ${snap.dish.addr}`, bad: true });
  if (s?.outage) items.push({ text: `${t('status.outage')}: ${label(s.outage.cause)} · ${duration(s.outage.duration_s)}`, bad: true });
  for (const a of s?.alerts ?? []) items.push({ text: label(a), bad: false });
  if (s && s.disablement_code !== 'OKAY') items.push({ text: `${t('sys.account')}: ${label(s.disablement_code)}`, bad: true });
  box.hidden = items.length === 0;
  box.innerHTML = items.map((i) => `<span class="alert${i.bad ? ' bad' : ''}">${h(i.text)}</span>`).join('');
}

export function skyFacts(s, map) {
  const o = s?.obstruction;
  if (!o) {
    $('sky-facts').innerHTML = '';
    return;
  }
  const prolonged = o.avg_prolonged_duration_s != null
    ? `${duration(o.avg_prolonged_duration_s)} <small>/ ${duration(o.avg_prolonged_interval_s)}</small>`
    : DASH;
  $('sky-facts').innerHTML = [
    fact(t('sky.fraction'), `${pct(o.fraction_obstructed, 2)} <small>${t('events.since', { d: duration(o.valid_s) })}</small>`),
    fact(t('sky.now'), o.currently_obstructed ? `<span class="bad">${t('sky.now_obstructed')}</span>` : `<span class="good">${t('sky.now_clear')}</span>`),
    fact(t('sky.map_valid'), `${o.map_valid ? t('sky.map_converged') : t('sky.map_partial')} <small>· ${num(o.patches_valid, 0)} ${t('sky.patches').toLowerCase()}</small>`),
    fact(t('sky.prolonged'), prolonged),
  ].join('');
  $('sky-meta').textContent = map ? `${map.rows}×${map.cols} · ${clock(map.fetched_ms)}` : '';
}

function compass(a) {
  const ticks = Array.from({ length: 72 }, (_, i) => {
    const major = i % 18 === 0;
    const r1 = major ? 70 : i % 6 === 0 ? 74 : 77;
    const ang = (i * 5 * Math.PI) / 180;
    return `<line x1="${90 + r1 * Math.sin(ang)}" y1="${90 - r1 * Math.cos(ang)}" x2="${90 + 80 * Math.sin(ang)}" y2="${90 - 80 * Math.cos(ang)}" stroke="var(--${major ? 'muted' : 'faint'})" stroke-width="${major ? 2 : 1}"/>`;
  }).join('');
  const labels = [['N', 0], ['E', 90], ['S', 180], ['W', 270]]
    .map(([l, d]) => {
      const ang = (d * Math.PI) / 180;
      return `<text x="${90 + 58 * Math.sin(ang)}" y="${90 - 58 * Math.cos(ang) + 4}" text-anchor="middle" font-size="12" font-weight="600" fill="var(--muted)">${l}</text>`;
    })
    .join('');
  return `<svg viewBox="0 0 180 180" role="img" aria-label="${h(t('align.azimuth'))} ${num(a.azimuth_deg, 1)}°">
    <circle cx="90" cy="90" r="84" fill="var(--card-2)" stroke="var(--border)"/>
    ${ticks}${labels}
    <g transform="rotate(${a.desired_azimuth_deg} 90 90)"><line x1="90" y1="90" x2="90" y2="16" stroke="var(--warn)" stroke-width="2" stroke-dasharray="4 4"/></g>
    <g transform="rotate(${a.azimuth_deg} 90 90)">
      <path d="M90 14 L97 90 L90 98 L83 90 Z" fill="var(--dl)"/>
      <path d="M90 166 L95 90 L85 90 Z" fill="var(--faint)" opacity=".6"/>
    </g>
    <circle cx="90" cy="90" r="26" fill="var(--card)" stroke="var(--border)"/>
    <text x="90" y="88" text-anchor="middle" font-size="17" font-weight="650" fill="var(--text)">${num(a.tilt_deg, 1)}°</text>
    <text x="90" y="104" text-anchor="middle" font-size="9.5" fill="var(--muted)">${h(t('align.tilt').toLowerCase())}</text>
  </svg>`;
}

export function alignment(s) {
  const a = s?.alignment;
  if (!a) {
    $('alignment').innerHTML = '';
    return;
  }
  const dAz = ((a.desired_azimuth_deg - a.azimuth_deg + 540) % 360) - 180;
  const dEl = a.desired_elevation_deg - a.elevation_deg;
  const v = (x) => `${num(Math.abs(x), 1)}°`;
  const advice = [
    dAz >= 0 ? t('align.rotate_cw', { v: v(dAz) }) : t('align.rotate_ccw', { v: v(dAz) }),
    dEl >= 0 ? t('align.tilt_up', { v: v(dEl) }) : t('align.tilt_down', { v: v(dEl) }),
  ].join(', ');
  $('alignment').innerHTML = `${compass(a)}
    <div>
      <dl class="facts">
        ${fact(t('align.azimuth'), `${deg(a.azimuth_deg)} <small>· ${t('align.desired')} ${deg(a.desired_azimuth_deg)}</small>`)}
        ${fact(t('align.elevation'), `${deg(a.elevation_deg)} <small>· ${t('align.desired')} ${deg(a.desired_elevation_deg)}</small>`)}
        ${fact(t('align.attitude'), `${h(label(a.attitude_state))} <small>· ${t('align.uncertainty', { v: deg(a.attitude_uncertainty_deg, 2) })}</small>`)}
      </dl>
      <div class="align-advice"><span class="note">${h(t('align.delta'))}</span><br><b>${signed(dAz)}</b> ${h(t('align.azimuth').toLowerCase())} · <b>${signed(dEl)}</b> ${h(t('align.elevation').toLowerCase())}<br><span class="note">${h(advice)}</span></div>
    </div>`;
  $('align-meta').textContent = '';
}

export function eventList(events, logStart, now) {
  $('events-meta').textContent = logStart ? `${events.length} · ${t('events.since', { d: duration((now - logStart) / 1000) })}` : '';
  const list = $('event-list');
  if (!events.length) {
    list.innerHTML = `<li style="grid-column:1/-1"><span></span><span>${h(t('events.none'))}</span><span></span></li>`;
    return;
  }
  list.innerHTML = events
    .slice()
    .reverse()
    .map((e) => `<li><span class="sev sev-${h(e.severity)}"></span><span>${h(label(e.reason))}<div class="ev-sub">${h(t(`sev.${e.severity}`))} · ${duration(e.duration_s)}</div></span><time>${dateTime(e.start_ms)}</time></li>`)
    .join('');
}

export function distFacts(stats) {
  $('dist-facts').innerHTML = stats
    ? [
        fact(t('dist.p50'), `${num(stats.p50, 1)} <small>ms</small>`),
        fact(t('dist.p90'), `${num(stats.p90, 1)} <small>ms</small>`),
        fact(t('dist.p99'), `${num(stats.p99, 1)} <small>ms</small>`),
        fact(t('dist.min'), `${num(stats.min, 1)} <small>ms</small>`),
        fact(t('dist.max'), `${num(stats.max, 1)} <small>ms</small>`),
        fact(t('dist.loss'), pct(stats.loss, 2)),
      ].join('')
    : '';
  $('dist-meta').textContent = stats ? t('dist.samples', { n: stats.n }) : '';
}

export function powerFacts(values) {
  const v = values.filter((x) => Number.isFinite(x));
  $('power-empty').hidden = v.length > 0;
  $('chart-power').hidden = v.length === 0;
  $('power-facts').innerHTML = v.length
    ? [
        fact(t('power.now'), `${num(v[v.length - 1], 1)} <small>W</small>`),
        fact(t('power.avg'), `${num(v.reduce((a, b) => a + b, 0) / v.length, 1)} <small>W</small>`),
        fact(t('power.max'), `${num(Math.max(...v), 1)} <small>W</small>`),
      ].join('')
    : '';
}

const SCHEDULE = [0, 30, 60, 180, 360, 720, 1440];

export function speedSelect(current, onChange) {
  const sel = $('speed-every');
  sel.innerHTML = SCHEDULE.map((m) => {
    const text = m === 0 ? t('speed.off') : m < 60 ? t('speed.min', { n: m }) : t('speed.hours', { n: m / 60 });
    return `<option value="${m}"${m === current ? ' selected' : ''}>${h(text)}</option>`;
  }).join('');
  sel.onchange = () => onChange(Number(sel.value));
}

export function speed(st, onRun) {
  const box = $('speed');
  const last = st.last;
  const r = st.running;
  const big = (cls, v, l) => `<div class="speed-num ${cls}"><div class="l">${h(l)}</div><span class="v">${v}</span><span class="u">Mbps</span></div>`;
  const live = (phase) => (r?.phase === phase ? num(r.mbps, 0) : DASH);
  const dl = r ? live('download') : last ? num(last.download_mbps, last.download_mbps < 100 ? 1 : 0) : DASH;
  const ul = r ? live('upload') : last ? num(last.upload_mbps, 1) : DASH;
  // A run is ~2 s of latency probes plus two 10 s transfer phases.
  const progress = r ? Math.min(98, (Date.now() - r.started_ms) / 230) : 0;
  const info = r
    ? t(`speed.phase.${r.phase}`)
    : st.last_error
      ? `<span class="bad">${h(t('speed.error', { e: st.last_error }))}</span>`
      : last
        ? `${h(t('speed.last', { t: dateTime(last.t_ms), c: last.colo ?? DASH }))}<br>${t('speed.latency')} ${num(last.latency_ms, 1)} ms · ${t('speed.jitter')} ${num(last.jitter_ms, 1)} ms · ${h(t('speed.data', { v: num((last.download_bytes + last.upload_bytes) / 1e6, 0) }))}`
        : h(t('speed.never'));
  const html = `<div class="speed-main">${big('dl', dl, t('chart.download'))}${big('ul', ul, t('chart.upload'))}</div>
    <div class="progress"${r ? '' : ' hidden'}><span style="width:${progress.toFixed(0)}%"></span></div>
    <div class="speed-row"><p class="note" style="margin:0">${info}</p>
    <button class="btn" type="button" id="speed-run"${r ? ' disabled' : ''}>${h(r ? t('speed.running') : t('speed.run'))}</button></div>`;
  // Re-rendering every tick would swallow clicks on the button.
  if (box.dataset.html === html) return;
  box.dataset.html = html;
  box.innerHTML = html;
  $('speed-run').onclick = onRun;
}

function bars(dbm) {
  const q = dbm >= -55 ? 4 : dbm >= -67 ? 3 : dbm >= -75 ? 2 : 1;
  return `<span class="bars q${q}"><i></i><i></i><i></i><i></i></span>`;
}

function radioFacts(radios) {
  if (!radios?.length) return [];
  const temps = radios.map((r) => fact(t('router.temp', { band: r.band }), r.temp_c != null ? `${num(r.temp_c, 0)} <small>°C</small>` : DASH));
  const throttled = radios.filter((r) => r.duty_cycle < 100 || r.power_reduction > 0);
  const state = throttled.length
    ? `<span class="warn">${h(t('router.throttle_on'))}</span> <small>${throttled.map((r) => `${h(r.band)} ${r.duty_cycle}%`).join(' · ')}</small>`
    : h(t('router.throttle_off'));
  return [...temps, fact(t('router.throttle'), state)];
}

export function router(view) {
  const box = $('router');
  if (!view) {
    box.innerHTML = `<p class="empty">${h(t('router.disabled'))}</p>`;
    return;
  }
  const r = view.status;
  if (!r) {
    $('router-meta').textContent = view.addr;
    box.innerHTML = `<p class="empty">${h(t('router.offline'))}${view.error ? `<br><small>${h(view.error)}</small>` : ''}</p>`;
    return;
  }
  $('router-meta').textContent = `${r.hardware_version} · ${r.software_version}`;
  const ping = (ms, drop) => `${num(ms, 1)} <small>ms${drop > 0 ? ` · ${pct(drop, 1)}` : ''}</small>`;
  const top = [
    fact(t('router.public'), `${h(r.public_ipv4 || DASH)}<br><small>${h(t('router.ip_age', { d: duration(r.secs_since_ipv4_change) }))}</small>`),
    fact(t('router.wan'), `${h(r.wan_ipv4 || DASH)}<br><small>${h(r.wan_ipv6.find((a) => !a.startsWith('fe80')) ?? '')}</small>`),
    fact(t('router.ping_internet'), ping(r.ping_latency_ms, r.ping_drop_rate)),
    fact(t('router.ping_pop'), ping(r.pop_ping_latency_ms, r.pop_ping_drop_rate)),
    fact(t('router.ping_dish'), ping(r.dish_ping_latency_ms, r.dish_ping_drop_rate)),
    fact(t('router.poe'), r.poe ? `${num(r.poe.power_w, 1)} <small>W · ${num(r.poe.input_v, 1)} V · ${h(label(r.poe.state))}</small>` : DASH),
    fact(t('router.uptime'), duration(r.uptime_s)),
    fact(t('router.devices'), r.clients ? t('router.clients', { n: r.clients.length }) : DASH),
    ...radioFacts(r.radios),
  ].join('');
  let table = `<p class="note">${h(t('router.clients_error'))}</p>`;
  if (r.clients) {
    const maxNow = Math.max(1, ...r.clients.map((c) => c.down_mbps));
    const rows = r.clients
      .map((c) => `<tr>
        <td><b>${h(c.name || c.mac)}</b><div class="sub">${h(c.ip || c.mac)}</div></td>
        <td>${h(c.iface)}${c.channel_width_mhz ? ` · ${c.channel_width_mhz} MHz` : ''}<div class="sub">${c.link_down_mbps ? `${c.link_down_mbps} / ${c.link_up_mbps} Mbps` : ''}</div></td>
        <td>${c.signal_dbm != null ? `${bars(c.signal_dbm)}${num(c.signal_dbm, 0)} dBm` : DASH}<div class="sub">${c.snr_db != null ? `SNR ${num(c.snr_db, 0)} dB` : ''}</div></td>
        <td>↓ ${num(c.down_mbps, 2)} <span class="sub">Mbps</span><span class="mini-bar"><span style="width:${(100 * c.down_mbps) / maxNow}%"></span></span><div class="sub">↑ ${num(c.up_mbps, 2)} Mbps</div></td>
        <td>↓ ${num(c.download_mb, 0)} MB<div class="sub">↑ ${num(c.upload_mb, 0)} MB</div></td>
        <td>${c.connected_s ? duration(c.connected_s) : DASH}</td>
      </tr>`)
      .join('');
    table = `<div class="table-wrap"><table>
      <thead><tr><th>${t('router.col.device')}</th><th>${t('router.col.link')}</th><th>${t('router.col.signal')}</th><th>${t('router.col.now')}</th><th>${t('router.col.total')}</th><th>${t('router.col.time')}</th></tr></thead>
      <tbody>${rows}</tbody></table></div>`;
  }
  box.innerHTML = `<dl class="facts router-top">${top}</dl>${table}`;
}

export function system(s) {
  if (!s) {
    $('system').innerHTML = '';
    return;
  }
  const row = (k, v) => `<div><dt>${h(k)}</dt><dd>${v}</dd></div>`;
  const ready = s.ready_states.map(([k, on]) => `<span class="chip${on ? ' on' : ''}">${h(k.toUpperCase())}</span>`).join('');
  const upd = s.software_update;
  const rows = [
    row(t('sys.hardware'), h(s.hardware_version)),
    row(t('sys.software'), h(s.software_version)),
    row(t('sys.id'), `<small>${h(s.id)}</small>`),
    row(t('sys.country'), `${h(s.country_code)} <small>· UTC${s.utc_offset_s >= 0 ? '+' : '−'}${Math.abs(s.utc_offset_s / 3600)}</small>`),
    row(t('sys.service'), `${h(label(s.class_of_service))} <small>· ${h(label(s.mobility_class))}</small>`),
    row(t('sys.account'), h(label(s.disablement_code))),
    row(t('sys.restriction'), `↓ ${h(label(s.dl_restriction))} · ↑ ${h(label(s.ul_restriction))}`),
    row(t('sys.gps'), s.gps_valid ? h(t('sys.gps_sats', { n: s.gps_sats })) : `<span class="warn">${h(t('sys.gps_invalid'))}</span>`),
    row(t('sys.eth'), s.eth_speed_mbps ? `${s.eth_speed_mbps} Mbps` : DASH),
    row(t('sys.update'), `${h(label(upd.state))}${upd.requires_reboot ? ` <small>· ${h(label('REBOOT_REQUIRED'))}</small>` : ''}`),
    row(t('sys.ready'), `<span class="chips">${ready}</span>`),
  ];
  if (s.config) {
    rows.push(row(t('sys.snow'), h(label(s.config.snow_melt_mode))));
    rows.push(row(t('sys.power_save'), s.config.power_save_mode ? `${t('sys.on')} <small>· ${s.config.power_save_start_minutes} min, ${s.config.power_save_duration_minutes} min</small>` : t('sys.off')));
    rows.push(row(t('sys.reboot_hour'), `${String(s.config.swupdate_reboot_hour).padStart(2, '0')}:00`));
  }
  if (s.battery) {
    const b = s.battery;
    rows.push(row(t('sys.battery'), `${b.state_of_charge}% <small>· ${num(b.power_w, 1)} W · ${num(b.temperature_c, 0)} °C</small>`));
  }
  rows.push(row(t('sys.routers'), s.connected_routers.length ? `<small>${s.connected_routers.map(h).join('<br>')}</small>` : t('sys.none')));
  $('system').innerHTML = rows.join('');
}

export function signalHint(s) {
  return s.snr_above_noise_floor ? t('kpi.signal_ok') : t('kpi.signal_low');
}

export function rateKpi(name, bps, stale) {
  const r = rate(bps);
  return setKpi(name, r.value, r.unit, null, stale);
}
