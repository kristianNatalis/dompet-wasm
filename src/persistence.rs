use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet};
use serde::{Deserialize, Serialize};

use crate::engine::{compute_budget_report, compute_dashboard};
use crate::models::{
    AppState, DebtDirection, FinanceError, RestoreMode, RestoreSummary, Transaction,
    TransactionType,
};

pub const STORAGE_KEY: &str = "dompet_wasm_state_v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupEnvelope {
    pub app: String,
    pub schema_version: u32,
    pub exported_at: String,
    pub state: AppState,
}

// ---------------------------------------------------------------------------
// Persistensi localStorage (WASM) & stub native untuk unit test
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
fn get_local_storage() -> Option<web_sys::Storage> {
    web_sys::window().and_then(|w| w.local_storage().ok()).flatten()
}

#[cfg(target_arch = "wasm32")]
pub fn save_to_local_storage(state: &AppState) -> Result<(), FinanceError> {
    let storage = get_local_storage()
        .ok_or_else(|| FinanceError::Storage("localStorage tidak tersedia di browser".into()))?;
    let json = serde_json::to_string(state)
        .map_err(|e| FinanceError::Serialization(e.to_string()))?;
    storage
        .set_item(STORAGE_KEY, &json)
        .map_err(|e| FinanceError::Storage(format!("Gagal menulis localStorage: {e:?}")))
}

#[cfg(target_arch = "wasm32")]
pub fn load_from_local_storage() -> Option<AppState> {
    let storage = get_local_storage()?;
    let raw = storage.get_item(STORAGE_KEY).ok().flatten()?;
    let parsed = serde_json::from_str::<AppState>(&raw).ok()?;
    if validate_state(&parsed).is_ok() {
        Some(parsed)
    } else {
        None
    }
}

#[cfg(target_arch = "wasm32")]
pub fn clear_local_storage() -> Result<(), FinanceError> {
    if let Some(storage) = get_local_storage() {
        storage
            .remove_item(STORAGE_KEY)
            .map_err(|e| FinanceError::Storage(format!("Gagal menghapus localStorage: {e:?}")))?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_to_local_storage(_state: &AppState) -> Result<(), FinanceError> {
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_from_local_storage() -> Option<AppState> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn clear_local_storage() -> Result<(), FinanceError> {
    Ok(())
}

// ---------------------------------------------------------------------------
// Backup & Restore JSON
// ---------------------------------------------------------------------------

pub fn backup_filename(today: NaiveDate) -> String {
    format!("backup-keuangan-{}.json", today.format("%Y-%m-%d"))
}

pub fn excel_filename(month: &str) -> String {
    format!("laporan-keuangan-{month}.xlsx")
}

pub fn export_backup_json(state: &AppState, now_iso: &str) -> Result<String, FinanceError> {
    let envelope = BackupEnvelope {
        app: "DompetWASM".to_string(),
        schema_version: state.schema_version,
        exported_at: now_iso.to_string(),
        state: state.clone(),
    };
    serde_json::to_string_pretty(&envelope)
        .map_err(|e| FinanceError::Serialization(format!("Gagal membuat JSON backup: {e}")))
}

pub fn validate_state(state: &AppState) -> Result<(), FinanceError> {
    if state.schema_version != 1 {
        return Err(FinanceError::InvalidInput(format!(
            "Versi skema backup tidak didukung: {}",
            state.schema_version
        )));
    }
    for w in &state.wallets {
        if w.id.trim().is_empty() || w.name.trim().is_empty() {
            return Err(FinanceError::InvalidInput(
                "Data dompet pada backup tidak valid (ID atau nama kosong)".into(),
            ));
        }
    }
    for tx in &state.transactions {
        if tx.id.trim().is_empty() || tx.amount <= Decimal::ZERO {
            return Err(FinanceError::InvalidInput(
                "Data transaksi pada backup tidak valid (ID kosong atau nominal <= 0)".into(),
            ));
        }
        if tx.tx_type == TransactionType::Transfer && tx.to_wallet_id.is_none() {
            return Err(FinanceError::InvalidInput(
                "Transaksi transfer pada backup tidak memiliki dompet tujuan".into(),
            ));
        }
    }
    for b in &state.budgets {
        if b.id.trim().is_empty() || b.category.trim().is_empty() || b.limit < Decimal::ZERO {
            return Err(FinanceError::InvalidInput(
                "Data anggaran pada backup tidak valid".into(),
            ));
        }
    }
    for bill in &state.recurring_bills {
        if bill.id.trim().is_empty() || bill.name.trim().is_empty() || bill.amount <= Decimal::ZERO
        {
            return Err(FinanceError::InvalidInput(
                "Data tagihan pada backup tidak valid".into(),
            ));
        }
    }
    for d in &state.debts {
        if d.id.trim().is_empty()
            || d.person_name.trim().is_empty()
            || d.total_amount <= Decimal::ZERO
            || d.remaining_amount < Decimal::ZERO
            || d.remaining_amount > d.total_amount
        {
            return Err(FinanceError::InvalidInput(
                "Data utang/piutang pada backup tidak valid".into(),
            ));
        }
    }
    for g in &state.savings_goals {
        if g.id.trim().is_empty() || g.name.trim().is_empty() || g.target_amount <= Decimal::ZERO {
            return Err(FinanceError::InvalidInput(
                "Data target tabungan pada backup tidak valid".into(),
            ));
        }
    }
    Ok(())
}

fn parse_backup_state(json_str: &str) -> Result<AppState, FinanceError> {
    if let Ok(envelope) = serde_json::from_str::<BackupEnvelope>(json_str) {
        validate_state(&envelope.state)?;
        return Ok(envelope.state);
    }
    let bare = serde_json::from_str::<AppState>(json_str).map_err(|e| {
        FinanceError::Serialization(format!("Format file backup JSON tidak valid: {e}"))
    })?;
    validate_state(&bare)?;
    Ok(bare)
}

fn apply_merge_tx_to_existing_wallets(
    state: &mut AppState,
    existing_wallet_ids: &HashSet<String>,
    tx: &Transaction,
) {
    match tx.tx_type {
        TransactionType::Income => {
            if existing_wallet_ids.contains(&tx.wallet_id) {
                if let Some(w) = state.wallets.iter_mut().find(|w| w.id == tx.wallet_id) {
                    w.balance += tx.amount;
                }
            }
        }
        TransactionType::Expense => {
            if existing_wallet_ids.contains(&tx.wallet_id) {
                if let Some(w) = state.wallets.iter_mut().find(|w| w.id == tx.wallet_id) {
                    w.balance -= tx.amount;
                }
            }
        }
        TransactionType::Transfer => {
            if existing_wallet_ids.contains(&tx.wallet_id) {
                if let Some(w) = state.wallets.iter_mut().find(|w| w.id == tx.wallet_id) {
                    w.balance -= tx.amount;
                }
            }
            if let Some(ref dest_id) = tx.to_wallet_id {
                if existing_wallet_ids.contains(dest_id) {
                    if let Some(w) = state.wallets.iter_mut().find(|w| w.id == *dest_id) {
                        w.balance += tx.amount;
                    }
                }
            }
        }
    }
}

pub fn import_backup_json(
    current: &mut AppState,
    json_str: &str,
    mode: RestoreMode,
) -> Result<RestoreSummary, FinanceError> {
    let imported = parse_backup_state(json_str)?;

    match mode {
        RestoreMode::Overwrite => {
            let summary = RestoreSummary {
                mode,
                wallets_added: imported.wallets.len(),
                transactions_added: imported.transactions.len(),
                budgets_added: imported.budgets.len(),
                bills_added: imported.recurring_bills.len(),
                debts_added: imported.debts.len(),
                goals_added: imported.savings_goals.len(),
            };
            *current = imported;
            Ok(summary)
        }
        RestoreMode::Merge => {
            let existing_wallet_ids: HashSet<String> =
                current.wallets.iter().map(|w| w.id.clone()).collect();
            let mut tx_ids: HashSet<String> =
                current.transactions.iter().map(|t| t.id.clone()).collect();
            let mut budget_ids: HashSet<String> =
                current.budgets.iter().map(|b| b.id.clone()).collect();
            let mut bill_ids: HashSet<String> = current
                .recurring_bills
                .iter()
                .map(|b| b.id.clone())
                .collect();
            let mut debt_ids: HashSet<String> =
                current.debts.iter().map(|d| d.id.clone()).collect();
            let mut goal_ids: HashSet<String> =
                current.savings_goals.iter().map(|g| g.id.clone()).collect();

            let mut wallets_added = 0usize;
            let mut all_wallet_ids = existing_wallet_ids.clone();
            for w in imported.wallets {
                if all_wallet_ids.insert(w.id.clone()) {
                    current.wallets.push(w);
                    wallets_added += 1;
                }
            }

            let mut transactions_added = 0usize;
            for tx in imported.transactions {
                if tx_ids.insert(tx.id.clone()) {
                    apply_merge_tx_to_existing_wallets(current, &existing_wallet_ids, &tx);
                    current.transactions.push(tx);
                    transactions_added += 1;
                }
            }

            let mut budgets_added = 0usize;
            for b in imported.budgets {
                let dup_month_cat = current.budgets.iter().any(|eb| {
                    eb.month == b.month && eb.category.eq_ignore_ascii_case(&b.category)
                });
                if !dup_month_cat && budget_ids.insert(b.id.clone()) {
                    current.budgets.push(b);
                    budgets_added += 1;
                }
            }

            let mut bills_added = 0usize;
            for bill in imported.recurring_bills {
                if bill_ids.insert(bill.id.clone()) {
                    current.recurring_bills.push(bill);
                    bills_added += 1;
                }
            }

            let mut debts_added = 0usize;
            for debt in imported.debts {
                if debt_ids.insert(debt.id.clone()) {
                    current.debts.push(debt);
                    debts_added += 1;
                }
            }

            let mut goals_added = 0usize;
            for goal in imported.savings_goals {
                if goal_ids.insert(goal.id.clone()) {
                    current.savings_goals.push(goal);
                    goals_added += 1;
                }
            }

            current.next_id = current.next_id.max(imported.next_id);

            Ok(RestoreSummary {
                mode,
                wallets_added,
                transactions_added,
                budgets_added,
                bills_added,
                debts_added,
                goals_added,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Ekspor Excel Native (.xlsx) menggunakan rust_xlsxwriter
// ---------------------------------------------------------------------------

struct ExcelStyles {
    title: Format,
    section: Format,
    header: Format,
    text: Format,
    text_bold: Format,
    currency: Format,
    currency_bold: Format,
    percent: Format,
}

impl ExcelStyles {
    fn new() -> Self {
        let title = Format::new()
            .set_bold()
            .set_font_size(14)
            .set_font_color(Color::RGB(0x0F172A));
        let section = Format::new()
            .set_bold()
            .set_font_size(11)
            .set_font_color(Color::RGB(0x0F766E));
        let header = Format::new()
            .set_bold()
            .set_font_color(Color::White)
            .set_background_color(Color::RGB(0x0F172A))
            .set_border(FormatBorder::Thin)
            .set_align(FormatAlign::Left);
        let text = Format::new().set_border(FormatBorder::Thin);
        let text_bold = Format::new().set_bold().set_border(FormatBorder::Thin);
        let currency = Format::new()
            .set_num_format("Rp #,##0;[Red]-Rp #,##0")
            .set_border(FormatBorder::Thin)
            .set_align(FormatAlign::Right);
        let currency_bold = Format::new()
            .set_bold()
            .set_num_format("Rp #,##0;[Red]-Rp #,##0")
            .set_border(FormatBorder::Thin)
            .set_align(FormatAlign::Right)
            .set_background_color(Color::RGB(0xF1F5F9));
        let percent = Format::new()
            .set_num_format("0.0%")
            .set_border(FormatBorder::Thin)
            .set_align(FormatAlign::Right);

        Self {
            title,
            section,
            header,
            text,
            text_bold,
            currency,
            currency_bold,
            percent,
        }
    }
}

fn dec_f64(value: Decimal) -> f64 {
    value.to_f64().unwrap_or(0.0)
}

fn write_headers(ws: &mut Worksheet, row: u32, cols: &[&str], fmt: &Format) -> Result<(), FinanceError> {
    for (idx, title) in cols.iter().enumerate() {
        ws.write_string_with_format(row, idx as u16, *title, fmt)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
    }
    Ok(())
}

pub fn export_excel_bytes(
    state: &AppState,
    month: &str,
    today: NaiveDate,
) -> Result<Vec<u8>, FinanceError> {
    let dashboard = compute_dashboard(state, month, today)?;
    let budget_items = compute_budget_report(state, month, today)?;
    let styles = ExcelStyles::new();

    let wallet_names: HashMap<&str, &str> = state
        .wallets
        .iter()
        .map(|w| (w.id.as_str(), w.name.as_str()))
        .collect();

    let mut workbook = Workbook::new();

    // -----------------------------------------------------------------------
    // Sheet 1: Ringkasan
    // -----------------------------------------------------------------------
    {
        let ws = workbook.add_worksheet();
        ws.set_name("Ringkasan")
            .map_err(|e| FinanceError::Excel(e.to_string()))?;

        ws.write_string_with_format(0, 0, "Laporan Keuangan Pribadi (DompetWASM)", &styles.title)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        ws.write_string(1, 0, format!("Periode Bulan: {month}"))
            .map_err(|e| FinanceError::Excel(e.to_string()))?;

        ws.write_string_with_format(3, 0, "Indikator Kesehatan Keuangan", &styles.section)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        write_headers(ws, 4, &["Metrik", "Nilai"], &styles.header)?;

        let kpis = [
            ("Safe-to-Spend (Aman Dibelanjakan)", dashboard.safe_to_spend),
            ("Batas Aman Belanja Harian", dashboard.daily_safe_spend),
            ("Net Worth (Kekayaan Bersih)", dashboard.net_worth),
            ("Total Saldo Likuid", dashboard.total_liquid_balance),
            ("Total Aset (Dompet + Piutang)", dashboard.total_assets),
            ("Total Liabilitas (Utang)", dashboard.total_liabilities),
            ("Tagihan Rutin Belum Dibayar", dashboard.unpaid_bills_total),
            ("Sisa Alokasi Budget Wajib", dashboard.remaining_mandatory_budget),
            ("Sisa Target Tabungan Bulan Ini", dashboard.remaining_monthly_savings_target),
            ("Pemasukan Bulan Ini", dashboard.monthly_income),
            ("Pengeluaran Bulan Ini", dashboard.monthly_expense),
            ("Arus Kas Bersih Bulan Ini", dashboard.monthly_net_cashflow),
        ];

        for (i, (label, val)) in kpis.iter().enumerate() {
            let r = 5 + i as u32;
            ws.write_string_with_format(r, 0, *label, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(r, 1, dec_f64(*val), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
        }

        let wallet_start = 5 + kpis.len() as u32 + 2;
        ws.write_string_with_format(wallet_start, 0, "Saldo Tiap Dompet", &styles.section)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        write_headers(
            ws,
            wallet_start + 1,
            &["Nama Dompet", "Tipe", "Likuid", "Saldo", "Catatan"],
            &styles.header,
        )?;

        let mut row = wallet_start + 2;
        for w in &state.wallets {
            ws.write_string_with_format(row, 0, &w.name, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 1, w.wallet_type.label_id(), &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 2, if w.is_liquid { "Ya" } else { "Tidak" }, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 3, dec_f64(w.balance), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 4, &w.note, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            row += 1;
        }
        ws.write_string_with_format(row, 0, "Total Saldo Dompet", &styles.text_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        ws.write_string_with_format(row, 1, "", &styles.text_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        ws.write_string_with_format(row, 2, "", &styles.text_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        ws.write_number_with_format(row, 3, dec_f64(dashboard.total_wallet_assets), &styles.currency_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        ws.write_string_with_format(row, 4, "", &styles.text_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;

        ws.autofit();
    }

    // -----------------------------------------------------------------------
    // Sheet 2: Riwayat Transaksi
    // -----------------------------------------------------------------------
    {
        let ws = workbook.add_worksheet();
        ws.set_name("Riwayat Transaksi")
            .map_err(|e| FinanceError::Excel(e.to_string()))?;

        write_headers(
            ws,
            0,
            &["Tanggal", "Tipe", "Kategori", "Dompet", "Dompet Tujuan", "Nominal", "Catatan"],
            &styles.header,
        )?;

        let mut sorted: Vec<&Transaction> = state.transactions.iter().collect();
        sorted.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));

        let mut total_income = Decimal::ZERO;
        let mut total_expense = Decimal::ZERO;
        let mut row = 1u32;

        for tx in sorted {
            let from_name = wallet_names.get(tx.wallet_id.as_str()).copied().unwrap_or("-");
            let to_name = tx
                .to_wallet_id
                .as_deref()
                .and_then(|id| wallet_names.get(id).copied())
                .unwrap_or("-");

            match tx.tx_type {
                TransactionType::Income => total_income += tx.amount,
                TransactionType::Expense => total_expense += tx.amount,
                TransactionType::Transfer => {}
            }

            ws.write_string_with_format(row, 0, tx.date.format("%Y-%m-%d").to_string(), &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 1, tx.tx_type.label_id(), &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 2, &tx.category, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 3, from_name, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 4, to_name, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 5, dec_f64(tx.amount), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 6, &tx.note, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            row += 1;
        }

        row += 1;
        ws.write_string_with_format(row, 4, "Total Pemasukan", &styles.text_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        ws.write_number_with_format(row, 5, dec_f64(total_income), &styles.currency_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        row += 1;
        ws.write_string_with_format(row, 4, "Total Pengeluaran", &styles.text_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        ws.write_number_with_format(row, 5, dec_f64(total_expense), &styles.currency_bold)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;

        ws.autofit();
    }

    // -----------------------------------------------------------------------
    // Sheet 3: Anggaran & Target
    // -----------------------------------------------------------------------
    {
        let ws = workbook.add_worksheet();
        ws.set_name("Anggaran & Target")
            .map_err(|e| FinanceError::Excel(e.to_string()))?;

        ws.write_string_with_format(0, 0, format!("Anggaran Bulanan ({month})"), &styles.section)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        write_headers(
            ws,
            1,
            &[
                "Kategori",
                "Wajib",
                "Anggaran Dasar",
                "Rollover",
                "Batas Efektif",
                "Realisasi",
                "Sisa",
                "Pemakaian",
                "Status",
                "Batas Harian",
            ],
            &styles.header,
        )?;

        let mut row = 2u32;
        for item in &budget_items {
            ws.write_string_with_format(row, 0, &item.budget.category, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(
                row,
                1,
                if item.budget.is_mandatory { "Ya" } else { "Opsional" },
                &styles.text,
            )
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 2, dec_f64(item.budget.limit), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(
                row,
                3,
                dec_f64(if item.budget.rollover_enabled {
                    item.budget.rollover_amount
                } else {
                    Decimal::ZERO
                }),
                &styles.currency,
            )
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 4, dec_f64(item.effective_limit), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 5, dec_f64(item.spent), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 6, dec_f64(item.remaining), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 7, dec_f64(item.percent_used) / 100.0, &styles.percent)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 8, item.status.label_id(), &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 9, dec_f64(item.daily_limit), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            row += 1;
        }

        row += 2;
        ws.write_string_with_format(row, 0, "Target Tabungan (Goal Buckets)", &styles.section)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        row += 1;
        write_headers(
            ws,
            row,
            &["Nama Target", "Terkumpul", "Target Total", "Progres", "Target Bulanan", "Tenggat"],
            &styles.header,
        )?;
        row += 1;

        for g in &state.savings_goals {
            let ratio = if g.target_amount > Decimal::ZERO {
                dec_f64(g.current_amount / g.target_amount).min(1.0)
            } else {
                0.0
            };
            let deadline = g
                .deadline
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| "-".to_string());

            ws.write_string_with_format(row, 0, &g.name, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 1, dec_f64(g.current_amount), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 2, dec_f64(g.target_amount), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 3, ratio, &styles.percent)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 4, dec_f64(g.monthly_target), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 5, deadline, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            row += 1;
        }

        ws.autofit();
    }

    // -----------------------------------------------------------------------
    // Sheet 4: Utang & Tagihan
    // -----------------------------------------------------------------------
    {
        let ws = workbook.add_worksheet();
        ws.set_name("Utang & Tagihan")
            .map_err(|e| FinanceError::Excel(e.to_string()))?;

        ws.write_string_with_format(0, 0, "Tagihan & Langganan Berulang", &styles.section)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        write_headers(
            ws,
            1,
            &["Nama Tagihan", "Kategori", "Nominal", "Frekuensi", "Jatuh Tempo", "Dompet", "Status Bulan Ini"],
            &styles.header,
        )?;

        let mut row = 2u32;
        for bill in &state.recurring_bills {
            let wname = wallet_names.get(bill.wallet_id.as_str()).copied().unwrap_or("-");
            let paid_label = if bill.last_paid_month.as_deref() == Some(month) {
                "Sudah Dibayar"
            } else {
                "Belum Dibayar"
            };
            ws.write_string_with_format(row, 0, &bill.name, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 1, &bill.category, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 2, dec_f64(bill.amount), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 3, bill.frequency.label_id(), &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(
                row,
                4,
                bill.next_due_date.format("%Y-%m-%d").to_string(),
                &styles.text,
            )
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 5, wname, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 6, paid_label, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            row += 1;
        }

        row += 2;
        ws.write_string_with_format(row, 0, "Daftar Utang & Piutang", &styles.section)
            .map_err(|e| FinanceError::Excel(e.to_string()))?;
        row += 1;
        write_headers(
            ws,
            row,
            &["Nama Pihak", "Jenis", "Total", "Terbayar", "Sisa", "Jatuh Tempo", "Status", "Catatan"],
            &styles.header,
        )?;
        row += 1;

        for debt in &state.debts {
            let paid = debt.total_amount - debt.remaining_amount;
            let due = debt
                .due_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| "-".to_string());
            let dir_label = match debt.direction {
                DebtDirection::Payable => "Utang (Kewajiban)",
                DebtDirection::Receivable => "Piutang (Tagihan)",
            };

            ws.write_string_with_format(row, 0, &debt.person_name, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 1, dir_label, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 2, dec_f64(debt.total_amount), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 3, dec_f64(paid), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_number_with_format(row, 4, dec_f64(debt.remaining_amount), &styles.currency)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 5, due, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 6, debt.status.label_id(), &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            ws.write_string_with_format(row, 7, &debt.note, &styles.text)
                .map_err(|e| FinanceError::Excel(e.to_string()))?;
            row += 1;
        }

        ws.autofit();
    }

    workbook
        .save_to_buffer()
        .map_err(|e| FinanceError::Excel(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{add_transaction, add_wallet, build_sample_state, month_key};
    use crate::models::{TransactionInput, WalletInput, WalletType};

    #[test]
    fn json_backup_and_restore_overwrite_and_merge() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        assert_eq!(backup_filename(today), "backup-keuangan-2026-12-13.json");

        let sample = build_sample_state(today);
        let json = export_backup_json(&sample, "2026-12-13T10:00:00Z").unwrap();

        // Uji mode Overwrite
        let mut target = AppState::default();
        let ov_summary = import_backup_json(&mut target, &json, RestoreMode::Overwrite).unwrap();
        assert_eq!(ov_summary.wallets_added, sample.wallets.len());
        assert_eq!(target, sample);

        // Uji mode Merge dengan dompet yang sudah ada
        let mut local = AppState::default();
        let w_local = add_wallet(
            &mut local,
            WalletInput {
                id: Some("w-local".into()),
                name: "Dompet Lokal".into(),
                wallet_type: WalletType::Cash,
                balance: Decimal::from(500_000),
                is_liquid: None,
                color: None,
                note: None,
            },
        )
        .unwrap();
        add_transaction(
            &mut local,
            TransactionInput {
                id: Some("tx-local-1".into()),
                date: today,
                tx_type: TransactionType::Expense,
                category: "Jajan".into(),
                wallet_id: w_local.id.clone(),
                to_wallet_id: None,
                amount: Decimal::from(50_000),
                note: None,
            },
        )
        .unwrap();

        // Backup berisi w-local dan tx-local-2 yang baru bagi local
        let mut incoming_state = AppState::default();
        add_wallet(
            &mut incoming_state,
            WalletInput {
                id: Some("w-local".into()),
                name: "Dompet Lokal".into(),
                wallet_type: WalletType::Cash,
                balance: Decimal::from(450_000),
                is_liquid: None,
                color: None,
                note: None,
            },
        )
        .unwrap();
        add_transaction(
            &mut incoming_state,
            TransactionInput {
                id: Some("tx-local-2".into()),
                date: today,
                tx_type: TransactionType::Income,
                category: "Bonus".into(),
                wallet_id: "w-local".into(),
                to_wallet_id: None,
                amount: Decimal::from(100_000),
                note: None,
            },
        )
        .unwrap();
        let incoming_json = export_backup_json(&incoming_state, "2026-12-13T12:00:00Z").unwrap();

        let merge_summary = import_backup_json(&mut local, &incoming_json, RestoreMode::Merge).unwrap();
        assert_eq!(merge_summary.wallets_added, 0);
        assert_eq!(merge_summary.transactions_added, 1);
        // Saldo w-local awalnya 450_000 + 100_000 = 550_000
        assert_eq!(local.wallets[0].balance, Decimal::from(550_000));
    }

    #[test]
    fn export_excel_generates_valid_four_sheet_workbook() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let state = build_sample_state(today);
        let month = month_key(today);
        let bytes = export_excel_bytes(&state, &month, today).unwrap();

        // File .xlsx adalah arsip ZIP yang diawali dengan magic bytes 'PK'
        assert!(bytes.len() > 2000);
        assert_eq!(&bytes[0..2], b"PK");

        // Verifikasi nama ke-4 sheet ada di dalam konten XML workbook.xml (tak terkompresi atau sebagai nama entry)
        let haystack = String::from_utf8_lossy(&bytes);
        assert!(haystack.contains("xl/workbook.xml"));
        assert!(haystack.contains("xl/worksheets/sheet1.xml"));
        assert!(haystack.contains("xl/worksheets/sheet4.xml"));
    }
}
