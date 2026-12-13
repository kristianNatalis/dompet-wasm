pub mod engine;
pub mod models;
pub mod persistence;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::engine::{
    add_bill, add_debt, add_goal, add_transaction, add_wallet, allocate_to_goal,
    build_sample_state, compute_budget_report, compute_dashboard, delete_bill, delete_budget,
    delete_debt, delete_goal, delete_transaction, delete_wallet, filter_transactions, month_key,
    pay_bill, record_debt_payment, rollover_budgets, today_date, update_transaction, update_wallet,
    upsert_budget,
};
use crate::models::{
    AppState, BillInput, BudgetInput, DebtInput, FinanceError, GoalInput, RestoreMode,
    TransactionFilter, TransactionInput, WalletInput,
};
use crate::persistence::{
    backup_filename, clear_local_storage, excel_filename, export_backup_json, export_excel_bytes,
    import_backup_json, load_from_local_storage, save_to_local_storage,
};

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(value)
        .map_err(|e| JsValue::from_str(&format!("Gagal konversi ke JS: {e}")))
}

fn from_js<T: serde::de::DeserializeOwned>(value: JsValue) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(value)
        .map_err(|e| JsValue::from_str(&format!("Gagal membaca input dari JS: {e}")))
}

fn parse_decimal_str(raw: &str, field: &str) -> Result<Decimal, JsValue> {
    raw.trim()
        .parse::<Decimal>()
        .map_err(|_| JsValue::from(FinanceError::InvalidInput(format!("{field} harus berupa angka valid"))))
}

fn parse_date_str(raw: &str, field: &str) -> Result<NaiveDate, JsValue> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").map_err(|_| {
        JsValue::from(FinanceError::InvalidInput(format!(
            "{field} harus berformat YYYY-MM-DD"
        )))
    })
}

/// Mesin utama DompetWASM yang diekspos ke browser via WebAssembly.
#[wasm_bindgen]
pub struct FinanceApp {
    state: AppState,
}

impl Default for FinanceApp {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl FinanceApp {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        let state = load_from_local_storage().unwrap_or_default();
        Self { state }
    }

    fn persist(&self) -> Result<(), JsValue> {
        save_to_local_storage(&self.state).map_err(JsValue::from)
    }

    /// Mengembalikan tanggal lokal saat ini dalam format `YYYY-MM-DD`.
    pub fn get_today(&self) -> String {
        today_date().format("%Y-%m-%d").to_string()
    }

    /// Mengembalikan bulan berjalan dalam format `YYYY-MM`.
    pub fn get_current_month(&self) -> String {
        month_key(today_date())
    }

    /// Mengembalikan seluruh state untuk inspeksi cepat di UI.
    pub fn get_state(&self) -> Result<JsValue, JsValue> {
        to_js(&self.state)
    }

    pub fn load_sample_data(&mut self) -> Result<JsValue, JsValue> {
        self.state = build_sample_state(today_date());
        self.persist()?;
        to_js(&self.state)
    }

    pub fn reset_all_data(&mut self) -> Result<(), JsValue> {
        self.state = AppState::default();
        clear_local_storage().map_err(JsValue::from)?;
        self.persist()
    }

    // -----------------------------------------------------------------------
    // Dashboard
    // -----------------------------------------------------------------------

    pub fn get_dashboard(&self, month: &str) -> Result<JsValue, JsValue> {
        let summary = compute_dashboard(&self.state, month, today_date())?;
        to_js(&summary)
    }

    // -----------------------------------------------------------------------
    // Dompet
    // -----------------------------------------------------------------------

    pub fn list_wallets(&self) -> Result<JsValue, JsValue> {
        to_js(&self.state.wallets)
    }

    pub fn add_wallet(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        let parsed: WalletInput = from_js(input)?;
        let created = add_wallet(&mut self.state, parsed)?;
        self.persist()?;
        to_js(&created)
    }

    pub fn update_wallet(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        let parsed: WalletInput = from_js(input)?;
        let updated = update_wallet(&mut self.state, parsed)?;
        self.persist()?;
        to_js(&updated)
    }

    pub fn delete_wallet(&mut self, wallet_id: &str) -> Result<(), JsValue> {
        delete_wallet(&mut self.state, wallet_id)?;
        self.persist()
    }

    // -----------------------------------------------------------------------
    // Transaksi
    // -----------------------------------------------------------------------

    pub fn add_transaction(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        let parsed: TransactionInput = from_js(input)?;
        let created = add_transaction(&mut self.state, parsed)?;
        self.persist()?;
        to_js(&created)
    }

    pub fn update_transaction(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        let parsed: TransactionInput = from_js(input)?;
        let updated = update_transaction(&mut self.state, parsed)?;
        self.persist()?;
        to_js(&updated)
    }

    pub fn delete_transaction(&mut self, tx_id: &str) -> Result<(), JsValue> {
        delete_transaction(&mut self.state, tx_id)?;
        self.persist()
    }

    pub fn list_transactions(&self, filter: JsValue) -> Result<JsValue, JsValue> {
        let parsed: TransactionFilter = if filter.is_undefined() || filter.is_null() {
            TransactionFilter::default()
        } else {
            from_js(filter)?
        };
        let items = filter_transactions(&self.state, &parsed);
        to_js(&items)
    }

    // -----------------------------------------------------------------------
    // Anggaran (YNAB)
    // -----------------------------------------------------------------------

    pub fn upsert_budget(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        let parsed: BudgetInput = from_js(input)?;
        let budget = upsert_budget(&mut self.state, parsed)?;
        self.persist()?;
        to_js(&budget)
    }

    pub fn delete_budget(&mut self, budget_id: &str) -> Result<(), JsValue> {
        delete_budget(&mut self.state, budget_id)?;
        self.persist()
    }

    pub fn get_budget_report(&self, month: &str) -> Result<JsValue, JsValue> {
        let items = compute_budget_report(&self.state, month, today_date())?;
        to_js(&items)
    }

    pub fn rollover_budgets(&mut self, from_month: &str, to_month: &str) -> Result<usize, JsValue> {
        let count = rollover_budgets(&mut self.state, from_month, to_month)?;
        self.persist()?;
        Ok(count)
    }

    // -----------------------------------------------------------------------
    // Tagihan Berulang
    // -----------------------------------------------------------------------

    pub fn list_bills(&self) -> Result<JsValue, JsValue> {
        to_js(&self.state.recurring_bills)
    }

    pub fn add_bill(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        let parsed: BillInput = from_js(input)?;
        let bill = add_bill(&mut self.state, parsed)?;
        self.persist()?;
        to_js(&bill)
    }

    pub fn delete_bill(&mut self, bill_id: &str) -> Result<(), JsValue> {
        delete_bill(&mut self.state, bill_id)?;
        self.persist()
    }

    pub fn pay_bill(
        &mut self,
        bill_id: &str,
        wallet_id: Option<String>,
        pay_date: Option<String>,
    ) -> Result<JsValue, JsValue> {
        let date = match pay_date {
            Some(ref d) if !d.trim().is_empty() => parse_date_str(d, "Tanggal bayar")?,
            _ => today_date(),
        };
        let tx = pay_bill(&mut self.state, bill_id, wallet_id, date)?;
        self.persist()?;
        to_js(&tx)
    }

    // -----------------------------------------------------------------------
    // Utang & Piutang
    // -----------------------------------------------------------------------

    pub fn list_debts(&self) -> Result<JsValue, JsValue> {
        to_js(&self.state.debts)
    }

    pub fn add_debt(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        let parsed: DebtInput = from_js(input)?;
        let debt = add_debt(&mut self.state, parsed)?;
        self.persist()?;
        to_js(&debt)
    }

    pub fn delete_debt(&mut self, debt_id: &str) -> Result<(), JsValue> {
        delete_debt(&mut self.state, debt_id)?;
        self.persist()
    }

    pub fn record_debt_payment(
        &mut self,
        debt_id: &str,
        amount_str: &str,
        wallet_id: &str,
        date_str: Option<String>,
        note: Option<String>,
    ) -> Result<JsValue, JsValue> {
        let amount = parse_decimal_str(amount_str, "Nominal cicilan")?;
        let date = match date_str {
            Some(ref d) if !d.trim().is_empty() => parse_date_str(d, "Tanggal cicilan")?,
            _ => today_date(),
        };
        let tx = record_debt_payment(&mut self.state, debt_id, amount, wallet_id, date, note)?;
        self.persist()?;
        to_js(&tx)
    }

    // -----------------------------------------------------------------------
    // Target Tabungan
    // -----------------------------------------------------------------------

    pub fn list_goals(&self) -> Result<JsValue, JsValue> {
        to_js(&self.state.savings_goals)
    }

    pub fn add_goal(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        let parsed: GoalInput = from_js(input)?;
        let goal = add_goal(&mut self.state, parsed)?;
        self.persist()?;
        to_js(&goal)
    }

    pub fn delete_goal(&mut self, goal_id: &str) -> Result<(), JsValue> {
        delete_goal(&mut self.state, goal_id)?;
        self.persist()
    }

    pub fn allocate_to_goal(
        &mut self,
        goal_id: &str,
        from_wallet_id: &str,
        amount_str: &str,
        date_str: Option<String>,
    ) -> Result<JsValue, JsValue> {
        let amount = parse_decimal_str(amount_str, "Nominal alokasi")?;
        let date = match date_str {
            Some(ref d) if !d.trim().is_empty() => parse_date_str(d, "Tanggal alokasi")?,
            _ => today_date(),
        };
        let tx = allocate_to_goal(&mut self.state, goal_id, from_wallet_id, amount, date)?;
        self.persist()?;
        to_js(&tx)
    }

    // -----------------------------------------------------------------------
    // Backup JSON, Restore & Ekspor Excel (.xlsx)
    // -----------------------------------------------------------------------

    pub fn get_backup_filename(&self) -> String {
        backup_filename(today_date())
    }

    pub fn get_excel_filename(&self, month: &str) -> String {
        excel_filename(month)
    }

    pub fn export_backup_json(&self) -> Result<String, JsValue> {
        let now_iso = chrono::Utc::now().to_rfc3339();
        export_backup_json(&self.state, &now_iso).map_err(JsValue::from)
    }

    pub fn import_backup_json(&mut self, json_str: &str, mode: &str) -> Result<JsValue, JsValue> {
        let restore_mode = match mode.trim().to_lowercase().as_str() {
            "overwrite" | "timpa" => RestoreMode::Overwrite,
            "merge" | "gabung" | "gabungkan" => RestoreMode::Merge,
            _ => {
                return Err(JsValue::from(FinanceError::InvalidInput(
                    "Mode restore harus 'overwrite' atau 'merge'".into(),
                )))
            }
        };
        let summary = import_backup_json(&mut self.state, json_str, restore_mode)?;
        self.persist()?;
        to_js(&summary)
    }

    pub fn export_excel(&self, month: &str) -> Result<Vec<u8>, JsValue> {
        export_excel_bytes(&self.state, month, today_date()).map_err(JsValue::from)
    }
}
