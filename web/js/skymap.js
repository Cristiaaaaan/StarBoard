// Obstruction map renderer. The dish map is an azimuthal projection centred
// on the zenith: row 0 is north, columns grow eastward, and the radius is
// proportional to the angle from zenith up to `max_theta_deg`.

import { css, alpha } from './charts.js';

function rgb(color) {
  if (color.startsWith('#')) {
    const n = parseInt(color.slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }
  const m = color.match(/[\d.]+/g) ?? [0, 0, 0];
  return m.slice(0, 3).map(Number);
}

let cached = { map: null, image: null, theme: '' };

function mapImage(map, clear, obstructed) {
  const theme = clear + obstructed;
  if (cached.map === map && cached.theme === theme) return cached.image;
  const img = new ImageData(map.cols, map.rows);
  const c = rgb(clear);
  const o = rgb(obstructed);
  for (let i = 0; i < map.snr.length; i++) {
    const v = map.snr[i];
    if (v < 0) continue;
    const k = Math.min(1, Math.max(0, v));
    img.data[i * 4] = o[0] + (c[0] - o[0]) * k;
    img.data[i * 4 + 1] = o[1] + (c[1] - o[1]) * k;
    img.data[i * 4 + 2] = o[2] + (c[2] - o[2]) * k;
    img.data[i * 4 + 3] = 255 * (0.55 + 0.45 * (1 - k) ** 0.5);
  }
  const canvas = document.createElement('canvas');
  canvas.width = map.cols;
  canvas.height = map.rows;
  canvas.getContext('2d').putImageData(img, 0, 0);
  cached = { map, image: canvas, theme };
  return canvas;
}

/** align = { azimuth_deg, elevation_deg, desired_azimuth_deg, desired_elevation_deg } */
export function drawSky(canvas, map, align) {
  const ctx = canvas.getContext('2d');
  const size = canvas.width;
  const c = size / 2;
  const R = size / 2 - 34;
  const maxTheta = map?.max_theta_deg || 80;
  const colors = {
    text: css('--muted'),
    faint: css('--faint'),
    grid: css('--grid'),
    none: css('--sky-none'),
    clear: css('--sky-clear'),
    bad: css('--bad'),
    fg: css('--text'),
    warn: css('--warn'),
  };
  const toXY = (az, el) => {
    const r = ((90 - el) / maxTheta) * R;
    const a = (az * Math.PI) / 180;
    return [c + r * Math.sin(a), c - r * Math.cos(a)];
  };

  ctx.clearRect(0, 0, size, size);

  ctx.save();
  ctx.beginPath();
  ctx.arc(c, c, R, 0, Math.PI * 2);
  ctx.fillStyle = colors.none;
  ctx.fill();
  ctx.clip();
  if (map) {
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(mapImage(map, colors.clear, colors.bad), c - R, c - R, R * 2, R * 2);
  }
  ctx.restore();

  // Elevation rings (30°, 60°) and the horizon limit, plus 30° spokes.
  ctx.lineWidth = 1.5;
  ctx.strokeStyle = colors.grid;
  for (const el of [30, 60]) {
    ctx.beginPath();
    ctx.arc(c, c, ((90 - el) / maxTheta) * R, 0, Math.PI * 2);
    ctx.stroke();
  }
  for (let a = 0; a < 360; a += 30) {
    const [x, y] = toXY(a, 90 - maxTheta);
    ctx.beginPath();
    ctx.moveTo(c, c);
    ctx.lineTo(x, y);
    ctx.stroke();
  }
  ctx.strokeStyle = alpha(colors.faint, 1);
  ctx.beginPath();
  ctx.arc(c, c, R, 0, Math.PI * 2);
  ctx.stroke();

  ctx.font = `600 26px ${css('--font')}`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = colors.text;
  for (const [txt, az] of [['N', 0], ['E', 90], ['S', 180], ['W', 270]]) {
    const r = R + 19;
    const a = (az * Math.PI) / 180;
    ctx.fillText(txt, c + r * Math.sin(a), c - r * Math.cos(a));
  }
  ctx.font = `500 15px ${css('--font')}`;
  ctx.fillStyle = colors.faint;
  for (const el of [30, 60]) {
    const r = ((90 - el) / maxTheta) * R;
    ctx.fillText(`${el}°`, c + r * Math.sin(Math.PI / 4) + 14, c - r * Math.cos(Math.PI / 4) + 2);
  }

  if (!align) return;
  if (align.desired_elevation_deg > 0) {
    const [x, y] = toXY(align.desired_azimuth_deg, align.desired_elevation_deg);
    ctx.setLineDash([5, 4]);
    ctx.lineWidth = 2.5;
    ctx.strokeStyle = colors.warn;
    ctx.beginPath();
    ctx.arc(x, y, 17, 0, Math.PI * 2);
    ctx.stroke();
    ctx.setLineDash([]);
  }
  if (align.elevation_deg > 0) {
    const [x, y] = toXY(align.azimuth_deg, align.elevation_deg);
    ctx.fillStyle = alpha(colors.fg, 0.18);
    ctx.beginPath();
    ctx.arc(x, y, 20, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = colors.fg;
    ctx.beginPath();
    ctx.arc(x, y, 8, 0, Math.PI * 2);
    ctx.fill();
  }
}
