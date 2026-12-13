use std::fmt;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;

/// Kesalahan domain terstruktur untuk seluruh operasi keuangan dan persistensi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinanceError {
    InvalidInput(String),
    NotFound(String),
    Conflict(String),
    Serialization(String),
    Storage(String),
    Excel(String),
}

impl fmt::Display for FinanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "Input tidak valid: {msg}"),
            Self::NotFound(msg) => write!(f, "Data tidak ditemukan: {msg}"),
            Self::Conflict(msg) => write!(f, "Konflik data: {msg}"),
            Self::Serialization(msg) => write!(f, "Gagal serialisasi: {msg}"),
            Self::Storage(msg) => write!(f, "Gagal penyimpanan lokal: {msg}"),
            Self::Excel(msg) => write!(f, "Gagal ekspor Excel: {msg}"),
        }
    }
}

impl std::error::Error for FinanceError {}

impl From<FinanceError> for JsValue {
    fn from(err: FinanceError) -> Self {
        JsValue::from_str(&err.to_string())
    }
}

/// Jenis dompet keuangan pengguna.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WalletType {
    Cash,
    Bank,
    EWallet,
    SavingsInvestment,
}

impl WalletType {
    pub fn label_id(&self) -> &'static str {
        match self {
            Self::Cash => "Tunai",
            Self::Bank => "Bank",
            Self::EWallet => "E-Wallet",
            Self::SavingsInvestment => "Tabungan/Investasi",
        }
    }

    pub fn default_is_liquid(&self) -> bool {
        !matches!(self, Self::SavingsInvestment)
    }
}

/// Akun dompet atau aset penyimpanan dana.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wallet {
    pub id: String,
    pub name: String,
    pub wallet_type: WalletType,
    #[serde(with = "rust_decimal::serde::str")]
    pub balance: Decimal,
    pub is_liquid: bool,
    pub color: String,
    pub note: String,
}

/// Tipe transaksi keuangan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionType {
    Income,
    Expense,
    Transfer,
}

impl TransactionType {
    pub fn label_id(&self) -> &'static str {
        match self {
            Self::Income => "Pemasukan",
            Self::Expense => "Pengeluaran",
            Self::Transfer => "Transfer",
        }
    }
}

/// Catatan transaksi pemasukan, pengeluaran, atau transfer antar dompet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub date: NaiveDate,
    pub tx_type: TransactionType,
    pub category: String,
    pub wallet_id: String,
    pub to_wallet_id: Option<String>,
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub note: String,
}

/// Status pemakaian anggaran bulanan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetStatus {
    Safe,
    NearLimit,
    Overspent,
}

impl BudgetStatus {
    pub fn label_id(&self) -> &'static str {
        match self {
            Self::Safe => "Aman",
            Self::NearLimit => "Hampir Habis",
            Self::Overspent => "Overspent",
        }
    }
}

/// Anggaran kategori per bulan dengan dukungan rollover dan flag wajib.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub id: String,
    pub category: String,
    /// Format `YYYY-MM`.
    pub month: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub limit: Decimal,
    pub rollover_enabled: bool,
    #[serde(with = "rust_decimal::serde::str")]
    pub rollover_amount: Decimal,
    pub is_mandatory: bool,
}

/// Frekuensi pengulangan tagihan rutin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BillFrequency {
    Weekly,
    Monthly,
    Yearly,
}

impl BillFrequency {
    pub fn label_id(&self) -> &'static str {
        match self {
            Self::Weekly => "Mingguan",
            Self::Monthly => "Bulanan",
            Self::Yearly => "Tahunan",
        }
    }
}

/// Tagihan atau langganan berulang.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringBill {
    pub id: String,
    pub name: String,
    pub category: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub due_day: u32,
    pub next_due_date: NaiveDate,
    pub frequency: BillFrequency,
    pub wallet_id: String,
    pub last_paid_month: Option<String>,
    pub active: bool,
}

/// Arah utang-piutang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DebtDirection {
    /// Utang pribadi kepada pihak lain (liabilitas).
    Payable,
    /// Piutang dari pihak lain kepada pengguna (aset).
    Receivable,
}

impl DebtDirection {
    pub fn label_id(&self) -> &'static str {
        match self {
            Self::Payable => "Utang",
            Self::Receivable => "Piutang",
        }
    }
}

/// Status pelunasan utang-piutang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DebtStatus {
    Open,
    Settled,
}

impl DebtStatus {
    pub fn label_id(&self) -> &'static str {
        match self {
            Self::Open => "Belum Lunas",
            Self::Settled => "Lunas",
        }
    }
}

/// Riwayat pembayaran cicilan utang atau penerimaan piutang.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebtPayment {
    pub id: String,
    pub date: NaiveDate,
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub wallet_id: String,
    pub note: String,
}

/// Catatan utang atau piutang per nama pihak.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebtRecord {
    pub id: String,
    pub person_name: String,
    pub direction: DebtDirection,
    #[serde(with = "rust_decimal::serde::str")]
    pub total_amount: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub remaining_amount: Decimal,
    pub due_date: Option<NaiveDate>,
    pub status: DebtStatus,
    pub note: String,
    pub payments: Vec<DebtPayment>,
}

/// Target tabungan (*goal bucket*).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavingsGoal {
    pub id: String,
    pub name: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub target_amount: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub current_amount: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub monthly_target: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub contributed_this_month: Decimal,
    pub last_contribution_month: Option<String>,
    pub deadline: Option<NaiveDate>,
    pub wallet_id: Option<String>,
    pub note: String,
}

/// State utama aplikasi yang disimpan penuh di browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppState {
    pub schema_version: u32,
    pub next_id: u64,
    pub currency: String,
    pub wallets: Vec<Wallet>,
    pub transactions: Vec<Transaction>,
    pub budgets: Vec<Budget>,
    pub recurring_bills: Vec<RecurringBill>,
    pub debts: Vec<DebtRecord>,
    pub savings_goals: Vec<SavingsGoal>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            next_id: 1,
            currency: "IDR".to_string(),
            wallets: Vec::new(),
            transactions: Vec::new(),
            budgets: Vec::new(),
            recurring_bills: Vec::new(),
            debts: Vec::new(),
            savings_goals: Vec::new(),
        }
    }
}

impl AppState {
    /// Menghasilkan ID unik deterministik tanpa ketergantungan RNG.
    pub fn next_id(&mut self, prefix: &str) -> String {
        let id = self.next_id;
        self.next_id += 1;
        format!("{prefix}-{id}")
    }
}

/// Kriteria filter daftar transaksi.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransactionFilter {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub category: Option<String>,
    pub wallet_id: Option<String>,
    pub tx_type: Option<TransactionType>,
    pub search: Option<String>,
}

/// Titik data grafik tren pemasukan vs pengeluaran bulanan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthlyTrendPoint {
    pub month: String,
    pub label: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub income: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub expense: Decimal,
}

/// Rincian proporsi pengeluaran per kategori.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryBreakdown {
    pub category: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub total: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub percent: Decimal,
}

/// Laporan terhitung per anggaran kategori.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetReportItem {
    pub budget: Budget,
    #[serde(with = "rust_decimal::serde::str")]
    pub effective_limit: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub spent: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub remaining: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub percent_used: Decimal,
    pub status: BudgetStatus,
    #[serde(with = "rust_decimal::serde::str")]
    pub daily_limit: Decimal,
}

/// Ringkasan eksekutif dashboard keuangan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub month: String,
    pub days_remaining: u32,
    #[serde(with = "rust_decimal::serde::str")]
    pub safe_to_spend: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub daily_safe_spend: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub total_liquid_balance: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub unpaid_bills_total: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub remaining_mandatory_budget: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub remaining_monthly_savings_target: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub net_worth: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub total_assets: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub total_wallet_assets: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub total_receivables: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub total_liabilities: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub monthly_income: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub monthly_expense: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub monthly_net_cashflow: Decimal,
    pub monthly_trend: Vec<MonthlyTrendPoint>,
    pub expense_by_category: Vec<CategoryBreakdown>,
}

/// Mode pemulihan cadangan JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreMode {
    Overwrite,
    Merge,
}

/// Ringkasan hasil impor cadangan JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreSummary {
    pub mode: RestoreMode,
    pub wallets_added: usize,
    pub transactions_added: usize,
    pub budgets_added: usize,
    pub bills_added: usize,
    pub debts_added: usize,
    pub goals_added: usize,
}

/// Payload input tambah/ubah dompet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalletInput {
    pub id: Option<String>,
    pub name: String,
    pub wallet_type: WalletType,
    #[serde(with = "rust_decimal::serde::str")]
    pub balance: Decimal,
    pub is_liquid: Option<bool>,
    pub color: Option<String>,
    pub note: Option<String>,
}

/// Payload input tambah/ubah transaksi.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionInput {
    pub id: Option<String>,
    pub date: NaiveDate,
    pub tx_type: TransactionType,
    pub category: String,
    pub wallet_id: String,
    pub to_wallet_id: Option<String>,
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub note: Option<String>,
}

/// Payload input tambah/ubah anggaran.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetInput {
    pub id: Option<String>,
    pub category: String,
    pub month: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub limit: Decimal,
    pub rollover_enabled: bool,
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub rollover_amount: Option<Decimal>,
    pub is_mandatory: bool,
}

/// Payload input tambah/ubah tagihan rutin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillInput {
    pub id: Option<String>,
    pub name: String,
    pub category: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub due_day: u32,
    pub next_due_date: Option<NaiveDate>,
    pub frequency: BillFrequency,
    pub wallet_id: String,
    pub active: Option<bool>,
}

/// Payload input tambah utang-piutang.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtInput {
    pub person_name: String,
    pub direction: DebtDirection,
    #[serde(with = "rust_decimal::serde::str")]
    pub total_amount: Decimal,
    pub due_date: Option<NaiveDate>,
    pub note: Option<String>,
}

/// Payload input tambah target tabungan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalInput {
    pub name: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub target_amount: Decimal,
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub current_amount: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str")]
    pub monthly_target: Decimal,
    pub deadline: Option<NaiveDate>,
    pub wallet_id: Option<String>,
    pub note: Option<String>,
}
