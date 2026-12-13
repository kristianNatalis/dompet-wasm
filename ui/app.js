import init, { FinanceApp } from './pkg/dompet_wasm.js';
import {
  DEFAULT_CATEGORIES,
  FREQUENCY_LABELS,
  TX_TYPE_LABELS,
  WALLET_TYPE_LABELS,
  escapeHtml,
  formatDateID,
  formatMonthLabel,
  formatRupiah,
  shiftMonthStr,
} from './format.js';
import { renderCategoryDonut, renderTrendChart } from './charts.js';

const THEME_KEY = 'dompet_wasm_theme_v1';

const TAB_TITLES = {
  ringkasan: 'Ringkasan Keuangan',
  transaksi: 'Transaksi & Multi-Dompet',
  anggaran: 'Anggaran Bulanan (YNAB)',
  tagihan: 'Tagihan Rutin & Utang-Piutang',
  tabungan: 'Target Tabungan',
  backup: 'Backup, Restore & Ekspor Excel',
};

let engine = null;
let activeTab = 'ringkasan';
let activeMonth = '';
let todayStr = '';
let txFilters = {
  start_date: '',
  end_date: '',
  tx_type: '',
  category: '',
  wallet_id: '',
  search: '',
};

// ---------------------------------------------------------------------------
// Utilitas UI (Toast, Modal, Tema, Unduhan File)
// ---------------------------------------------------------------------------

function showToast(message, isError = false) {
  const container = document.getElementById('toast-container');
  const el = document.createElement('div');
  el.className = `toast${isError ? ' error' : ''}`;
  el.textContent = message;
  container.appendChild(el);
  setTimeout(() => el.remove(), 4200);
}

function errMsg(err) {
  if (!err) return 'Terjadi kesalahan tidak dikenal';
  if (typeof err === 'string') return err;
  if (err.message) return err.message;
  return String(err);
}

function openModal(title, htmlContent, onMount) {
  const backdrop = document.getElementById('modal-backdrop');
  const titleEl = document.getElementById('modal-title');
  const bodyEl = document.getElementById('modal-body');
  titleEl.textContent = title;
  bodyEl.innerHTML = htmlContent;
  backdrop.classList.remove('hidden');
  if (typeof onMount === 'function') {
    onMount(bodyEl);
  }
}

function closeModal() {
  document.getElementById('modal-backdrop').classList.add('hidden');
  document.getElementById('modal-body').innerHTML = '';
}

function downloadBlob(bytesOrString, mimeType, filename) {
  const blob = new Blob([bytesOrString], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function initTheme() {
  const saved = localStorage.getItem(THEME_KEY) || 'dark';
  applyTheme(saved);
}

function applyTheme(theme) {
  document.documentElement.setAttribute('data-theme', theme);
  localStorage.setItem(THEME_KEY, theme);
  const btn = document.getElementById('btn-theme-toggle');
  if (btn) {
    btn.textContent = theme === 'dark' ? 'Mode Terang' : 'Mode Gelap';
  }
}

function setActiveTab(tab) {
  activeTab = tab;
  document.getElementById('page-title').textContent = TAB_TITLES[tab] || 'DompetWASM';
  document.querySelectorAll('.nav-item, .mobile-nav-item').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.tab === tab);
  });
  document.querySelectorAll('.tab-panel').forEach((panel) => {
    panel.classList.toggle('active', panel.id === `tab-${tab}`);
  });
  renderAll();
}

function renderMonthLabel() {
  document.getElementById('active-month-label').textContent = formatMonthLabel(activeMonth);
}

function walletOptionsHtml(wallets, selectedId = '', includeEmptyLabel = null) {
  const items = [];
  if (includeEmptyLabel !== null) {
    items.push(`<option value="">${escapeHtml(includeEmptyLabel)}</option>`);
  }
  for (const w of wallets) {
    const sel = w.id === selectedId ? 'selected' : '';
    items.push(
      `<option value="${escapeHtml(w.id)}" ${sel}>${escapeHtml(w.name)} (${escapeHtml(formatRupiah(w.balance))})</option>`
    );
  }
  return items.join('');
}

function categoryDatalistHtml(extraCategories = []) {
  const merged = Array.from(new Set([...DEFAULT_CATEGORIES, ...extraCategories]));
  return `<datalist id="cat-datalist">${merged
    .map((c) => `<option value="${escapeHtml(c)}"></option>`)
    .join('')}</datalist>`;
}

// ---------------------------------------------------------------------------
// Render Tab: Ringkasan
// ---------------------------------------------------------------------------

function renderRingkasan(state) {
  const panel = document.getElementById('tab-ringkasan');
  const dash = engine.get_dashboard(activeMonth);
  const budgets = engine.get_budget_report(activeMonth);
  const walletMap = new Map(state.wallets.map((w) => [w.id, w]));

  const isEmpty = state.wallets.length === 0 && state.transactions.length === 0;
  const welcomeBanner = isEmpty
    ? `
      <div class="card" style="border-style:dashed;margin-bottom:16px">
        <div class="card-header">
          <div>
            <h3 style="margin:0 0 4px">Selamat Datang di DompetWASM</h3>
            <div class="kpi-sub">Semua perhitungan memakai <code>rust_decimal</code> di WebAssembly dan tersimpan otomatis di browser Anda.</div>
          </div>
          <div class="row-actions">
            <button class="btn btn-primary" data-action="load-sample">Muat Data Contoh</button>
            <button class="btn btn-secondary" data-action="open-wallet-modal">+ Tambah Dompet</button>
          </div>
        </div>
      </div>
    `
    : '';

  const unpaidBills = state.recurring_bills.filter(
    (b) => b.active && b.last_paid_month !== activeMonth
  );

  const billsHtml =
    unpaidBills.length === 0
      ? '<div class="empty-state" style="padding:18px">Semua tagihan aktif bulan ini sudah lunas.</div>'
      : unpaidBills
          .slice(0, 5)
          .map((b) => {
            const w = walletMap.get(b.wallet_id);
            return `
              <div style="display:flex;justify-content:space-between;align-items:center;gap:12px;padding:10px 0;border-bottom:1px solid var(--border)">
                <div>
                  <div style="font-weight:600">${escapeHtml(b.name)}</div>
                  <div class="kpi-sub">Jatuh tempo ${escapeHtml(formatDateID(b.next_due_date))} • ${escapeHtml(w ? w.name : '-')}</div>
                </div>
                <div style="display:flex;align-items:center;gap:10px">
                  <strong class="money">${escapeHtml(formatRupiah(b.amount))}</strong>
                  <button class="btn btn-primary btn-sm" data-action="pay-bill" data-id="${escapeHtml(b.id)}">Bayar Sekarang</button>
                </div>
              </div>
            `;
          })
          .join('');

  const budgetMiniHtml =
    budgets.length === 0
      ? '<div class="empty-state" style="padding:18px">Belum ada anggaran untuk bulan ini.</div>'
      : budgets
          .slice(0, 5)
          .map((item) => {
            const pct = Math.min(100, Math.max(0, Number(item.percent_used) || 0));
            const cls =
              item.status === 'overspent'
                ? 'danger'
                : item.status === 'near_limit'
                  ? 'warn'
                  : 'safe';
            const badgeText =
              item.status === 'overspent'
                ? 'Overspent'
                : item.status === 'near_limit'
                  ? 'Hampir Habis'
                  : 'Aman';
            return `
              <div style="padding:9px 0;border-bottom:1px solid var(--border)">
                <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:5px;gap:8px">
                  <span style="font-weight:600">${escapeHtml(item.budget.category)}</span>
                  <span class="badge badge-${cls}">${badgeText} (${escapeHtml(item.percent_used)}%)</span>
                </div>
                <div class="progress-track"><div class="progress-fill progress-${cls}" style="width:${pct}%"></div></div>
                <div style="display:flex;justify-content:space-between;font-size:0.78rem;color:var(--text-muted);margin-top:4px">
                  <span class="money">Terpakai ${escapeHtml(formatRupiah(item.spent))} / ${escapeHtml(formatRupiah(item.effective_limit))}</span>
                  <span class="money">Batas harian: ${escapeHtml(formatRupiah(item.daily_limit))}</span>
                </div>
              </div>
            `;
          })
          .join('');

  const safeClass = Number(dash.safe_to_spend) < 0 ? 'text-expense' : 'text-income';
  const netClass = Number(dash.net_worth) < 0 ? 'text-expense' : '';

  panel.innerHTML = `
    ${welcomeBanner}
    <div class="stack-lg">
      <div class="grid grid-2">
        <div class="card card-hero">
          <div class="kpi-label">Safe-to-Spend (Aman Dibelanjakan)</div>
          <div class="kpi-value lg money ${safeClass}">${escapeHtml(formatRupiah(dash.safe_to_spend))}</div>
          <div class="kpi-sub">
            Batas aman harian: <strong class="money">${escapeHtml(formatRupiah(dash.daily_safe_spend))}/hari</strong>
            (${dash.days_remaining} hari tersisa)
          </div>
          <div class="formula-list">
            <div class="formula-row"><span>Total Saldo Likuid</span><strong class="money">${escapeHtml(formatRupiah(dash.total_liquid_balance))}</strong></div>
            <div class="formula-row"><span>− Tagihan Belum Dibayar</span><strong class="money">${escapeHtml(formatRupiah(dash.unpaid_bills_total))}</strong></div>
            <div class="formula-row"><span>− Sisa Budget Wajib</span><strong class="money">${escapeHtml(formatRupiah(dash.remaining_mandatory_budget))}</strong></div>
            <div class="formula-row"><span>− Target Tabungan Bulan Ini</span><strong class="money">${escapeHtml(formatRupiah(dash.remaining_monthly_savings_target))}</strong></div>
          </div>
        </div>

        <div class="card">
          <div class="kpi-label">Net Worth (Kekayaan Bersih)</div>
          <div class="kpi-value lg money ${netClass}">${escapeHtml(formatRupiah(dash.net_worth))}</div>
          <div class="kpi-sub">Aset Dompet + Piutang dikurangi total Utang aktif</div>
          <div class="formula-list">
            <div class="formula-row"><span>Saldo Semua Dompet</span><strong class="money">${escapeHtml(formatRupiah(dash.total_wallet_assets))}</strong></div>
            <div class="formula-row"><span>Piutang Belum Lunas</span><strong class="money text-income">${escapeHtml(formatRupiah(dash.total_receivables))}</strong></div>
            <div class="formula-row"><span>Total Aset</span><strong class="money">${escapeHtml(formatRupiah(dash.total_assets))}</strong></div>
            <div class="formula-row"><span>Total Liabilitas (Utang)</span><strong class="money text-expense">${escapeHtml(formatRupiah(dash.total_liabilities))}</strong></div>
          </div>
        </div>
      </div>

      <div class="grid grid-3">
        <div class="card">
          <div class="kpi-label">Pemasukan (${escapeHtml(formatMonthLabel(activeMonth))})</div>
          <div class="kpi-value money text-income">${escapeHtml(formatRupiah(dash.monthly_income))}</div>
          <div class="kpi-sub">Akumulasi pemasukan bulan terpilih</div>
        </div>
        <div class="card">
          <div class="kpi-label">Pengeluaran (${escapeHtml(formatMonthLabel(activeMonth))})</div>
          <div class="kpi-value money text-expense">${escapeHtml(formatRupiah(dash.monthly_expense))}</div>
          <div class="kpi-sub">Tidak termasuk transfer antar dompet</div>
        </div>
        <div class="card">
          <div class="kpi-label">Arus Kas Bersih</div>
          <div class="kpi-value money ${Number(dash.monthly_net_cashflow) >= 0 ? 'text-income' : 'text-expense'}">${escapeHtml(formatRupiah(dash.monthly_net_cashflow))}</div>
          <div class="kpi-sub">Selisih pemasukan dan pengeluaran</div>
        </div>
      </div>

      <div class="grid grid-2">
        <div class="card">
          <div class="card-header">
            <h3 class="card-title">Tren Pemasukan vs Pengeluaran (6 Bulan)</h3>
          </div>
          <div class="chart-box" id="chart-trend"></div>
        </div>
        <div class="card">
          <div class="card-header">
            <h3 class="card-title">Proporsi Pengeluaran per Kategori</h3>
          </div>
          <div class="chart-box" id="chart-donut"></div>
        </div>
      </div>

      <div class="grid grid-2">
        <div class="card">
          <div class="card-header">
            <h3 class="card-title">Tagihan Jatuh Tempo Bulan Ini</h3>
            <button class="btn btn-ghost btn-sm" data-goto-tab="tagihan">Kelola</button>
          </div>
          <div>${billsHtml}</div>
        </div>
        <div class="card">
          <div class="card-header">
            <h3 class="card-title">Status Anggaran Kategori</h3>
            <button class="btn btn-ghost btn-sm" data-goto-tab="anggaran">Detail YNAB</button>
          </div>
          <div>${budgetMiniHtml}</div>
        </div>
      </div>
    </div>
  `;

  renderTrendChart(document.getElementById('chart-trend'), dash.monthly_trend);
  renderCategoryDonut(
    document.getElementById('chart-donut'),
    dash.expense_by_category,
    dash.monthly_expense
  );
}

// ---------------------------------------------------------------------------
// Render Tab: Transaksi & Multi-Dompet
// ---------------------------------------------------------------------------

function renderTransaksi(state) {
  const panel = document.getElementById('tab-transaksi');
  const walletMap = new Map(state.wallets.map((w) => [w.id, w]));

  const filterPayload = {
    start_date: txFilters.start_date || null,
    end_date: txFilters.end_date || null,
    tx_type: txFilters.tx_type || null,
    category: txFilters.category || null,
    wallet_id: txFilters.wallet_id || null,
    search: txFilters.search || null,
  };
  const txs = engine.list_transactions(filterPayload);

  const categories = Array.from(
    new Set([...DEFAULT_CATEGORIES, ...state.transactions.map((t) => t.category)])
  ).sort();

  const walletsHtml =
    state.wallets.length === 0
      ? '<div class="card empty-state" style="grid-column:1/-1">Belum ada dompet. Tambahkan dompet pertama Anda untuk mulai mencatat transaksi.</div>'
      : state.wallets
          .map(
            (w) => `
          <div class="wallet-card" style="border-left-color:${escapeHtml(w.color || '#10b981')}">
            <div style="display:flex;justify-content:space-between;align-items:center;gap:8px">
              <strong>${escapeHtml(w.name)}</strong>
              <span class="badge ${w.is_liquid ? 'badge-safe' : 'badge-muted'}">${w.is_liquid ? 'Likuid' : 'Non-Likuid'}</span>
            </div>
            <div class="kpi-sub">${escapeHtml(WALLET_TYPE_LABELS[w.wallet_type] || w.wallet_type)}</div>
            <div class="money" style="font-size:1.2rem;font-weight:800">${escapeHtml(formatRupiah(w.balance))}</div>
            ${w.note ? `<div class="kpi-sub">${escapeHtml(w.note)}</div>` : ''}
            <div class="wallet-actions">
              <button class="btn btn-ghost btn-sm" data-action="edit-wallet" data-id="${escapeHtml(w.id)}">Ubah</button>
              <button class="btn btn-danger btn-sm" data-action="delete-wallet" data-id="${escapeHtml(w.id)}">Hapus</button>
            </div>
          </div>
        `
          )
          .join('');

  const rowsHtml =
    txs.length === 0
      ? '<tr><td colspan="7" class="empty-state">Tidak ada transaksi yang cocok dengan filter.</td></tr>'
      : txs
          .map((tx) => {
            const fromW = walletMap.get(tx.wallet_id)?.name || '-';
            const toW = tx.to_wallet_id ? walletMap.get(tx.to_wallet_id)?.name || '-' : null;
            const walletDesc = toW ? `${fromW} → ${toW}` : fromW;
            const typeBadge =
              tx.tx_type === 'income'
                ? 'badge-safe'
                : tx.tx_type === 'expense'
                  ? 'badge-danger'
                  : 'badge-info';
            const amtClass =
              tx.tx_type === 'income'
                ? 'text-income'
                : tx.tx_type === 'expense'
                  ? 'text-expense'
                  : 'text-transfer';
            const prefix = tx.tx_type === 'income' ? '+' : tx.tx_type === 'expense' ? '-' : '';
            return `
              <tr>
                <td>${escapeHtml(formatDateID(tx.date))}</td>
                <td><span class="badge ${typeBadge}">${escapeHtml(TX_TYPE_LABELS[tx.tx_type] || tx.tx_type)}</span></td>
                <td><strong>${escapeHtml(tx.category)}</strong></td>
                <td>${escapeHtml(walletDesc)}</td>
                <td>${escapeHtml(tx.note || '-')}</td>
                <td class="num-col money ${amtClass}"><strong>${prefix}${escapeHtml(formatRupiah(tx.amount))}</strong></td>
                <td class="num-col">
                  <div class="row-actions">
                    <button class="btn btn-ghost btn-sm" data-action="edit-tx" data-id="${escapeHtml(tx.id)}">Ubah</button>
                    <button class="btn btn-danger btn-sm" data-action="delete-tx" data-id="${escapeHtml(tx.id)}">Hapus</button>
                  </div>
                </td>
              </tr>
            `;
          })
          .join('');

  panel.innerHTML = `
    <div class="stack-lg">
      <div>
        <div class="card-header">
          <h3 class="card-title">Daftar Dompet &amp; Akun</h3>
          <button class="btn btn-secondary btn-sm" data-action="open-wallet-modal">+ Tambah Dompet</button>
        </div>
        <div class="wallet-strip">${walletsHtml}</div>
      </div>

      <div class="card">
        <div class="card-header">
          <h3 class="card-title">Riwayat Transaksi (${txs.length})</h3>
          <div class="row-actions">
            <button class="btn btn-ghost btn-sm" id="btn-reset-filters">Reset Filter</button>
            <button class="btn btn-primary btn-sm" data-action="open-tx-modal">+ Catat Transaksi</button>
          </div>
        </div>

        <div class="filter-bar">
          <div class="field">
            <label>Dari Tanggal</label>
            <input type="date" id="flt-start" value="${escapeHtml(txFilters.start_date)}" />
          </div>
          <div class="field">
            <label>Sampai Tanggal</label>
            <input type="date" id="flt-end" value="${escapeHtml(txFilters.end_date)}" />
          </div>
          <div class="field">
            <label>Tipe</label>
            <select id="flt-type">
              <option value="">Semua Tipe</option>
              <option value="income" ${txFilters.tx_type === 'income' ? 'selected' : ''}>Pemasukan</option>
              <option value="expense" ${txFilters.tx_type === 'expense' ? 'selected' : ''}>Pengeluaran</option>
              <option value="transfer" ${txFilters.tx_type === 'transfer' ? 'selected' : ''}>Transfer</option>
            </select>
          </div>
          <div class="field">
            <label>Kategori</label>
            <select id="flt-cat">
              <option value="">Semua Kategori</option>
              ${categories
                .map(
                  (c) =>
                    `<option value="${escapeHtml(c)}" ${txFilters.category === c ? 'selected' : ''}>${escapeHtml(c)}</option>`
                )
                .join('')}
            </select>
          </div>
          <div class="field">
            <label>Dompet</label>
            <select id="flt-wallet">
              ${walletOptionsHtml(state.wallets, txFilters.wallet_id, 'Semua Dompet')}
            </select>
          </div>
          <div class="field">
            <label>Cari Catatan</label>
            <input type="search" id="flt-search" placeholder="Cari catatan/kategori..." value="${escapeHtml(txFilters.search)}" />
          </div>
        </div>

        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Tanggal</th>
                <th>Tipe</th>
                <th>Kategori</th>
                <th>Dompet</th>
                <th>Catatan</th>
                <th class="num-col">Nominal</th>
                <th class="num-col">Aksi</th>
              </tr>
            </thead>
            <tbody>${rowsHtml}</tbody>
          </table>
        </div>
      </div>
    </div>
  `;

  const bindFilter = (id, key) => {
    const el = document.getElementById(id);
    if (!el) return;
    const evt = el.tagName === 'INPUT' && el.type === 'search' ? 'input' : 'change';
    el.addEventListener(evt, (e) => {
      txFilters[key] = e.target.value;
      renderTransaksi(engine.get_state());
      if (evt === 'input') {
        const nextEl = document.getElementById(id);
        if (nextEl) {
          nextEl.focus();
          nextEl.setSelectionRange(nextEl.value.length, nextEl.value.length);
        }
      }
    });
  };
  bindFilter('flt-start', 'start_date');
  bindFilter('flt-end', 'end_date');
  bindFilter('flt-type', 'tx_type');
  bindFilter('flt-cat', 'category');
  bindFilter('flt-wallet', 'wallet_id');
  bindFilter('flt-search', 'search');

  document.getElementById('btn-reset-filters')?.addEventListener('click', () => {
    txFilters = { start_date: '', end_date: '', tx_type: '', category: '', wallet_id: '', search: '' };
    renderTransaksi(engine.get_state());
  });
}

// ---------------------------------------------------------------------------
// Render Tab: Anggaran (YNAB)
// ---------------------------------------------------------------------------

function renderAnggaran() {
  const panel = document.getElementById('tab-anggaran');
  const items = engine.get_budget_report(activeMonth);
  const nextMonth = shiftMonthStr(activeMonth, 1);

  const cardsHtml =
    items.length === 0
      ? '<div class="card empty-state">Belum ada anggaran pada bulan ini. Klik "+ Tambah Anggaran" untuk menerapkan Zero-Based Budgeting.</div>'
      : items
          .map((item) => {
            const b = item.budget;
            const pct = Math.min(100, Math.max(0, Number(item.percent_used) || 0));
            const cls =
              item.status === 'overspent'
                ? 'danger'
                : item.status === 'near_limit'
                  ? 'warn'
                  : 'safe';
            const badgeText =
              item.status === 'overspent'
                ? 'Overspent'
                : item.status === 'near_limit'
                  ? 'Hampir Habis'
                  : 'Aman';
            return `
              <div class="card">
                <div class="card-header">
                  <div>
                    <h3 class="card-title">${escapeHtml(b.category)}</h3>
                    <div style="display:flex;gap:6px;flex-wrap:wrap;margin-top:4px">
                      <span class="badge badge-${cls}">${badgeText} (${escapeHtml(item.percent_used)}%)</span>
                      ${b.is_mandatory ? '<span class="badge badge-info">Wajib</span>' : '<span class="badge badge-muted">Opsional</span>'}
                      ${b.rollover_enabled ? `<span class="badge badge-safe">Rollover +${escapeHtml(formatRupiah(b.rollover_amount))}</span>` : ''}
                    </div>
                  </div>
                  <div class="row-actions">
                    <button class="btn btn-ghost btn-sm" data-action="edit-budget" data-id="${escapeHtml(b.id)}">Ubah</button>
                    <button class="btn btn-danger btn-sm" data-action="delete-budget" data-id="${escapeHtml(b.id)}">Hapus</button>
                  </div>
                </div>

                <div class="progress-track" style="margin:10px 0"><div class="progress-fill progress-${cls}" style="width:${pct}%"></div></div>

                <div class="formula-list" style="margin-top:8px">
                  <div class="formula-row"><span>Batas Efektif</span><strong class="money">${escapeHtml(formatRupiah(item.effective_limit))}</strong></div>
                  <div class="formula-row"><span>Realisasi</span><strong class="money">${escapeHtml(formatRupiah(item.spent))}</strong></div>
                  <div class="formula-row"><span>Sisa Anggaran</span><strong class="money ${Number(item.remaining) < 0 ? 'text-expense' : 'text-income'}">${escapeHtml(formatRupiah(item.remaining))}</strong></div>
                  <div class="formula-row"><span>Batas Belanja Harian</span><strong class="money">${escapeHtml(formatRupiah(item.daily_limit))}/hari</strong></div>
                </div>
              </div>
            `;
          })
          .join('');

  panel.innerHTML = `
    <div class="stack-lg">
      <div class="card">
        <div class="card-header" style="margin-bottom:0">
          <div>
            <h3 class="card-title">Anggaran Zero-Based — ${escapeHtml(formatMonthLabel(activeMonth))}</h3>
            <div class="kpi-sub">Otomatis memantau status Aman (&lt;80%), Hampir Habis (≥80%), Overspent (&gt;100%), serta batas belanja harian.</div>
          </div>
          <div class="row-actions">
            <button class="btn btn-secondary" data-action="rollover-budgets" data-next="${escapeHtml(nextMonth)}">
              Salin Rollover ke ${escapeHtml(formatMonthLabel(nextMonth))}
            </button>
            <button class="btn btn-primary" data-action="open-budget-modal">+ Tambah Anggaran</button>
          </div>
        </div>
      </div>
      <div class="grid grid-2">${cardsHtml}</div>
    </div>
  `;
}

// ---------------------------------------------------------------------------
// Render Tab: Tagihan & Utang-Piutang
// ---------------------------------------------------------------------------

function renderTagihan(state) {
  const panel = document.getElementById('tab-tagihan');
  const walletMap = new Map(state.wallets.map((w) => [w.id, w]));

  const billsRows =
    state.recurring_bills.length === 0
      ? '<tr><td colspan="7" class="empty-state">Belum ada tagihan atau langganan berulang.</td></tr>'
      : state.recurring_bills
          .map((b) => {
            const paidThisMonth = b.last_paid_month === activeMonth;
            const wName = walletMap.get(b.wallet_id)?.name || '-';
            return `
              <tr>
                <td><strong>${escapeHtml(b.name)}</strong><div class="kpi-sub">${escapeHtml(b.category)}</div></td>
                <td>${escapeHtml(FREQUENCY_LABELS[b.frequency] || b.frequency)}</td>
                <td>${escapeHtml(formatDateID(b.next_due_date))}</td>
                <td>${escapeHtml(wName)}</td>
                <td class="num-col money"><strong>${escapeHtml(formatRupiah(b.amount))}</strong></td>
                <td><span class="badge ${paidThisMonth ? 'badge-safe' : 'badge-warn'}">${paidThisMonth ? 'Sudah Dibayar' : 'Belum Dibayar'}</span></td>
                <td class="num-col">
                  <div class="row-actions">
                    <button class="btn btn-primary btn-sm" data-action="pay-bill" data-id="${escapeHtml(b.id)}">Bayar Sekarang</button>
                    <button class="btn btn-danger btn-sm" data-action="delete-bill" data-id="${escapeHtml(b.id)}">Hapus</button>
                  </div>
                </td>
              </tr>
            `;
          })
          .join('');

  const debtsHtml =
    state.debts.length === 0
      ? '<div class="card empty-state" style="grid-column:1/-1">Belum ada catatan utang atau piutang.</div>'
      : state.debts
          .map((d) => {
            const isSettled = d.status === 'settled';
            const totalN = Number(d.total_amount) || 1;
            const remN = Number(d.remaining_amount) || 0;
            const paidN = Math.max(0, totalN - remN);
            const pct = Math.min(100, Math.round((paidN / totalN) * 100));
            const dirBadge =
              d.direction === 'payable'
                ? '<span class="badge badge-danger">Utang</span>'
                : '<span class="badge badge-info">Piutang</span>';
            const statusBadge = isSettled
              ? '<span class="badge badge-safe">Lunas</span>'
              : '<span class="badge badge-warn">Belum Lunas</span>';

            const paymentsHtml =
              d.payments && d.payments.length > 0
                ? `<div style="margin-top:10px;padding-top:8px;border-top:1px dashed var(--border);font-size:0.78rem;color:var(--text-muted)">
                    <strong>Riwayat Cicilan (${d.payments.length}):</strong>
                    ${d.payments
                      .slice(-3)
                      .map(
                        (p) =>
                          `<div style="display:flex;justify-content:space-between;margin-top:3px"><span>${escapeHtml(formatDateID(p.date))} • ${escapeHtml(p.note)}</span><span class="money">${escapeHtml(formatRupiah(p.amount))}</span></div>`
                      )
                      .join('')}
                  </div>`
                : '';

            return `
              <div class="card">
                <div class="card-header">
                  <div>
                    <h3 class="card-title">${escapeHtml(d.person_name)}</h3>
                    <div style="display:flex;gap:6px;margin-top:4px">${dirBadge}${statusBadge}</div>
                  </div>
                  <div class="row-actions">
                    ${isSettled ? '' : `<button class="btn btn-primary btn-sm" data-action="pay-debt" data-id="${escapeHtml(d.id)}">Catat Cicilan</button>`}
                    <button class="btn btn-danger btn-sm" data-action="delete-debt" data-id="${escapeHtml(d.id)}">Hapus</button>
                  </div>
                </div>
                <div class="progress-track" style="margin:8px 0"><div class="progress-fill progress-${isSettled ? 'safe' : 'info'}" style="width:${pct}%"></div></div>
                <div class="formula-list" style="margin-top:6px">
                  <div class="formula-row"><span>Total</span><strong class="money">${escapeHtml(formatRupiah(d.total_amount))}</strong></div>
                  <div class="formula-row"><span>Sisa</span><strong class="money ${isSettled ? 'text-income' : 'text-warning'}">${escapeHtml(formatRupiah(d.remaining_amount))}</strong></div>
                </div>
                ${d.due_date ? `<div class="kpi-sub" style="margin-top:6px">Jatuh tempo: ${escapeHtml(formatDateID(d.due_date))}</div>` : ''}
                ${d.note ? `<div class="kpi-sub">${escapeHtml(d.note)}</div>` : ''}
                ${paymentsHtml}
              </div>
            `;
          })
          .join('');

  panel.innerHTML = `
    <div class="stack-lg">
      <div class="card">
        <div class="card-header">
          <div>
            <h3 class="card-title">Tagihan &amp; Langganan Berulang</h3>
            <div class="kpi-sub">Klik "Bayar Sekarang" untuk mencatat transaksi pengeluaran dan memajukan jadwal jatuh tempo otomatis.</div>
          </div>
          <button class="btn btn-primary btn-sm" data-action="open-bill-modal">+ Tambah Tagihan</button>
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Tagihan</th>
                <th>Frekuensi</th>
                <th>Jatuh Tempo</th>
                <th>Dompet</th>
                <th class="num-col">Nominal</th>
                <th>Status</th>
                <th class="num-col">Aksi</th>
              </tr>
            </thead>
            <tbody>${billsRows}</tbody>
          </table>
        </div>
      </div>

      <div>
        <div class="card-header">
          <h3 class="card-title">Pencatatan Utang &amp; Piutang</h3>
          <button class="btn btn-primary btn-sm" data-action="open-debt-modal">+ Catat Utang/Piutang</button>
        </div>
        <div class="grid grid-2">${debtsHtml}</div>
      </div>
    </div>
  `;
}

// ---------------------------------------------------------------------------
// Render Tab: Target Tabungan
// ---------------------------------------------------------------------------

function renderTabungan(state) {
  const panel = document.getElementById('tab-tabungan');
  const walletMap = new Map(state.wallets.map((w) => [w.id, w]));

  const goalsHtml =
    state.savings_goals.length === 0
      ? '<div class="card empty-state" style="grid-column:1/-1">Belum ada target tabungan. Buat goal bucket untuk dana darurat, liburan, atau pembelian besar.</div>'
      : state.savings_goals
          .map((g) => {
            const targetN = Number(g.target_amount) || 1;
            const curN = Number(g.current_amount) || 0;
            const pct = Math.min(100, Math.round((curN / targetN) * 100));
            const linkedW = g.wallet_id ? walletMap.get(g.wallet_id)?.name : null;
            const contribMonth =
              g.last_contribution_month === activeMonth ? g.contributed_this_month : '0';

            return `
              <div class="card">
                <div class="card-header">
                  <div>
                    <h3 class="card-title">${escapeHtml(g.name)}</h3>
                    <div class="kpi-sub">
                      ${linkedW ? `Dompet tujuan: ${escapeHtml(linkedW)}` : 'Tanpa dompet khusus'}
                      ${g.deadline ? ` • Tenggat: ${escapeHtml(formatDateID(g.deadline))}` : ''}
                    </div>
                  </div>
                  <div class="row-actions">
                    <button class="btn btn-primary btn-sm" data-action="allocate-goal" data-id="${escapeHtml(g.id)}">Alokasi Dana</button>
                    <button class="btn btn-danger btn-sm" data-action="delete-goal" data-id="${escapeHtml(g.id)}">Hapus</button>
                  </div>
                </div>
                <div class="progress-track" style="margin:10px 0"><div class="progress-fill progress-safe" style="width:${pct}%"></div></div>
                <div class="formula-list" style="margin-top:6px">
                  <div class="formula-row"><span>Terkumpul (${pct}%)</span><strong class="money text-income">${escapeHtml(formatRupiah(g.current_amount))}</strong></div>
                  <div class="formula-row"><span>Target Total</span><strong class="money">${escapeHtml(formatRupiah(g.target_amount))}</strong></div>
                  <div class="formula-row"><span>Target Bulanan</span><strong class="money">${escapeHtml(formatRupiah(g.monthly_target))}</strong></div>
                  <div class="formula-row"><span>Teralokasi Bulan Ini</span><strong class="money">${escapeHtml(formatRupiah(contribMonth))}</strong></div>
                </div>
                ${g.note ? `<div class="kpi-sub" style="margin-top:8px">${escapeHtml(g.note)}</div>` : ''}
              </div>
            `;
          })
          .join('');

  panel.innerHTML = `
    <div class="stack-lg">
      <div class="card-header">
        <div>
          <h3 class="card-title">Target Tabungan (Goal Buckets)</h3>
          <div class="kpi-sub">Target bulanan yang belum tercapai otomatis diperhitungkan dalam kalkulasi Safe-to-Spend.</div>
        </div>
        <button class="btn btn-primary btn-sm" data-action="open-goal-modal">+ Buat Target Tabungan</button>
      </div>
      <div class="grid grid-2">${goalsHtml}</div>
    </div>
  `;
}

// ---------------------------------------------------------------------------
// Render Tab: Backup, Restore & Ekspor Excel
// ---------------------------------------------------------------------------

function renderBackup(state) {
  const panel = document.getElementById('tab-backup');
  panel.innerHTML = `
    <div class="grid grid-2">
      <div class="card">
        <h3 class="card-title">Ekspor Laporan Microsoft Excel (.xlsx)</h3>
        <p class="kpi-sub">Dibuat langsung di memori browser oleh crate Rust <code>rust_xlsxwriter</code> tanpa server. Berisi 4 sheet terformat Rupiah: <strong>Ringkasan</strong>, <strong>Riwayat Transaksi</strong>, <strong>Anggaran &amp; Target</strong>, dan <strong>Utang &amp; Tagihan</strong>.</p>
        <div style="margin-top:14px">
          <button class="btn btn-primary" id="btn-export-xlsx">Unduh Laporan Excel (${escapeHtml(activeMonth)}.xlsx)</button>
        </div>
      </div>

      <div class="card">
        <h3 class="card-title">Ekspor Cadangan Lengkap (JSON)</h3>
        <p class="kpi-sub">Unduh seluruh data (${state.wallets.length} dompet, ${state.transactions.length} transaksi, ${state.budgets.length} anggaran, ${state.recurring_bills.length} tagihan, ${state.debts.length} utang/piutang, ${state.savings_goals.length} target) dalam satu file <code>.json</code>.</p>
        <div style="margin-top:14px">
          <button class="btn btn-secondary" id="btn-export-json">Ekspor Cadangan (Backup JSON)</button>
        </div>
      </div>

      <div class="card">
        <h3 class="card-title">Impor Cadangan (Restore JSON)</h3>
        <p class="kpi-sub">Pulihkan data dari file cadangan <code>.json</code> dengan validasi skema otomatis.</p>
        <div class="form-grid" style="margin-top:10px">
          <div class="field">
            <label>Pilih File Cadangan (.json)</label>
            <input type="file" id="restore-file" accept=".json,application/json" />
          </div>
          <div class="field">
            <label>Mode Pemulihan</label>
            <select id="restore-mode">
              <option value="overwrite">Timpa Data (Ganti seluruh data saat ini)</option>
              <option value="merge">Gabungkan (Tambahkan data yang belum ada)</option>
            </select>
          </div>
          <div>
            <button class="btn btn-primary" id="btn-import-json" type="button">Impor Cadangan (Restore)</button>
          </div>
        </div>
      </div>

      <div class="card">
        <h3 class="card-title">Pengaturan Demo &amp; Reset</h3>
        <p class="kpi-sub">Uji seluruh fitur dengan data simulasi Indonesia atau bersihkan penyimpanan lokal browser sepenuhnya.</p>
        <div class="row-actions" style="margin-top:14px;flex-wrap:wrap">
          <button class="btn btn-secondary" data-action="load-sample">Muat Data Contoh</button>
          <button class="btn btn-danger" id="btn-reset-all">Reset Semua Data</button>
        </div>
      </div>
    </div>
  `;

  document.getElementById('btn-export-xlsx')?.addEventListener('click', () => {
    try {
      const bytes = engine.export_excel(activeMonth);
      const filename = engine.get_excel_filename(activeMonth);
      downloadBlob(
        bytes,
        'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
        filename
      );
      showToast(`Laporan Excel "${filename}" berhasil diunduh.`);
    } catch (err) {
      showToast(errMsg(err), true);
    }
  });

  document.getElementById('btn-export-json')?.addEventListener('click', () => {
    try {
      const jsonStr = engine.export_backup_json();
      const filename = engine.get_backup_filename();
      downloadBlob(jsonStr, 'application/json;charset=utf-8', filename);
      showToast(`Cadangan "${filename}" berhasil diunduh.`);
    } catch (err) {
      showToast(errMsg(err), true);
    }
  });

  document.getElementById('btn-import-json')?.addEventListener('click', async () => {
    const fileInput = document.getElementById('restore-file');
    const mode = document.getElementById('restore-mode').value;
    const file = fileInput?.files?.[0];
    if (!file) {
      showToast('Pilih file cadangan .json terlebih dahulu.', true);
      return;
    }
    try {
      const text = await file.text();
      const summary = engine.import_backup_json(text, mode);
      showToast(
        `Restore (${summary.mode}) berhasil: +${summary.wallets_added} dompet, +${summary.transactions_added} transaksi, +${summary.budgets_added} anggaran.`
      );
      renderAll();
    } catch (err) {
      showToast(errMsg(err), true);
    }
  });

  document.getElementById('btn-reset-all')?.addEventListener('click', () => {
    openModal(
      'Konfirmasi Reset Semua Data',
      `
        <p>Seluruh dompet, transaksi, anggaran, tagihan, utang-piutang, dan target tabungan di browser akan dihapus permanen. Pastikan Anda sudah mengunduh cadangan JSON jika masih diperlukan.</p>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-danger" id="mdl-confirm-reset" type="button">Ya, Reset Semua Data</button>
        </div>
      `,
      (body) => {
        body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
        body.querySelector('#mdl-confirm-reset').addEventListener('click', () => {
          try {
            engine.reset_all_data();
            closeModal();
            showToast('Seluruh data berhasil direset.');
            renderAll();
          } catch (err) {
            showToast(errMsg(err), true);
          }
        });
      }
    );
  });
}

// ---------------------------------------------------------------------------
// Modal Form Handlers
// ---------------------------------------------------------------------------

function openWalletModal(existing = null) {
  const isEdit = Boolean(existing);
  openModal(
    isEdit ? 'Ubah Dompet' : 'Tambah Dompet Baru',
    `
      <form id="frm-wallet" class="form-grid">
        <div class="field">
          <label>Nama Dompet</label>
          <input name="name" required value="${escapeHtml(existing?.name || '')}" placeholder="Contoh: BCA Utama / GoPay" />
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Jenis Dompet</label>
            <select name="wallet_type">
              <option value="bank" ${existing?.wallet_type === 'bank' ? 'selected' : ''}>Bank</option>
              <option value="cash" ${existing?.wallet_type === 'cash' ? 'selected' : ''}>Tunai</option>
              <option value="e_wallet" ${existing?.wallet_type === 'e_wallet' ? 'selected' : ''}>E-Wallet</option>
              <option value="savings_investment" ${existing?.wallet_type === 'savings_investment' ? 'selected' : ''}>Tabungan/Investasi</option>
            </select>
          </div>
          <div class="field">
            <label>Saldo Saat Ini (Rp)</label>
            <input name="balance" type="number" step="0.01" required value="${escapeHtml(existing?.balance ?? '0')}" />
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Warna Aksen</label>
            <input name="color" type="color" value="${escapeHtml(existing?.color || '#10b981')}" style="height:40px;padding:4px" />
          </div>
          <div class="field" style="justify-content:flex-end">
            <label class="checkbox-row">
              <input name="is_liquid" type="checkbox" ${existing ? (existing.is_liquid ? 'checked' : '') : 'checked'} />
              <span>Hitung ke Saldo Likuid (Safe-to-Spend)</span>
            </label>
          </div>
        </div>
        <div class="field">
          <label>Catatan (Opsional)</label>
          <input name="note" value="${escapeHtml(existing?.note || '')}" placeholder="Keterangan singkat dompet" />
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">${isEdit ? 'Simpan Perubahan' : 'Simpan Dompet'}</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-wallet');
      form.wallet_type.addEventListener('change', (e) => {
        if (!isEdit) {
          form.is_liquid.checked = e.target.value !== 'savings_investment';
        }
      });
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          const payload = {
            id: existing?.id || null,
            name: form.name.value,
            wallet_type: form.wallet_type.value,
            balance: String(form.balance.value || '0'),
            is_liquid: form.is_liquid.checked,
            color: form.color.value,
            note: form.note.value,
          };
          if (isEdit) {
            engine.update_wallet(payload);
            showToast('Dompet diperbarui.');
          } else {
            engine.add_wallet(payload);
            showToast('Dompet baru ditambahkan.');
          }
          closeModal();
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

function openTxModal(existing = null) {
  const state = engine.get_state();
  if (state.wallets.length === 0) {
    showToast('Buat minimal satu dompet terlebih dahulu sebelum mencatat transaksi.', true);
    openWalletModal();
    return;
  }
  const isEdit = Boolean(existing);
  const defaultWallet = existing?.wallet_id || state.wallets[0].id;
  const defaultTo = existing?.to_wallet_id || (state.wallets[1]?.id || state.wallets[0].id);

  openModal(
    isEdit ? 'Ubah Transaksi' : 'Catat Transaksi Baru',
    `
      <form id="frm-tx" class="form-grid">
        <div class="form-row-2">
          <div class="field">
            <label>Tipe Transaksi</label>
            <select name="tx_type">
              <option value="expense" ${(!existing || existing.tx_type === 'expense') ? 'selected' : ''}>Pengeluaran</option>
              <option value="income" ${existing?.tx_type === 'income' ? 'selected' : ''}>Pemasukan</option>
              <option value="transfer" ${existing?.tx_type === 'transfer' ? 'selected' : ''}>Transfer Antar Dompet</option>
            </select>
          </div>
          <div class="field">
            <label>Tanggal</label>
            <input name="date" type="date" required value="${escapeHtml(existing?.date || todayStr)}" />
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Nominal (Rp)</label>
            <input name="amount" type="number" step="0.01" min="0.01" required value="${escapeHtml(existing?.amount || '')}" placeholder="150000" />
          </div>
          <div class="field">
            <label>Kategori</label>
            <input name="category" list="cat-datalist" required value="${escapeHtml(existing?.category || 'Makanan & Minuman')}" />
            ${categoryDatalistHtml()}
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Dompet Asal / Sumber</label>
            <select name="wallet_id">${walletOptionsHtml(state.wallets, defaultWallet)}</select>
          </div>
          <div class="field" id="wrap-to-wallet" style="display:${existing?.tx_type === 'transfer' ? 'flex' : 'none'}">
            <label>Dompet Tujuan</label>
            <select name="to_wallet_id">${walletOptionsHtml(state.wallets, defaultTo)}</select>
          </div>
        </div>
        <div class="field">
          <label>Catatan</label>
          <input name="note" value="${escapeHtml(existing?.note || '')}" placeholder="Contoh: Makan siang tim / Belanja mingguan" />
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">${isEdit ? 'Simpan Perubahan' : 'Catat Transaksi'}</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-tx');
      const wrapTo = body.querySelector('#wrap-to-wallet');
      form.tx_type.addEventListener('change', (e) => {
        const isTransfer = e.target.value === 'transfer';
        wrapTo.style.display = isTransfer ? 'flex' : 'none';
        if (isTransfer && !form.category.value.trim()) {
          form.category.value = 'Transfer';
        }
      });
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          const isTransfer = form.tx_type.value === 'transfer';
          const payload = {
            id: existing?.id || null,
            date: form.date.value,
            tx_type: form.tx_type.value,
            category: form.category.value,
            wallet_id: form.wallet_id.value,
            to_wallet_id: isTransfer ? form.to_wallet_id.value : null,
            amount: String(form.amount.value),
            note: form.note.value,
          };
          if (isEdit) {
            engine.update_transaction(payload);
            showToast('Transaksi diperbarui dan saldo disesuaikan.');
          } else {
            engine.add_transaction(payload);
            showToast('Transaksi tercatat dan saldo diperbarui.');
          }
          closeModal();
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

function openBudgetModal(existing = null) {
  const isEdit = Boolean(existing);
  openModal(
    isEdit ? 'Ubah Anggaran Kategori' : 'Tambah Anggaran Kategori',
    `
      <form id="frm-budget" class="form-grid">
        <div class="form-row-2">
          <div class="field">
            <label>Kategori</label>
            <input name="category" list="cat-datalist" required value="${escapeHtml(existing?.category || '')}" placeholder="Makanan & Minuman" />
            ${categoryDatalistHtml()}
          </div>
          <div class="field">
            <label>Bulan</label>
            <input name="month" type="month" required value="${escapeHtml(existing?.month || activeMonth)}" />
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Batas Anggaran Bulanan (Rp)</label>
            <input name="limit" type="number" step="0.01" min="0" required value="${escapeHtml(existing?.limit || '')}" placeholder="2000000" />
          </div>
          <div class="field">
            <label>Saldo Rollover Bawaan (Rp)</label>
            <input name="rollover_amount" type="number" step="0.01" min="0" value="${escapeHtml(existing?.rollover_amount ?? '0')}" />
          </div>
        </div>
        <label class="checkbox-row">
          <input name="rollover_enabled" type="checkbox" ${existing?.rollover_enabled ? 'checked' : ''} />
          <span>Aktifkan Rollover sisa anggaran ke bulan berikutnya</span>
        </label>
        <label class="checkbox-row">
          <input name="is_mandatory" type="checkbox" ${existing ? (existing.is_mandatory ? 'checked' : '') : 'checked'} />
          <span>Budget Wajib (diperhitungkan dalam Safe-to-Spend)</span>
        </label>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">Simpan Anggaran</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-budget');
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          engine.upsert_budget({
            id: existing?.id || null,
            category: form.category.value,
            month: form.month.value,
            limit: String(form.limit.value || '0'),
            rollover_enabled: form.rollover_enabled.checked,
            rollover_amount: String(form.rollover_amount.value || '0'),
            is_mandatory: form.is_mandatory.checked,
          });
          closeModal();
          showToast('Anggaran kategori disimpan.');
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

function openBillModal() {
  const state = engine.get_state();
  if (state.wallets.length === 0) {
    showToast('Buat minimal satu dompet terlebih dahulu.', true);
    return;
  }
  openModal(
    'Tambah Tagihan Berulang',
    `
      <form id="frm-bill" class="form-grid">
        <div class="field">
          <label>Nama Tagihan / Langganan</label>
          <input name="name" required placeholder="Contoh: Internet Fiber / Listrik PLN" />
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Kategori</label>
            <input name="category" list="cat-datalist" required value="Utilitas" />
            ${categoryDatalistHtml()}
          </div>
          <div class="field">
            <label>Nominal (Rp)</label>
            <input name="amount" type="number" step="0.01" min="0.01" required placeholder="350000" />
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Frekuensi</label>
            <select name="frequency">
              <option value="monthly" selected>Bulanan</option>
              <option value="weekly">Mingguan</option>
              <option value="yearly">Tahunan</option>
            </select>
          </div>
          <div class="field">
            <label>Tanggal Jatuh Tempo (1-31)</label>
            <input name="due_day" type="number" min="1" max="31" required value="20" />
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Jatuh Tempo Berikutnya</label>
            <input name="next_due_date" type="date" value="${escapeHtml(todayStr)}" />
          </div>
          <div class="field">
            <label>Dompet Pembayaran</label>
            <select name="wallet_id">${walletOptionsHtml(state.wallets, state.wallets[0].id)}</select>
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">Simpan Tagihan</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-bill');
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          engine.add_bill({
            id: null,
            name: form.name.value,
            category: form.category.value,
            amount: String(form.amount.value),
            due_day: Number(form.due_day.value),
            next_due_date: form.next_due_date.value || null,
            frequency: form.frequency.value,
            wallet_id: form.wallet_id.value,
            active: true,
          });
          closeModal();
          showToast('Tagihan rutin ditambahkan.');
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

function openPayBillModal(bill) {
  const state = engine.get_state();
  openModal(
    `Bayar Tagihan: ${bill.name}`,
    `
      <form id="frm-pay-bill" class="form-grid">
        <p class="kpi-sub">Tagihan sebesar <strong class="money">${escapeHtml(formatRupiah(bill.amount))}</strong> akan dicatat sebagai pengeluaran dan jadwal jatuh tempo dimajukan otomatis.</p>
        <div class="form-row-2">
          <div class="field">
            <label>Dompet Pembayar</label>
            <select name="wallet_id">${walletOptionsHtml(state.wallets, bill.wallet_id)}</select>
          </div>
          <div class="field">
            <label>Tanggal Bayar</label>
            <input name="pay_date" type="date" required value="${escapeHtml(todayStr)}" />
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">Konfirmasi Bayar</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-pay-bill');
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          engine.pay_bill(bill.id, form.wallet_id.value, form.pay_date.value);
          closeModal();
          showToast(`Tagihan "${bill.name}" berhasil dibayar.`);
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

function openDebtModal() {
  openModal(
    'Catat Utang atau Piutang Baru',
    `
      <form id="frm-debt" class="form-grid">
        <div class="form-row-2">
          <div class="field">
            <label>Jenis</label>
            <select name="direction">
              <option value="payable">Utang (Saya Berutang)</option>
              <option value="receivable">Piutang (Orang Lain Berutang)</option>
            </select>
          </div>
          <div class="field">
            <label>Nama Pihak / Orang</label>
            <input name="person_name" required placeholder="Contoh: Budi Santoso" />
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Total Nominal (Rp)</label>
            <input name="total_amount" type="number" step="0.01" min="0.01" required placeholder="1000000" />
          </div>
          <div class="field">
            <label>Jatuh Tempo (Opsional)</label>
            <input name="due_date" type="date" />
          </div>
        </div>
        <div class="field">
          <label>Catatan (Opsional)</label>
          <input name="note" placeholder="Contoh: Talangan tiket perjalanan" />
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">Simpan Catatan</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-debt');
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          engine.add_debt({
            person_name: form.person_name.value,
            direction: form.direction.value,
            total_amount: String(form.total_amount.value),
            due_date: form.due_date.value || null,
            note: form.note.value,
          });
          closeModal();
          showToast('Catatan utang/piutang disimpan.');
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

function openDebtPaymentModal(debt) {
  const state = engine.get_state();
  if (state.wallets.length === 0) {
    showToast('Buat minimal satu dompet terlebih dahulu.', true);
    return;
  }
  const label = debt.direction === 'payable' ? 'Bayar Cicilan Utang' : 'Terima Pembayaran Piutang';
  openModal(
    `${label} — ${debt.person_name}`,
    `
      <form id="frm-debt-pay" class="form-grid">
        <p class="kpi-sub">Sisa saat ini: <strong class="money">${escapeHtml(formatRupiah(debt.remaining_amount))}</strong>. Status otomatis menjadi <strong>Lunas</strong> saat sisa mencapai Rp 0.</p>
        <div class="form-row-2">
          <div class="field">
            <label>Nominal Pembayaran (Rp)</label>
            <input name="amount" type="number" step="0.01" min="0.01" required value="${escapeHtml(debt.remaining_amount)}" />
          </div>
          <div class="field">
            <label>Dompet</label>
            <select name="wallet_id">${walletOptionsHtml(state.wallets, state.wallets[0].id)}</select>
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Tanggal</label>
            <input name="date" type="date" required value="${escapeHtml(todayStr)}" />
          </div>
          <div class="field">
            <label>Catatan (Opsional)</label>
            <input name="note" placeholder="Cicilan / Pelunasan" />
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">Catat Pembayaran</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-debt-pay');
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          engine.record_debt_payment(
            debt.id,
            String(form.amount.value),
            form.wallet_id.value,
            form.date.value,
            form.note.value || null
          );
          closeModal();
          showToast('Pembayaran cicilan berhasil dicatat.');
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

function openGoalModal() {
  const state = engine.get_state();
  openModal(
    'Buat Target Tabungan Baru',
    `
      <form id="frm-goal" class="form-grid">
        <div class="field">
          <label>Nama Target</label>
          <input name="name" required placeholder="Contoh: Dana Darurat 6 Bulan" />
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Target Nominal (Rp)</label>
            <input name="target_amount" type="number" step="0.01" min="0.01" required placeholder="20000000" />
          </div>
          <div class="field">
            <label>Saldo Terkumpul Awal (Rp)</label>
            <input name="current_amount" type="number" step="0.01" min="0" value="0" />
          </div>
        </div>
        <div class="form-row-2">
          <div class="field">
            <label>Target Nabung Bulanan (Rp)</label>
            <input name="monthly_target" type="number" step="0.01" min="0" required value="1000000" />
          </div>
          <div class="field">
            <label>Tenggat Waktu (Opsional)</label>
            <input name="deadline" type="date" />
          </div>
        </div>
        <div class="field">
          <label>Dompet Tujuan (Opsional — Transfer Otomatis)</label>
          <select name="wallet_id">${walletOptionsHtml(state.wallets, '', '-- Tanpa dompet khusus --')}</select>
        </div>
        <div class="field">
          <label>Catatan (Opsional)</label>
          <input name="note" placeholder="Keterangan tujuan tabungan" />
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">Simpan Target</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-goal');
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          engine.add_goal({
            name: form.name.value,
            target_amount: String(form.target_amount.value),
            current_amount: String(form.current_amount.value || '0'),
            monthly_target: String(form.monthly_target.value || '0'),
            deadline: form.deadline.value || null,
            wallet_id: form.wallet_id.value || null,
            note: form.note.value,
          });
          closeModal();
          showToast('Target tabungan baru dibuat.');
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

function openAllocateGoalModal(goal) {
  const state = engine.get_state();
  if (state.wallets.length === 0) {
    showToast('Buat minimal satu dompet terlebih dahulu.', true);
    return;
  }
  openModal(
    `Alokasi Dana — ${goal.name}`,
    `
      <form id="frm-alloc" class="form-grid">
        <p class="kpi-sub">Terkumpul saat ini: <strong class="money">${escapeHtml(formatRupiah(goal.current_amount))}</strong> dari <strong class="money">${escapeHtml(formatRupiah(goal.target_amount))}</strong>.</p>
        <div class="form-row-2">
          <div class="field">
            <label>Dompet Sumber</label>
            <select name="from_wallet_id">${walletOptionsHtml(state.wallets, state.wallets[0].id)}</select>
          </div>
          <div class="field">
            <label>Nominal Alokasi (Rp)</label>
            <input name="amount" type="number" step="0.01" min="0.01" required value="${escapeHtml(goal.monthly_target || '500000')}" />
          </div>
        </div>
        <div class="field">
          <label>Tanggal</label>
          <input name="date" type="date" required value="${escapeHtml(todayStr)}" />
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="mdl-cancel" type="button">Batal</button>
          <button class="btn btn-primary" type="submit">Alokasikan Dana</button>
        </div>
      </form>
    `,
    (body) => {
      body.querySelector('#mdl-cancel').addEventListener('click', closeModal);
      const form = body.querySelector('#frm-alloc');
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        try {
          engine.allocate_to_goal(
            goal.id,
            form.from_wallet_id.value,
            String(form.amount.value),
            form.date.value
          );
          closeModal();
          showToast(`Dana berhasil dialokasikan ke "${goal.name}".`);
          renderAll();
        } catch (err) {
          showToast(errMsg(err), true);
        }
      });
    }
  );
}

// ---------------------------------------------------------------------------
// Orchestration & Global Event Delegation
// ---------------------------------------------------------------------------

function renderAll() {
  if (!engine) return;
  renderMonthLabel();
  const state = engine.get_state();

  if (activeTab === 'ringkasan') renderRingkasan(state);
  else if (activeTab === 'transaksi') renderTransaksi(state);
  else if (activeTab === 'anggaran') renderAnggaran();
  else if (activeTab === 'tagihan') renderTagihan(state);
  else if (activeTab === 'tabungan') renderTabungan(state);
  else if (activeTab === 'backup') renderBackup(state);
}

function handleActionClick(target) {
  const gotoTab = target.closest('[data-goto-tab]')?.dataset.gotoTab;
  if (gotoTab) {
    setActiveTab(gotoTab);
    return;
  }

  const actionEl = target.closest('[data-action]');
  if (!actionEl) return;
  const action = actionEl.dataset.action;
  const id = actionEl.dataset.id;
  const state = engine.get_state();

  try {
    switch (action) {
      case 'load-sample': {
        engine.load_sample_data();
        activeMonth = engine.get_current_month();
        showToast('Data contoh keuangan berhasil dimuat.');
        renderAll();
        break;
      }
      case 'open-wallet-modal':
        openWalletModal();
        break;
      case 'edit-wallet': {
        const w = state.wallets.find((x) => x.id === id);
        if (w) openWalletModal(w);
        break;
      }
      case 'delete-wallet':
        engine.delete_wallet(id);
        showToast('Dompet dihapus.');
        renderAll();
        break;
      case 'open-tx-modal':
        openTxModal();
        break;
      case 'edit-tx': {
        const tx = state.transactions.find((x) => x.id === id);
        if (tx) openTxModal(tx);
        break;
      }
      case 'delete-tx':
        engine.delete_transaction(id);
        showToast('Transaksi dihapus dan saldo dikembalikan.');
        renderAll();
        break;
      case 'open-budget-modal':
        openBudgetModal();
        break;
      case 'edit-budget': {
        const b = state.budgets.find((x) => x.id === id);
        if (b) openBudgetModal(b);
        break;
      }
      case 'delete-budget':
        engine.delete_budget(id);
        showToast('Anggaran dihapus.');
        renderAll();
        break;
      case 'rollover-budgets': {
        const nextMonth = actionEl.dataset.next;
        const count = engine.rollover_budgets(activeMonth, nextMonth);
        showToast(`${count} anggaran rollover disalin ke ${formatMonthLabel(nextMonth)}.`);
        break;
      }
      case 'open-bill-modal':
        openBillModal();
        break;
      case 'pay-bill': {
        const bill = state.recurring_bills.find((x) => x.id === id);
        if (bill) openPayBillModal(bill);
        break;
      }
      case 'delete-bill':
        engine.delete_bill(id);
        showToast('Tagihan rutin dihapus.');
        renderAll();
        break;
      case 'open-debt-modal':
        openDebtModal();
        break;
      case 'pay-debt': {
        const debt = state.debts.find((x) => x.id === id);
        if (debt) openDebtPaymentModal(debt);
        break;
      }
      case 'delete-debt':
        engine.delete_debt(id);
        showToast('Catatan utang/piutang dihapus.');
        renderAll();
        break;
      case 'open-goal-modal':
        openGoalModal();
        break;
      case 'allocate-goal': {
        const goal = state.savings_goals.find((x) => x.id === id);
        if (goal) openAllocateGoalModal(goal);
        break;
      }
      case 'delete-goal':
        engine.delete_goal(id);
        showToast('Target tabungan dihapus.');
        renderAll();
        break;
      default:
        break;
    }
  } catch (err) {
    showToast(errMsg(err), true);
  }
}

async function bootstrap() {
  initTheme();
  await init();
  engine = new FinanceApp();
  todayStr = engine.get_today();
  activeMonth = engine.get_current_month();

  document.querySelectorAll('.nav-item, .mobile-nav-item').forEach((btn) => {
    btn.addEventListener('click', () => setActiveTab(btn.dataset.tab));
  });

  document.getElementById('btn-prev-month').addEventListener('click', () => {
    activeMonth = shiftMonthStr(activeMonth, -1);
    renderAll();
  });

  document.getElementById('btn-next-month').addEventListener('click', () => {
    activeMonth = shiftMonthStr(activeMonth, 1);
    renderAll();
  });

  document.getElementById('btn-theme-toggle').addEventListener('click', () => {
    const current = document.documentElement.getAttribute('data-theme') || 'dark';
    applyTheme(current === 'dark' ? 'light' : 'dark');
  });

  document.getElementById('btn-load-sample').addEventListener('click', () => {
    engine.load_sample_data();
    activeMonth = engine.get_current_month();
    showToast('Data contoh berhasil dimuat ke penyimpanan lokal.');
    renderAll();
  });

  document.getElementById('btn-quick-tx').addEventListener('click', () => openTxModal());
  document.getElementById('modal-close').addEventListener('click', closeModal);
  document.getElementById('modal-backdrop').addEventListener('click', (e) => {
    if (e.target.id === 'modal-backdrop') closeModal();
  });

  document.getElementById('main-content').addEventListener('click', (e) => {
    handleActionClick(e.target);
  });

  renderAll();
}

bootstrap().catch((err) => {
  console.error(err);
  showToast(`Gagal memuat modul WebAssembly: ${errMsg(err)}`, true);
});
