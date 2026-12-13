import { escapeHtml, formatRupiah } from './format.js';

const PALETTE = [
  '#10b981',
  '#38bdf8',
  '#f59e0b',
  '#a78bfa',
  '#f43f5e',
  '#14b8a6',
  '#fb7185',
  '#60a5fa',
];

function toNum(decStr) {
  const n = Number(decStr);
  return Number.isFinite(n) ? n : 0;
}

/**
 * Grafik batang grup SVG responsif: Tren Pemasukan vs Pengeluaran 6 bulan terakhir.
 */
export function renderTrendChart(container, points) {
  if (!container) return;
  if (!points || points.length === 0) {
    container.innerHTML = '<div class="empty-state">Belum ada data transaksi untuk grafik tren.</div>';
    return;
  }

  const width = 560;
  const height = 220;
  const padL = 16;
  const padR = 16;
  const padT = 18;
  const padB = 34;
  const plotW = width - padL - padR;
  const plotH = height - padT - padB;

  const maxVal = Math.max(
    1,
    ...points.flatMap((p) => [toNum(p.income), toNum(p.expense)])
  );

  const slotW = plotW / points.length;
  const barW = Math.min(24, slotW * 0.28);
  const gap = 5;

  const gridLines = [0.25, 0.5, 0.75, 1]
    .map((ratio) => {
      const y = padT + plotH * (1 - ratio);
      return `<line x1="${padL}" y1="${y.toFixed(1)}" x2="${width - padR}" y2="${y.toFixed(1)}" stroke="var(--border)" stroke-dasharray="3 4" />`;
    })
    .join('');

  const bars = points
    .map((p, idx) => {
      const cx = padL + slotW * idx + slotW / 2;
      const incVal = toNum(p.income);
      const expVal = toNum(p.expense);
      const incH = (incVal / maxVal) * plotH;
      const expH = (expVal / maxVal) * plotH;
      const incY = padT + plotH - incH;
      const expY = padT + plotH - expH;

      return `
        <g>
          <rect x="${(cx - barW - gap / 2).toFixed(1)}" y="${incY.toFixed(1)}" width="${barW.toFixed(1)}" height="${Math.max(incH, 2).toFixed(1)}" rx="4" fill="#10b981">
            <title>${escapeHtml(p.label)} • Pemasukan: ${escapeHtml(formatRupiah(p.income))}</title>
          </rect>
          <rect x="${(cx + gap / 2).toFixed(1)}" y="${expY.toFixed(1)}" width="${barW.toFixed(1)}" height="${Math.max(expH, 2).toFixed(1)}" rx="4" fill="#f43f5e">
            <title>${escapeHtml(p.label)} • Pengeluaran: ${escapeHtml(formatRupiah(p.expense))}</title>
          </rect>
          <text x="${cx.toFixed(1)}" y="${height - 10}" text-anchor="middle" fill="var(--text-muted)" font-size="11">${escapeHtml(p.label)}</text>
        </g>
      `;
    })
    .join('');

  container.innerHTML = `
    <svg viewBox="0 0 ${width} ${height}" width="100%" height="220" role="img" aria-label="Grafik tren pemasukan dan pengeluaran">
      ${gridLines}
      <line x1="${padL}" y1="${padT + plotH}" x2="${width - padR}" y2="${padT + plotH}" stroke="var(--border)" />
      ${bars}
    </svg>
    <div class="chart-legend">
      <span class="legend-item"><span class="legend-dot" style="background:#10b981"></span>Pemasukan</span>
      <span class="legend-item"><span class="legend-dot" style="background:#f43f5e"></span>Pengeluaran</span>
    </div>
  `;
}

/**
 * Grafik donat SVG proporsi pengeluaran per kategori.
 */
export function renderCategoryDonut(container, items, totalExpense) {
  if (!container) return;
  if (!items || items.length === 0) {
    container.innerHTML = '<div class="empty-state">Belum ada pengeluaran pada bulan ini.</div>';
    return;
  }

  const total = Math.max(1, items.reduce((acc, it) => acc + toNum(it.total), 0));
  const r = 64;
  const cx = 86;
  const cy = 86;
  const circumference = 2 * Math.PI * r;

  let offset = 0;
  const slices = items
    .map((it, idx) => {
      const val = toNum(it.total);
      const frac = val / total;
      const segLen = frac * circumference;
      const color = PALETTE[idx % PALETTE.length];
      const circle = `
        <circle
          cx="${cx}" cy="${cy}" r="${r}"
          fill="transparent"
          stroke="${color}"
          stroke-width="24"
          stroke-dasharray="${segLen.toFixed(2)} ${(circumference - segLen).toFixed(2)}"
          stroke-dashoffset="${(-offset).toFixed(2)}"
          transform="rotate(-90 ${cx} ${cy})"
        >
          <title>${escapeHtml(it.category)}: ${escapeHtml(formatRupiah(it.total))} (${escapeHtml(it.percent)}%)</title>
        </circle>
      `;
      offset += segLen;
      return circle;
    })
    .join('');

  const legend = items
    .slice(0, 6)
    .map((it, idx) => {
      const color = PALETTE[idx % PALETTE.length];
      return `
        <div class="legend-item" style="justify-content:space-between;width:100%">
          <span style="display:inline-flex;align-items:center;gap:7px">
            <span class="legend-dot" style="background:${color}"></span>
            <span>${escapeHtml(it.category)}</span>
          </span>
          <strong class="money" style="color:var(--text)">${escapeHtml(it.percent)}% • ${escapeHtml(formatRupiah(it.total))}</strong>
        </div>
      `;
    })
    .join('');

  container.innerHTML = `
    <div style="display:flex;align-items:center;gap:18px;flex-wrap:wrap;justify-content:center">
      <svg viewBox="0 0 172 172" width="172" height="172" role="img" aria-label="Proporsi pengeluaran per kategori">
        ${slices}
        <text x="${cx}" y="${cy - 4}" text-anchor="middle" fill="var(--text-muted)" font-size="10">Total Keluar</text>
        <text x="${cx}" y="${cy + 14}" text-anchor="middle" fill="var(--text)" font-size="11.5" font-weight="700">${escapeHtml(formatRupiah(totalExpense))}</text>
      </svg>
      <div class="chart-legend" style="flex:1;min-width:190px;flex-direction:column;gap:8px;margin-top:0">
        ${legend}
      </div>
    </div>
  `;
}
