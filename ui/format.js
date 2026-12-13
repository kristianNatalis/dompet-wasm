export const DEFAULT_CATEGORIES = [
  'Makanan & Minuman',
  'Tempat Tinggal',
  'Transportasi',
  'Utilitas',
  'Kesehatan',
  'Hiburan',
  'Belanja',
  'Pendidikan',
  'Tabungan',
  'Gaji',
  'Bonus & Proyek',
  'Freelance',
  'Investasi',
  'Lainnya',
];

export const WALLET_TYPE_LABELS = {
  cash: 'Tunai',
  bank: 'Bank',
  e_wallet: 'E-Wallet',
  savings_investment: 'Tabungan/Investasi',
};

export const TX_TYPE_LABELS = {
  income: 'Pemasukan',
  expense: 'Pengeluaran',
  transfer: 'Transfer',
};

export const FREQUENCY_LABELS = {
  weekly: 'Mingguan',
  monthly: 'Bulanan',
  yearly: 'Tahunan',
};

const MONTH_NAMES_ID = [
  'Januari',
  'Februari',
  'Maret',
  'April',
  'Mei',
  'Juni',
  'Juli',
  'Agustus',
  'September',
  'Oktober',
  'November',
  'Desember',
];

/**
 * Memformat string desimal presisi dari Rust (`rust_decimal`) menjadi format Rupiah
 * tanpa konversi float agar bebas dari galat pembulatan.
 */
export function formatRupiah(value) {
  const raw = String(value ?? '0').trim();
  if (!raw || raw === 'NaN') return 'Rp 0';

  const isNeg = raw.startsWith('-');
  const unsigned = isNeg ? raw.slice(1) : raw;
  const [intRaw = '0', decRaw = ''] = unsigned.split('.');

  const intDigits = intRaw.replace(/\D/g, '') || '0';
  const grouped = intDigits.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
  const trimmedDec = decRaw.replace(/0+$/, '');
  const decPart = trimmedDec ? `,${trimmedDec.slice(0, 2)}` : '';

  return `${isNeg ? '-' : ''}Rp ${grouped}${decPart}`;
}

export function formatMonthLabel(ym) {
  const [y, m] = String(ym || '').split('-');
  const idx = Number(m) - 1;
  if (!y || Number.isNaN(idx) || idx < 0 || idx > 11) return ym;
  return `${MONTH_NAMES_ID[idx]} ${y}`;
}

export function shiftMonthStr(ym, delta) {
  const [yStr, mStr] = String(ym).split('-');
  const y = Number(yStr);
  const m = Number(mStr);
  const total = y * 12 + (m - 1) + delta;
  const ny = Math.floor(total / 12);
  const nm = ((total % 12) + 12) % 12 + 1;
  return `${String(ny).padStart(4, '0')}-${String(nm).padStart(2, '0')}`;
}

export function formatDateID(isoDate) {
  if (!isoDate) return '-';
  const [y, m, d] = String(isoDate).split('-');
  const idx = Number(m) - 1;
  if (!y || Number.isNaN(idx) || idx < 0 || idx > 11) return isoDate;
  return `${Number(d)} ${MONTH_NAMES_ID[idx].slice(0, 3)} ${y}`;
}

export function escapeHtml(str) {
  return String(str ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}
