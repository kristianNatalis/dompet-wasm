use std::collections::BTreeMap;

use chrono::{Datelike, Duration, Local, NaiveDate};
use rust_decimal::Decimal;

use crate::models::{
    AppState, BillFrequency, BillInput, Budget, BudgetInput, BudgetReportItem, BudgetStatus,
    CategoryBreakdown, DashboardSummary, DebtDirection, DebtInput, DebtPayment, DebtRecord,
    DebtStatus, FinanceError, GoalInput, MonthlyTrendPoint, RecurringBill, SavingsGoal,
    Transaction, TransactionFilter, TransactionInput, TransactionType, Wallet, WalletInput,
    WalletType,
};

const ONE_HUNDRED: Decimal = Decimal::from_parts(100, 0, 0, false, 0);
const EIGHTY: Decimal = Decimal::from_parts(80, 0, 0, false, 0);

/// Mengambil tanggal lokal saat ini (bekerja di native dan browser WASM via `chrono::wasmbind`).
pub fn today_date() -> NaiveDate {
    Local::now().date_naive()
}

/// Mengubah `NaiveDate` menjadi kunci bulan `YYYY-MM`.
pub fn month_key(date: NaiveDate) -> String {
    format!("{:04}-{:02}", date.year(), date.month())
}

/// Memvalidasi dan mengurai string bulan berformat `YYYY-MM`.
pub fn parse_month(month: &str) -> Result<(i32, u32), FinanceError> {
    let parts: Vec<&str> = month.trim().split('-').collect();
    if parts.len() != 2 || parts[0].len() != 4 || parts[1].len() != 2 {
        return Err(FinanceError::InvalidInput(format!(
            "Format bulan harus YYYY-MM, diterima: '{month}'"
        )));
    }
    let year = parts[0]
        .parse::<i32>()
        .map_err(|_| FinanceError::InvalidInput(format!("Tahun tidak valid pada '{month}'")))?;
    let m = parts[1]
        .parse::<u32>()
        .map_err(|_| FinanceError::InvalidInput(format!("Bulan tidak valid pada '{month}'")))?;
    if !(1..=12).contains(&m) {
        return Err(FinanceError::InvalidInput(format!(
            "Nomor bulan harus antara 01 dan 12 pada '{month}'"
        )));
    }
    Ok((year, m))
}

/// Menghitung jumlah hari dalam satu bulan kalender.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let Some(first_next) = NaiveDate::from_ymd_opt(next_year, next_month, 1) else {
        return 30;
    };
    first_next
        .pred_opt()
        .map_or(30, |last_day| last_day.day())
}

/// Menghitung tanggal akhir bulan untuk `YYYY-MM`.
pub fn month_end_date(month: &str) -> Result<NaiveDate, FinanceError> {
    let (year, m) = parse_month(month)?;
    let last_day = days_in_month(year, m);
    NaiveDate::from_ymd_opt(year, m, last_day)
        .ok_or_else(|| FinanceError::InvalidInput(format!("Bulan tidak valid: '{month}'")))
}

/// Menghitung sisa hari efektif pada bulan target (minimal 1 untuk menghindari pembagian nol).
pub fn days_remaining_in_month(month: &str, today: NaiveDate) -> Result<u32, FinanceError> {
    let (year, m) = parse_month(month)?;
    let total_days = days_in_month(year, m);
    let current_ym = (today.year(), today.month());
    let target_ym = (year, m);

    let remaining = if target_ym == current_ym {
        total_days.saturating_sub(today.day()) + 1
    } else if target_ym > current_ym {
        total_days
    } else {
        1
    };
    Ok(remaining.max(1))
}

/// Menggeser string bulan `YYYY-MM` sebanyak `delta_months` (boleh negatif).
pub fn shift_month(month: &str, delta_months: i32) -> Result<String, FinanceError> {
    let (year, m) = parse_month(month)?;
    let total = year * 12 + (m as i32 - 1) + delta_months;
    let new_year = total.div_euclid(12);
    let new_month = total.rem_euclid(12) + 1;
    Ok(format!("{new_year:04}-{new_month:02}"))
}

/// Mengubah `YYYY-MM` menjadi label singkat Bahasa Indonesia (contoh: `Des 26`).
pub fn month_short_label_id(month: &str) -> String {
    let Ok((year, m)) = parse_month(month) else {
        return month.to_string();
    };
    const NAMES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    let name = NAMES.get((m - 1) as usize).copied().unwrap_or("?");
    let short_year = year.rem_euclid(100);
    format!("{name} {short_year:02}")
}

/// Menghitung tanggal jatuh tempo berikutnya berdasarkan frekuensi tagihan.
pub fn advance_due_date(current: NaiveDate, due_day: u32, freq: BillFrequency) -> NaiveDate {
    let clamped_day = due_day.clamp(1, 31);
    match freq {
        BillFrequency::Weekly => current + Duration::days(7),
        BillFrequency::Monthly => {
            let (next_year, next_month) = if current.month() == 12 {
                (current.year() + 1, 1)
            } else {
                (current.year(), current.month() + 1)
            };
            let day = clamped_day.min(days_in_month(next_year, next_month));
            NaiveDate::from_ymd_opt(next_year, next_month, day).unwrap_or(current)
        }
        BillFrequency::Yearly => {
            let next_year = current.year() + 1;
            let month = current.month();
            let day = clamped_day.min(days_in_month(next_year, month));
            NaiveDate::from_ymd_opt(next_year, month, day).unwrap_or(current)
        }
    }
}

fn require_non_empty(value: &str, field: &str) -> Result<String, FinanceError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(FinanceError::InvalidInput(format!(
            "{field} tidak boleh kosong"
        )));
    }
    Ok(trimmed.to_string())
}

fn ensure_wallet_exists(wallets: &[Wallet], wallet_id: &str) -> Result<usize, FinanceError> {
    wallets
        .iter()
        .position(|w| w.id == wallet_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Dompet dengan ID '{wallet_id}' tidak ditemukan"))
        })
}

fn apply_tx_to_wallets(
    wallets: &mut [Wallet],
    tx: &Transaction,
    sign: Decimal,
) -> Result<(), FinanceError> {
    let delta = tx.amount * sign;
    match tx.tx_type {
        TransactionType::Income => {
            let idx = ensure_wallet_exists(wallets, &tx.wallet_id)?;
            wallets[idx].balance += delta;
        }
        TransactionType::Expense => {
            let idx = ensure_wallet_exists(wallets, &tx.wallet_id)?;
            wallets[idx].balance -= delta;
        }
        TransactionType::Transfer => {
            let to_id = tx.to_wallet_id.as_deref().ok_or_else(|| {
                FinanceError::InvalidInput("Transaksi transfer wajib memiliki dompet tujuan".into())
            })?;
            if to_id == tx.wallet_id {
                return Err(FinanceError::InvalidInput(
                    "Dompet asal dan tujuan transfer tidak boleh sama".into(),
                ));
            }
            let from_idx = ensure_wallet_exists(wallets, &tx.wallet_id)?;
            let to_idx = ensure_wallet_exists(wallets, to_id)?;
            wallets[from_idx].balance -= delta;
            wallets[to_idx].balance += delta;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Dompet (Wallets)
// ---------------------------------------------------------------------------

pub fn add_wallet(state: &mut AppState, input: WalletInput) -> Result<Wallet, FinanceError> {
    let name = require_non_empty(&input.name, "Nama dompet")?;
    let id = match input.id {
        Some(existing) if !existing.trim().is_empty() => existing,
        _ => state.next_id("w"),
    };
    if state.wallets.iter().any(|w| w.id == id) {
        return Err(FinanceError::Conflict(format!(
            "ID dompet '{id}' sudah terdaftar"
        )));
    }
    let wallet = Wallet {
        id,
        name,
        wallet_type: input.wallet_type,
        balance: input.balance,
        is_liquid: input
            .is_liquid
            .unwrap_or_else(|| input.wallet_type.default_is_liquid()),
        color: input.color.unwrap_or_else(|| "#10b981".to_string()),
        note: input.note.unwrap_or_default().trim().to_string(),
    };
    state.wallets.push(wallet.clone());
    Ok(wallet)
}

pub fn update_wallet(state: &mut AppState, input: WalletInput) -> Result<Wallet, FinanceError> {
    let id = input
        .id
        .as_deref()
        .ok_or_else(|| FinanceError::InvalidInput("ID dompet wajib diisi untuk pembaruan".into()))?;
    let name = require_non_empty(&input.name, "Nama dompet")?;
    let idx = ensure_wallet_exists(&state.wallets, id)?;
    let w = &mut state.wallets[idx];
    w.name = name;
    w.wallet_type = input.wallet_type;
    w.balance = input.balance;
    w.is_liquid = input
        .is_liquid
        .unwrap_or_else(|| input.wallet_type.default_is_liquid());
    if let Some(color) = input.color {
        if !color.trim().is_empty() {
            w.color = color;
        }
    }
    if let Some(note) = input.note {
        w.note = note.trim().to_string();
    }
    Ok(w.clone())
}

pub fn delete_wallet(state: &mut AppState, wallet_id: &str) -> Result<(), FinanceError> {
    let idx = ensure_wallet_exists(&state.wallets, wallet_id)?;
    let used_in_tx = state
        .transactions
        .iter()
        .any(|t| t.wallet_id == wallet_id || t.to_wallet_id.as_deref() == Some(wallet_id));
    if used_in_tx {
        return Err(FinanceError::Conflict(
            "Dompet tidak dapat dihapus karena masih memiliki riwayat transaksi".into(),
        ));
    }
    let used_in_bill = state
        .recurring_bills
        .iter()
        .any(|b| b.wallet_id == wallet_id);
    if used_in_bill {
        return Err(FinanceError::Conflict(
            "Dompet tidak dapat dihapus karena masih tertaut ke tagihan rutin".into(),
        ));
    }
    state.wallets.remove(idx);
    Ok(())
}

// ---------------------------------------------------------------------------
// Transaksi (Transactions)
// ---------------------------------------------------------------------------

fn validate_tx_input(wallets: &[Wallet], input: &TransactionInput) -> Result<Transaction, FinanceError> {
    if input.amount <= Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Nominal transaksi harus lebih besar dari 0".into(),
        ));
    }
    let category = match input.tx_type {
        TransactionType::Transfer => {
            let trimmed = input.category.trim();
            if trimmed.is_empty() {
                "Transfer".to_string()
            } else {
                trimmed.to_string()
            }
        }
        _ => require_non_empty(&input.category, "Kategori transaksi")?,
    };

    ensure_wallet_exists(wallets, &input.wallet_id)?;
    let to_wallet_id = match input.tx_type {
        TransactionType::Transfer => {
            let dest = input.to_wallet_id.as_deref().ok_or_else(|| {
                FinanceError::InvalidInput("Transfer wajib memilih dompet tujuan".into())
            })?;
            if dest == input.wallet_id {
                return Err(FinanceError::InvalidInput(
                    "Dompet asal dan tujuan transfer tidak boleh sama".into(),
                ));
            }
            ensure_wallet_exists(wallets, dest)?;
            Some(dest.to_string())
        }
        _ => None,
    };

    Ok(Transaction {
        id: input.id.clone().unwrap_or_default(),
        date: input.date,
        tx_type: input.tx_type,
        category,
        wallet_id: input.wallet_id.clone(),
        to_wallet_id,
        amount: input.amount,
        note: input.note.as_deref().unwrap_or("").trim().to_string(),
    })
}

pub fn add_transaction(
    state: &mut AppState,
    input: TransactionInput,
) -> Result<Transaction, FinanceError> {
    let mut tx = validate_tx_input(&state.wallets, &input)?;
    if tx.id.trim().is_empty() {
        tx.id = state.next_id("tx");
    } else if state.transactions.iter().any(|t| t.id == tx.id) {
        return Err(FinanceError::Conflict(format!(
            "ID transaksi '{}' sudah terdaftar",
            tx.id
        )));
    }
    apply_tx_to_wallets(&mut state.wallets, &tx, Decimal::ONE)?;
    state.transactions.push(tx.clone());
    Ok(tx)
}

pub fn update_transaction(
    state: &mut AppState,
    input: TransactionInput,
) -> Result<Transaction, FinanceError> {
    let id = input
        .id
        .as_deref()
        .ok_or_else(|| FinanceError::InvalidInput("ID transaksi wajib diisi untuk pembaruan".into()))?;
    let idx = state
        .transactions
        .iter()
        .position(|t| t.id == id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Transaksi dengan ID '{id}' tidak ditemukan"))
        })?;

    let mut new_tx = validate_tx_input(&state.wallets, &input)?;
    new_tx.id = id.to_string();

    let old_tx = state.transactions[idx].clone();
    apply_tx_to_wallets(&mut state.wallets, &old_tx, -Decimal::ONE)?;
    if let Err(err) = apply_tx_to_wallets(&mut state.wallets, &new_tx, Decimal::ONE) {
        // Kembalikan saldo seperti semula bila penerapan transaksi baru gagal
        let _ = apply_tx_to_wallets(&mut state.wallets, &old_tx, Decimal::ONE);
        return Err(err);
    }

    state.transactions[idx] = new_tx.clone();
    Ok(new_tx)
}

pub fn delete_transaction(state: &mut AppState, tx_id: &str) -> Result<(), FinanceError> {
    let idx = state
        .transactions
        .iter()
        .position(|t| t.id == tx_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Transaksi dengan ID '{tx_id}' tidak ditemukan"))
        })?;
    let tx = state.transactions[idx].clone();
    apply_tx_to_wallets(&mut state.wallets, &tx, -Decimal::ONE)?;
    state.transactions.remove(idx);
    Ok(())
}

pub fn filter_transactions(state: &AppState, filter: &TransactionFilter) -> Vec<Transaction> {
    let search_lower = filter
        .search
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let category_filter = filter
        .category
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let mut result: Vec<Transaction> = state
        .transactions
        .iter()
        .filter(|tx| {
            if let Some(start) = filter.start_date {
                if tx.date < start {
                    return false;
                }
            }
            if let Some(end) = filter.end_date {
                if tx.date > end {
                    return false;
                }
            }
            if let Some(tx_type) = filter.tx_type {
                if tx.tx_type != tx_type {
                    return false;
                }
            }
            if let Some(ref cat) = category_filter {
                if tx.category.to_lowercase() != *cat {
                    return false;
                }
            }
            if let Some(ref wid) = filter.wallet_id {
                if !wid.is_empty()
                    && tx.wallet_id != *wid
                    && tx.to_wallet_id.as_deref() != Some(wid.as_str())
                {
                    return false;
                }
            }
            if let Some(ref q) = search_lower {
                let in_note = tx.note.to_lowercase().contains(q);
                let in_cat = tx.category.to_lowercase().contains(q);
                if !in_note && !in_cat {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();

    result.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));
    result
}

// ---------------------------------------------------------------------------
// Zero-Based Budgeting (YNAB)
// ---------------------------------------------------------------------------

pub fn upsert_budget(state: &mut AppState, input: BudgetInput) -> Result<Budget, FinanceError> {
    let category = require_non_empty(&input.category, "Kategori anggaran")?;
    parse_month(&input.month)?;
    if input.limit < Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Batas anggaran tidak boleh bernilai negatif".into(),
        ));
    }

    let existing_idx = if let Some(ref id) = input.id {
        state.budgets.iter().position(|b| b.id == *id)
    } else {
        state.budgets.iter().position(|b| {
            b.month == input.month && b.category.eq_ignore_ascii_case(&category)
        })
    };

    if let Some(idx) = existing_idx {
        let b = &mut state.budgets[idx];
        b.category = category;
        b.month = input.month;
        b.limit = input.limit;
        b.rollover_enabled = input.rollover_enabled;
        if let Some(rollover_amount) = input.rollover_amount {
            b.rollover_amount = rollover_amount;
        }
        b.is_mandatory = input.is_mandatory;
        return Ok(b.clone());
    }

    let id = match input.id {
        Some(existing) if !existing.trim().is_empty() => existing,
        _ => state.next_id("bdg"),
    };
    let budget = Budget {
        id,
        category,
        month: input.month,
        limit: input.limit,
        rollover_enabled: input.rollover_enabled,
        rollover_amount: input.rollover_amount.unwrap_or(Decimal::ZERO),
        is_mandatory: input.is_mandatory,
    };
    state.budgets.push(budget.clone());
    Ok(budget)
}

pub fn delete_budget(state: &mut AppState, budget_id: &str) -> Result<(), FinanceError> {
    let idx = state
        .budgets
        .iter()
        .position(|b| b.id == budget_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Anggaran dengan ID '{budget_id}' tidak ditemukan"))
        })?;
    state.budgets.remove(idx);
    Ok(())
}

pub fn compute_budget_report(
    state: &AppState,
    month: &str,
    today: NaiveDate,
) -> Result<Vec<BudgetReportItem>, FinanceError> {
    let days_remaining = days_remaining_in_month(month, today)?;

    let mut spent_by_cat: BTreeMap<String, Decimal> = BTreeMap::new();
    for tx in &state.transactions {
        if tx.tx_type == TransactionType::Expense && month_key(tx.date) == month {
            let key = tx.category.trim().to_lowercase();
            let entry = spent_by_cat.entry(key).or_insert(Decimal::ZERO);
            *entry += tx.amount;
        }
    }

    let mut items: Vec<BudgetReportItem> = state
        .budgets
        .iter()
        .filter(|b| b.month == month)
        .map(|b| {
            let effective_limit = b.limit
                + if b.rollover_enabled {
                    b.rollover_amount
                } else {
                    Decimal::ZERO
                };
            let spent = spent_by_cat
                .get(&b.category.trim().to_lowercase())
                .copied()
                .unwrap_or(Decimal::ZERO);
            let remaining = effective_limit - spent;
            let percent_used = if effective_limit > Decimal::ZERO {
                ((spent * ONE_HUNDRED) / effective_limit).round_dp(2)
            } else if spent > Decimal::ZERO {
                ONE_HUNDRED
            } else {
                Decimal::ZERO
            };
            let status = if spent > effective_limit {
                BudgetStatus::Overspent
            } else if percent_used >= EIGHTY {
                BudgetStatus::NearLimit
            } else {
                BudgetStatus::Safe
            };
            let daily_limit = if remaining > Decimal::ZERO {
                (remaining / Decimal::from(days_remaining)).round_dp(0)
            } else {
                Decimal::ZERO
            };
            BudgetReportItem {
                budget: b.clone(),
                effective_limit,
                spent,
                remaining,
                percent_used,
                status,
                daily_limit,
            }
        })
        .collect();

    items.sort_by(|a, b| {
        b.budget
            .is_mandatory
            .cmp(&a.budget.is_mandatory)
            .then_with(|| b.percent_used.cmp(&a.percent_used))
            .then_with(|| a.budget.category.cmp(&b.budget.category))
    });
    Ok(items)
}

/// Membawa sisa budget positif dari `from_month` ke `to_month` untuk anggaran yang mengaktifkan rollover.
pub fn rollover_budgets(
    state: &mut AppState,
    from_month: &str,
    to_month: &str,
) -> Result<usize, FinanceError> {
    parse_month(from_month)?;
    parse_month(to_month)?;
    if from_month == to_month {
        return Err(FinanceError::InvalidInput(
            "Bulan asal dan tujuan rollover harus berbeda".into(),
        ));
    }

    let source_report = compute_budget_report(state, from_month, today_date())?;
    let mut updated_count = 0usize;

    for item in source_report {
        if !item.budget.rollover_enabled {
            continue;
        }
        let carry_amount = item.remaining.max(Decimal::ZERO);
        if let Some(target) = state.budgets.iter_mut().find(|b| {
            b.month == to_month && b.category.eq_ignore_ascii_case(&item.budget.category)
        }) {
            target.rollover_enabled = true;
            target.rollover_amount = carry_amount;
            updated_count += 1;
        } else {
            let id = state.next_id("bdg");
            state.budgets.push(Budget {
                id,
                category: item.budget.category,
                month: to_month.to_string(),
                limit: item.budget.limit,
                rollover_enabled: true,
                rollover_amount: carry_amount,
                is_mandatory: item.budget.is_mandatory,
            });
            updated_count += 1;
        }
    }

    Ok(updated_count)
}

// ---------------------------------------------------------------------------
// Tagihan Berulang (Recurring Bills)
// ---------------------------------------------------------------------------

pub fn add_bill(state: &mut AppState, input: BillInput) -> Result<RecurringBill, FinanceError> {
    let name = require_non_empty(&input.name, "Nama tagihan")?;
    let category = require_non_empty(&input.category, "Kategori tagihan")?;
    if input.amount <= Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Nominal tagihan harus lebih besar dari 0".into(),
        ));
    }
    if !(1..=31).contains(&input.due_day) {
        return Err(FinanceError::InvalidInput(
            "Tanggal jatuh tempo harus antara 1 dan 31".into(),
        ));
    }
    ensure_wallet_exists(&state.wallets, &input.wallet_id)?;

    let today = today_date();
    let next_due_date = input.next_due_date.unwrap_or_else(|| {
        let day = input.due_day.min(days_in_month(today.year(), today.month()));
        NaiveDate::from_ymd_opt(today.year(), today.month(), day).unwrap_or(today)
    });

    if let Some(ref existing_id) = input.id {
        if let Some(bill) = state.recurring_bills.iter_mut().find(|b| b.id == *existing_id) {
            bill.name = name;
            bill.category = category;
            bill.amount = input.amount;
            bill.due_day = input.due_day;
            bill.next_due_date = next_due_date;
            bill.frequency = input.frequency;
            bill.wallet_id = input.wallet_id;
            if let Some(active) = input.active {
                bill.active = active;
            }
            return Ok(bill.clone());
        }
    }

    let id = match input.id {
        Some(existing) if !existing.trim().is_empty() => existing,
        _ => state.next_id("bill"),
    };
    let bill = RecurringBill {
        id,
        name,
        category,
        amount: input.amount,
        due_day: input.due_day,
        next_due_date,
        frequency: input.frequency,
        wallet_id: input.wallet_id,
        last_paid_month: None,
        active: input.active.unwrap_or(true),
    };
    state.recurring_bills.push(bill.clone());
    Ok(bill)
}

pub fn delete_bill(state: &mut AppState, bill_id: &str) -> Result<(), FinanceError> {
    let idx = state
        .recurring_bills
        .iter()
        .position(|b| b.id == bill_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Tagihan dengan ID '{bill_id}' tidak ditemukan"))
        })?;
    state.recurring_bills.remove(idx);
    Ok(())
}

pub fn pay_bill(
    state: &mut AppState,
    bill_id: &str,
    wallet_id_override: Option<String>,
    pay_date: NaiveDate,
) -> Result<Transaction, FinanceError> {
    let idx = state
        .recurring_bills
        .iter()
        .position(|b| b.id == bill_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Tagihan dengan ID '{bill_id}' tidak ditemukan"))
        })?;

    let (bill_name, category, amount, default_wallet_id, due_day, next_due_date, frequency) = {
        let b = &state.recurring_bills[idx];
        (
            b.name.clone(),
            b.category.clone(),
            b.amount,
            b.wallet_id.clone(),
            b.due_day,
            b.next_due_date,
            b.frequency,
        )
    };

    let wallet_id = wallet_id_override
        .filter(|w| !w.trim().is_empty())
        .unwrap_or(default_wallet_id);

    let tx = add_transaction(
        state,
        TransactionInput {
            id: None,
            date: pay_date,
            tx_type: TransactionType::Expense,
            category,
            wallet_id,
            to_wallet_id: None,
            amount,
            note: Some(format!("Pembayaran tagihan: {bill_name}")),
        },
    )?;

    let bill = &mut state.recurring_bills[idx];
    bill.last_paid_month = Some(month_key(pay_date));
    bill.next_due_date = advance_due_date(next_due_date, due_day, frequency);
    Ok(tx)
}

// ---------------------------------------------------------------------------
// Utang & Piutang (Debts & Receivables)
// ---------------------------------------------------------------------------

pub fn add_debt(state: &mut AppState, input: DebtInput) -> Result<DebtRecord, FinanceError> {
    let person_name = require_non_empty(&input.person_name, "Nama pihak")?;
    if input.total_amount <= Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Nominal utang/piutang harus lebih besar dari 0".into(),
        ));
    }
    let id = state.next_id("debt");
    let record = DebtRecord {
        id,
        person_name,
        direction: input.direction,
        total_amount: input.total_amount,
        remaining_amount: input.total_amount,
        due_date: input.due_date,
        status: DebtStatus::Open,
        note: input.note.unwrap_or_default().trim().to_string(),
        payments: Vec::new(),
    };
    state.debts.push(record.clone());
    Ok(record)
}

pub fn delete_debt(state: &mut AppState, debt_id: &str) -> Result<(), FinanceError> {
    let idx = state
        .debts
        .iter()
        .position(|d| d.id == debt_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Catatan utang/piutang '{debt_id}' tidak ditemukan"))
        })?;
    state.debts.remove(idx);
    Ok(())
}

pub fn record_debt_payment(
    state: &mut AppState,
    debt_id: &str,
    amount: Decimal,
    wallet_id: &str,
    date: NaiveDate,
    note: Option<String>,
) -> Result<Transaction, FinanceError> {
    if amount <= Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Nominal cicilan harus lebih besar dari 0".into(),
        ));
    }
    ensure_wallet_exists(&state.wallets, wallet_id)?;

    let idx = state
        .debts
        .iter()
        .position(|d| d.id == debt_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Catatan utang/piutang '{debt_id}' tidak ditemukan"))
        })?;

    if state.debts[idx].status == DebtStatus::Settled
        || state.debts[idx].remaining_amount <= Decimal::ZERO
    {
        return Err(FinanceError::Conflict(
            "Catatan ini sudah berstatus Lunas".into(),
        ));
    }
    if amount > state.debts[idx].remaining_amount {
        return Err(FinanceError::InvalidInput(
            "Nominal pembayaran melebihi sisa utang/piutang".into(),
        ));
    }

    let (direction, person_name) = (
        state.debts[idx].direction,
        state.debts[idx].person_name.clone(),
    );
    let (tx_type, category, default_note) = match direction {
        DebtDirection::Payable => (
            TransactionType::Expense,
            "Pembayaran Utang".to_string(),
            format!("Cicilan utang ke {person_name}"),
        ),
        DebtDirection::Receivable => (
            TransactionType::Income,
            "Penerimaan Piutang".to_string(),
            format!("Pelunasan piutang dari {person_name}"),
        ),
    };

    let clean_note = note
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or(default_note);

    let tx = add_transaction(
        state,
        TransactionInput {
            id: None,
            date,
            tx_type,
            category,
            wallet_id: wallet_id.to_string(),
            to_wallet_id: None,
            amount,
            note: Some(clean_note.clone()),
        },
    )?;

    let pay_id = state.next_id("pay");
    let debt = &mut state.debts[idx];
    debt.remaining_amount -= amount;
    if debt.remaining_amount == Decimal::ZERO {
        debt.status = DebtStatus::Settled;
    }
    debt.payments.push(DebtPayment {
        id: pay_id,
        date,
        amount,
        wallet_id: wallet_id.to_string(),
        note: clean_note,
    });

    Ok(tx)
}

// ---------------------------------------------------------------------------
// Target Tabungan (Savings Goals)
// ---------------------------------------------------------------------------

pub fn add_goal(state: &mut AppState, input: GoalInput) -> Result<SavingsGoal, FinanceError> {
    let name = require_non_empty(&input.name, "Nama target tabungan")?;
    if input.target_amount <= Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Target nominal tabungan harus lebih besar dari 0".into(),
        ));
    }
    if input.monthly_target < Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Target bulanan tidak boleh negatif".into(),
        ));
    }
    let current_amount = input.current_amount.unwrap_or(Decimal::ZERO);
    if current_amount < Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Saldo tabungan awal tidak boleh negatif".into(),
        ));
    }
    if let Some(ref wid) = input.wallet_id {
        if !wid.trim().is_empty() {
            ensure_wallet_exists(&state.wallets, wid)?;
        }
    }

    let id = state.next_id("goal");
    let goal = SavingsGoal {
        id,
        name,
        target_amount: input.target_amount,
        current_amount,
        monthly_target: input.monthly_target,
        contributed_this_month: Decimal::ZERO,
        last_contribution_month: None,
        deadline: input.deadline,
        wallet_id: input.wallet_id.filter(|w| !w.trim().is_empty()),
        note: input.note.unwrap_or_default().trim().to_string(),
    };
    state.savings_goals.push(goal.clone());
    Ok(goal)
}

pub fn delete_goal(state: &mut AppState, goal_id: &str) -> Result<(), FinanceError> {
    let idx = state
        .savings_goals
        .iter()
        .position(|g| g.id == goal_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Target tabungan '{goal_id}' tidak ditemukan"))
        })?;
    state.savings_goals.remove(idx);
    Ok(())
}

pub fn allocate_to_goal(
    state: &mut AppState,
    goal_id: &str,
    from_wallet_id: &str,
    amount: Decimal,
    date: NaiveDate,
) -> Result<Transaction, FinanceError> {
    if amount <= Decimal::ZERO {
        return Err(FinanceError::InvalidInput(
            "Nominal alokasi tabungan harus lebih besar dari 0".into(),
        ));
    }
    ensure_wallet_exists(&state.wallets, from_wallet_id)?;

    let idx = state
        .savings_goals
        .iter()
        .position(|g| g.id == goal_id)
        .ok_or_else(|| {
            FinanceError::NotFound(format!("Target tabungan '{goal_id}' tidak ditemukan"))
        })?;

    let (goal_name, target_wallet_id) = (
        state.savings_goals[idx].name.clone(),
        state.savings_goals[idx].wallet_id.clone(),
    );

    let (tx_type, to_wallet_id) = match target_wallet_id {
        Some(dest) if dest != from_wallet_id => (TransactionType::Transfer, Some(dest)),
        _ => (TransactionType::Expense, None),
    };

    let tx = add_transaction(
        state,
        TransactionInput {
            id: None,
            date,
            tx_type,
            category: "Tabungan".to_string(),
            wallet_id: from_wallet_id.to_string(),
            to_wallet_id,
            amount,
            note: Some(format!("Alokasi tabungan: {goal_name}")),
        },
    )?;

    let ym = month_key(date);
    let goal = &mut state.savings_goals[idx];
    goal.current_amount += amount;
    if goal.last_contribution_month.as_deref() == Some(ym.as_str()) {
        goal.contributed_this_month += amount;
    } else {
        goal.contributed_this_month = amount;
        goal.last_contribution_month = Some(ym);
    }

    Ok(tx)
}

// ---------------------------------------------------------------------------
// Dashboard Ringkasan (PocketGuard + Monarch Money)
// ---------------------------------------------------------------------------

pub fn compute_dashboard(
    state: &AppState,
    month: &str,
    today: NaiveDate,
) -> Result<DashboardSummary, FinanceError> {
    let end_of_month = month_end_date(month)?;
    let days_remaining = days_remaining_in_month(month, today)?;

    let total_liquid_balance: Decimal = state
        .wallets
        .iter()
        .filter(|w| w.is_liquid)
        .map(|w| w.balance)
        .sum();
    let total_wallet_assets: Decimal = state.wallets.iter().map(|w| w.balance).sum();

    let total_receivables: Decimal = state
        .debts
        .iter()
        .filter(|d| d.direction == DebtDirection::Receivable && d.status == DebtStatus::Open)
        .map(|d| d.remaining_amount)
        .sum();
    let total_liabilities: Decimal = state
        .debts
        .iter()
        .filter(|d| d.direction == DebtDirection::Payable && d.status == DebtStatus::Open)
        .map(|d| d.remaining_amount)
        .sum();

    let total_assets = total_wallet_assets + total_receivables;
    let net_worth = total_assets - total_liabilities;

    let unpaid_bills_total: Decimal = state
        .recurring_bills
        .iter()
        .filter(|b| {
            b.active
                && b.last_paid_month.as_deref() != Some(month)
                && b.next_due_date <= end_of_month
        })
        .map(|b| b.amount)
        .sum();

    let budget_items = compute_budget_report(state, month, today)?;
    let remaining_mandatory_budget: Decimal = budget_items
        .iter()
        .filter(|item| item.budget.is_mandatory)
        .map(|item| item.remaining.max(Decimal::ZERO))
        .sum();

    let remaining_monthly_savings_target: Decimal = state
        .savings_goals
        .iter()
        .filter(|g| g.current_amount < g.target_amount && g.monthly_target > Decimal::ZERO)
        .map(|g| {
            let contributed = if g.last_contribution_month.as_deref() == Some(month) {
                g.contributed_this_month
            } else {
                Decimal::ZERO
            };
            let monthly_rem = (g.monthly_target - contributed).max(Decimal::ZERO);
            let total_rem = (g.target_amount - g.current_amount).max(Decimal::ZERO);
            monthly_rem.min(total_rem)
        })
        .sum();

    let safe_to_spend = total_liquid_balance
        - unpaid_bills_total
        - remaining_mandatory_budget
        - remaining_monthly_savings_target;

    let daily_safe_spend = if safe_to_spend > Decimal::ZERO {
        (safe_to_spend / Decimal::from(days_remaining)).round_dp(0)
    } else {
        Decimal::ZERO
    };

    let mut monthly_income = Decimal::ZERO;
    let mut monthly_expense = Decimal::ZERO;
    let mut cat_totals: BTreeMap<String, Decimal> = BTreeMap::new();

    for tx in &state.transactions {
        if month_key(tx.date) == month {
            match tx.tx_type {
                TransactionType::Income => monthly_income += tx.amount,
                TransactionType::Expense => {
                    monthly_expense += tx.amount;
                    let entry = cat_totals.entry(tx.category.clone()).or_insert(Decimal::ZERO);
                    *entry += tx.amount;
                }
                TransactionType::Transfer => {}
            }
        }
    }

    let mut monthly_trend = Vec::with_capacity(6);
    for offset in -5..=0 {
        let m = shift_month(month, offset)?;
        let mut inc = Decimal::ZERO;
        let mut exp = Decimal::ZERO;
        for tx in &state.transactions {
            if month_key(tx.date) == m {
                match tx.tx_type {
                    TransactionType::Income => inc += tx.amount,
                    TransactionType::Expense => exp += tx.amount,
                    TransactionType::Transfer => {}
                }
            }
        }
        monthly_trend.push(MonthlyTrendPoint {
            label: month_short_label_id(&m),
            month: m,
            income: inc,
            expense: exp,
        });
    }

    let mut expense_by_category: Vec<CategoryBreakdown> = cat_totals
        .into_iter()
        .map(|(category, total)| {
            let percent = if monthly_expense > Decimal::ZERO {
                ((total * ONE_HUNDRED) / monthly_expense).round_dp(1)
            } else {
                Decimal::ZERO
            };
            CategoryBreakdown {
                category,
                total,
                percent,
            }
        })
        .collect();
    expense_by_category.sort_by_key(|a| std::cmp::Reverse(a.total));

    Ok(DashboardSummary {
        month: month.to_string(),
        days_remaining,
        safe_to_spend,
        daily_safe_spend,
        total_liquid_balance,
        unpaid_bills_total,
        remaining_mandatory_budget,
        remaining_monthly_savings_target,
        net_worth,
        total_assets,
        total_wallet_assets,
        total_receivables,
        total_liabilities,
        monthly_income,
        monthly_expense,
        monthly_net_cashflow: monthly_income - monthly_expense,
        monthly_trend,
        expense_by_category,
    })
}

// ---------------------------------------------------------------------------
// Data Contoh (Demo Mode)
// ---------------------------------------------------------------------------

fn dec(val: i64) -> Decimal {
    Decimal::from(val)
}

fn date_in_month(month: &str, day: u32) -> NaiveDate {
    let (year, m) = parse_month(month).unwrap_or((2026, 12));
    let clamped = day.clamp(1, days_in_month(year, m));
    NaiveDate::from_ymd_opt(year, m, clamped).unwrap_or_else(today_date)
}

/// Menghasilkan state demo lengkap berbahasa Indonesia yang terjangkar pada tanggal `today`.
pub fn build_sample_state(today: NaiveDate) -> AppState {
    let mut state = AppState::default();
    let cur_month = month_key(today);
    let prev_1 = shift_month(&cur_month, -1).unwrap_or_else(|_| cur_month.clone());
    let prev_2 = shift_month(&cur_month, -2).unwrap_or_else(|_| cur_month.clone());
    let prev_3 = shift_month(&cur_month, -3).unwrap_or_else(|_| cur_month.clone());

    // 1. Dompet awal (saldo akan diperbarui otomatis oleh transaksi di bawah,
    //    sehingga saldo awal = modal dasar historis sebelum transaksi sampel).
    let w_bank = add_wallet(
        &mut state,
        WalletInput {
            id: None,
            name: "BCA Utama".into(),
            wallet_type: WalletType::Bank,
            balance: dec(4_500_000),
            is_liquid: Some(true),
            color: Some("#3b82f6".into()),
            note: Some("Rekening gaji & operasional harian".into()),
        },
    )
    .map(|w| w.id)
    .unwrap_or_default();

    let w_ewallet = add_wallet(
        &mut state,
        WalletInput {
            id: None,
            name: "GoPay & QRIS".into(),
            wallet_type: WalletType::EWallet,
            balance: dec(450_000),
            is_liquid: Some(true),
            color: Some("#06b6d4".into()),
            note: Some("Pembayaran transportasi & jajan cepat".into()),
        },
    )
    .map(|w| w.id)
    .unwrap_or_default();

    let w_cash = add_wallet(
        &mut state,
        WalletInput {
            id: None,
            name: "Dompet Tunai".into(),
            wallet_type: WalletType::Cash,
            balance: dec(350_000),
            is_liquid: Some(true),
            color: Some("#10b981".into()),
            note: Some("Uang tunai harian".into()),
        },
    )
    .map(|w| w.id)
    .unwrap_or_default();

    let w_invest = add_wallet(
        &mut state,
        WalletInput {
            id: None,
            name: "Bibit Reksa Dana".into(),
            wallet_type: WalletType::SavingsInvestment,
            balance: dec(22_000_000),
            is_liquid: Some(false),
            color: Some("#8b5cf6".into()),
            note: Some("Dana darurat & investasi jangka menengah".into()),
        },
    )
    .map(|w| w.id)
    .unwrap_or_default();

    // 2. Riwayat transaksi multi-bulan untuk grafik tren & realisasi anggaran
    let sample_txs = [
        (prev_3.as_str(), 1, TransactionType::Income, "Gaji", &w_bank, None, 13_500_000, "Gaji bulanan"),
        (prev_3.as_str(), 4, TransactionType::Expense, "Tempat Tinggal", &w_bank, None, 2_500_000, "Sewa kos & IPL"),
        (prev_3.as_str(), 12, TransactionType::Expense, "Makanan & Minuman", &w_ewallet, None, 2_100_000, "Makan harian & kopi"),
        (prev_3.as_str(), 20, TransactionType::Expense, "Transportasi", &w_ewallet, None, 750_000, "Commuter & bensin"),
        (prev_2.as_str(), 1, TransactionType::Income, "Gaji", &w_bank, None, 13_500_000, "Gaji bulanan"),
        (prev_2.as_str(), 5, TransactionType::Expense, "Tempat Tinggal", &w_bank, None, 2_500_000, "Sewa kos"),
        (prev_2.as_str(), 14, TransactionType::Expense, "Makanan & Minuman", &w_ewallet, None, 2_350_000, "Belanja bahan & makan luar"),
        (prev_2.as_str(), 18, TransactionType::Expense, "Hiburan", &w_ewallet, None, 950_000, "Nonton & langganan"),
        (prev_1.as_str(), 1, TransactionType::Income, "Gaji", &w_bank, None, 14_000_000, "Gaji bulanan"),
        (prev_1.as_str(), 2, TransactionType::Income, "Freelance", &w_bank, None, 2_200_000, "Proyek desain UI"),
        (prev_1.as_str(), 5, TransactionType::Expense, "Tempat Tinggal", &w_bank, None, 2_500_000, "Sewa kos"),
        (prev_1.as_str(), 11, TransactionType::Expense, "Makanan & Minuman", &w_ewallet, None, 2_250_000, "Groceries & makan siang"),
        (prev_1.as_str(), 19, TransactionType::Transfer, "Transfer", &w_bank, Some(w_invest.clone()), 2_000_000, "Topup reksa dana"),
        (cur_month.as_str(), 1, TransactionType::Income, "Gaji", &w_bank, None, 14_500_000, "Gaji bulan berjalan"),
        (cur_month.as_str(), 2, TransactionType::Income, "Bonus & Proyek", &w_bank, None, 1_850_000, "Insentif kuartal"),
        (cur_month.as_str(), 3, TransactionType::Transfer, "Isi Saldo", &w_bank, Some(w_ewallet.clone()), 2_500_000, "Topup GoPay bulanan"),
        (cur_month.as_str(), 4, TransactionType::Expense, "Tempat Tinggal", &w_bank, None, 2_500_000, "Sewa tempat tinggal"),
        (cur_month.as_str(), 6, TransactionType::Expense, "Makanan & Minuman", &w_ewallet, None, 1_450_000, "Belanja dapur & katering"),
        (cur_month.as_str(), 8, TransactionType::Expense, "Makanan & Minuman", &w_cash, None, 680_000, "Makan siang & kopi"),
        (cur_month.as_str(), 9, TransactionType::Expense, "Transportasi", &w_ewallet, None, 540_000, "Ojek online & tol"),
        (cur_month.as_str(), 10, TransactionType::Expense, "Hiburan", &w_ewallet, None, 690_000, "Konser & buku"),
        (cur_month.as_str(), 11, TransactionType::Expense, "Kesehatan", &w_bank, None, 320_000, "Vitamin & cek lab"),
    ];

    for (ym, day, tx_type, cat, wid, to_wid, amt, note) in sample_txs {
        let _ = add_transaction(
            &mut state,
            TransactionInput {
                id: None,
                date: date_in_month(ym, day),
                tx_type,
                category: cat.into(),
                wallet_id: wid.clone(),
                to_wallet_id: to_wid,
                amount: dec(amt),
                note: Some(note.into()),
            },
        );
    }

    // 3. Anggaran YNAB (mencakup status Aman, Hampir Habis, Overspent, dan Rollover)
    let sample_budgets = [
        ("Makanan & Minuman", 2_500_000, true, 150_000, true),
        ("Tempat Tinggal", 2_600_000, false, 0, true),
        ("Transportasi", 900_000, true, 100_000, true),
        ("Hiburan", 600_000, false, 0, false),
        ("Kesehatan", 700_000, true, 0, true),
    ];
    for (cat, limit, rollover, roll_amt, mandatory) in sample_budgets {
        let _ = upsert_budget(
            &mut state,
            BudgetInput {
                id: None,
                category: cat.into(),
                month: cur_month.clone(),
                limit: dec(limit),
                rollover_enabled: rollover,
                rollover_amount: Some(dec(roll_amt)),
                is_mandatory: mandatory,
            },
        );
    }

    // 4. Tagihan Berulang (Rocket Money)
    let next_due_20 = date_in_month(&cur_month, 20);
    let next_due_25 = date_in_month(&cur_month, 25);
    let next_due_28 = date_in_month(&cur_month, 28);
    let _ = add_bill(
        &mut state,
        BillInput {
            id: None,
            name: "Internet Fiber Biznet".into(),
            category: "Utilitas".into(),
            amount: dec(375_000),
            due_day: 20,
            next_due_date: Some(next_due_20),
            frequency: BillFrequency::Monthly,
            wallet_id: w_bank.clone(),
            active: Some(true),
        },
    );
    let _ = add_bill(
        &mut state,
        BillInput {
            id: None,
            name: "Token Listrik PLN".into(),
            category: "Utilitas".into(),
            amount: dec(450_000),
            due_day: 25,
            next_due_date: Some(next_due_25),
            frequency: BillFrequency::Monthly,
            wallet_id: w_bank.clone(),
            active: Some(true),
        },
    );
    let _ = add_bill(
        &mut state,
        BillInput {
            id: None,
            name: "Cloud & Streaming Bundle".into(),
            category: "Hiburan".into(),
            amount: dec(189_000),
            due_day: 28,
            next_due_date: Some(next_due_28),
            frequency: BillFrequency::Monthly,
            wallet_id: w_ewallet.clone(),
            active: Some(true),
        },
    );

    // 5. Utang & Piutang
    if let Ok(d1) = add_debt(
        &mut state,
        DebtInput {
            person_name: "Budi Santoso".into(),
            direction: DebtDirection::Receivable,
            total_amount: dec(1_500_000),
            due_date: Some(date_in_month(&cur_month, 27)),
            note: Some("Talangan tiket perjalanan kerja".into()),
        },
    ) {
        let _ = record_debt_payment(
            &mut state,
            &d1.id,
            dec(500_000),
            &w_bank,
            date_in_month(&cur_month, 7),
            Some("Cicilan pertama dari Budi".into()),
        );
    }

    let _ = add_debt(
        &mut state,
        DebtInput {
            person_name: "Cicilan Laptop Kantor".into(),
            direction: DebtDirection::Payable,
            total_amount: dec(3_600_000),
            due_date: Some(date_in_month(&cur_month, 29)),
            note: Some("Sisa cicilan 0% perangkat kerja".into()),
        },
    );

    if let Ok(d3) = add_debt(
        &mut state,
        DebtInput {
            person_name: "Siti Aminah".into(),
            direction: DebtDirection::Receivable,
            total_amount: dec(400_000),
            due_date: Some(date_in_month(&cur_month, 10)),
            note: Some("Patungan makan tim".into()),
        },
    ) {
        let _ = record_debt_payment(
            &mut state,
            &d3.id,
            dec(400_000),
            &w_ewallet,
            date_in_month(&cur_month, 10),
            Some("Lunas transfer QRIS".into()),
        );
    }

    // 6. Target Tabungan
    if let Ok(g1) = add_goal(
        &mut state,
        GoalInput {
            name: "Dana Darurat 6 Bulan".into(),
            target_amount: dec(36_000_000),
            current_amount: Some(dec(22_500_000)),
            monthly_target: dec(2_000_000),
            deadline: Some(date_in_month(&shift_month(&cur_month, 7).unwrap_or_else(|_| cur_month.clone()), 28)),
            wallet_id: Some(w_invest.clone()),
            note: Some("Cadangan likuid darurat keluarga".into()),
        },
    ) {
        let _ = allocate_to_goal(
            &mut state,
            &g1.id,
            &w_bank,
            dec(1_000_000),
            date_in_month(&cur_month, 5),
        );
    }

    let _ = add_goal(
        &mut state,
        GoalInput {
            name: "Liburan Akhir Tahun".into(),
            target_amount: dec(10_000_000),
            current_amount: Some(dec(4_200_000)),
            monthly_target: dec(1_250_000),
            deadline: Some(date_in_month(&shift_month(&cur_month, 5).unwrap_or_else(|_| cur_month.clone()), 15)),
            wallet_id: Some(w_invest),
            note: Some("Tiket & akomodasi keluarga".into()),
        },
    );

    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_precision_has_no_floating_point_drift() {
        let mut state = AppState::default();
        let w = add_wallet(
            &mut state,
            WalletInput {
                id: None,
                name: "Uji Presisi".into(),
                wallet_type: WalletType::Bank,
                balance: Decimal::new(10, 2), // 0.10
                is_liquid: None,
                color: None,
                note: None,
            },
        )
        .unwrap();
        add_transaction(
            &mut state,
            TransactionInput {
                id: None,
                date: NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
                tx_type: TransactionType::Income,
                category: "Bonus".into(),
                wallet_id: w.id.clone(),
                to_wallet_id: None,
                amount: Decimal::new(20, 2), // 0.20
                note: None,
            },
        )
        .unwrap();
        assert_eq!(state.wallets[0].balance, Decimal::new(30, 2)); // tepat 0.30
    }

    #[test]
    fn transaction_crud_updates_wallet_balances_accurately() {
        let mut state = AppState::default();
        let cash = add_wallet(
            &mut state,
            WalletInput {
                id: None,
                name: "Tunai".into(),
                wallet_type: WalletType::Cash,
                balance: dec(1_000_000),
                is_liquid: None,
                color: None,
                note: None,
            },
        )
        .unwrap();
        let bank = add_wallet(
            &mut state,
            WalletInput {
                id: None,
                name: "Bank".into(),
                wallet_type: WalletType::Bank,
                balance: dec(5_000_000),
                is_liquid: None,
                color: None,
                note: None,
            },
        )
        .unwrap();

        let tx = add_transaction(
            &mut state,
            TransactionInput {
                id: None,
                date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                tx_type: TransactionType::Transfer,
                category: "Transfer".into(),
                wallet_id: bank.id.clone(),
                to_wallet_id: Some(cash.id.clone()),
                amount: dec(500_000),
                note: None,
            },
        )
        .unwrap();

        assert_eq!(state.wallets[0].balance, dec(1_500_000));
        assert_eq!(state.wallets[1].balance, dec(4_500_000));

        // Ubah menjadi pengeluaran 200.000 dari Bank
        update_transaction(
            &mut state,
            TransactionInput {
                id: Some(tx.id.clone()),
                date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                tx_type: TransactionType::Expense,
                category: "Makan".into(),
                wallet_id: bank.id,
                to_wallet_id: None,
                amount: dec(200_000),
                note: None,
            },
        )
        .unwrap();

        assert_eq!(state.wallets[0].balance, dec(1_000_000));
        assert_eq!(state.wallets[1].balance, dec(4_800_000));

        delete_transaction(&mut state, &tx.id).unwrap();
        assert_eq!(state.wallets[1].balance, dec(5_000_000));
    }

    #[test]
    fn budget_thresholds_rollover_and_daily_limit() {
        let mut state = AppState::default();
        let w = add_wallet(
            &mut state,
            WalletInput {
                id: None,
                name: "Dompet".into(),
                wallet_type: WalletType::EWallet,
                balance: dec(5_000_000),
                is_liquid: None,
                color: None,
                note: None,
            },
        )
        .unwrap();

        upsert_budget(
            &mut state,
            BudgetInput {
                id: None,
                category: "Makan".into(),
                month: "2026-12".into(),
                limit: dec(1_000_000),
                rollover_enabled: true,
                rollover_amount: Some(dec(200_000)),
                is_mandatory: true,
            },
        )
        .unwrap();

        add_transaction(
            &mut state,
            TransactionInput {
                id: None,
                date: NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
                tx_type: TransactionType::Expense,
                category: "Makan".into(),
                wallet_id: w.id,
                to_wallet_id: None,
                amount: dec(960_000), // 960k / 1.2M = 80% -> Hampir Habis
                note: None,
            },
        )
        .unwrap();

        let today = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let report = compute_budget_report(&state, "2026-12", today).unwrap();
        assert_eq!(report[0].effective_limit, dec(1_200_000));
        assert_eq!(report[0].remaining, dec(240_000));
        assert_eq!(report[0].status, BudgetStatus::NearLimit);
        // Sisa hari Des 13..31 = 19 hari -> 240_000 / 19 = 12_632
        assert_eq!(report[0].daily_limit, dec(12_632));

        let carried = rollover_budgets(&mut state, "2026-12", "2027-01").unwrap();
        assert_eq!(carried, 1);
        let jan = compute_budget_report(&state, "2027-01", today).unwrap();
        assert_eq!(jan[0].budget.rollover_amount, dec(240_000));
    }

    #[test]
    fn pay_bill_and_debt_auto_settle_and_dashboard_formulas() {
        let mut state = AppState::default();
        let today = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let w = add_wallet(
            &mut state,
            WalletInput {
                id: None,
                name: "BCA".into(),
                wallet_type: WalletType::Bank,
                balance: dec(10_000_000),
                is_liquid: Some(true),
                color: None,
                note: None,
            },
        )
        .unwrap();

        let bill = add_bill(
            &mut state,
            BillInput {
                id: None,
                name: "Listrik".into(),
                category: "Utilitas".into(),
                amount: dec(500_000),
                due_day: 20,
                next_due_date: Some(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()),
                frequency: BillFrequency::Monthly,
                wallet_id: w.id.clone(),
                active: Some(true),
            },
        )
        .unwrap();

        upsert_budget(
            &mut state,
            BudgetInput {
                id: None,
                category: "Makan".into(),
                month: "2026-12".into(),
                limit: dec(2_000_000),
                rollover_enabled: false,
                rollover_amount: None,
                is_mandatory: true,
            },
        )
        .unwrap();

        add_goal(
            &mut state,
            GoalInput {
                name: "Dana Darurat".into(),
                target_amount: dec(10_000_000),
                current_amount: Some(dec(1_000_000)),
                monthly_target: dec(1_500_000),
                deadline: None,
                wallet_id: None,
                note: None,
            },
        )
        .unwrap();

        let debt = add_debt(
            &mut state,
            DebtInput {
                person_name: "Andi".into(),
                direction: DebtDirection::Payable,
                total_amount: dec(1_000_000),
                due_date: None,
                note: None,
            },
        )
        .unwrap();

        let dash_before = compute_dashboard(&state, "2026-12", today).unwrap();
        // Safe-to-Spend = 10M - 500k (bill) - 2M (mandatory) - 1.5M (goal) = 6M
        assert_eq!(dash_before.safe_to_spend, dec(6_000_000));
        // Net Worth = 10M - 1M = 9M
        assert_eq!(dash_before.net_worth, dec(9_000_000));

        // Bayar tagihan
        pay_bill(&mut state, &bill.id, None, today).unwrap();
        assert_eq!(state.wallets[0].balance, dec(9_500_000));
        assert_eq!(
            state.recurring_bills[0].next_due_date,
            NaiveDate::from_ymd_opt(2027, 1, 20).unwrap()
        );

        // Cicil utang 2 kali hingga lunas otomatis
        record_debt_payment(&mut state, &debt.id, dec(400_000), &w.id, today, None).unwrap();
        assert_eq!(state.debts[0].status, DebtStatus::Open);
        assert_eq!(state.debts[0].remaining_amount, dec(600_000));

        record_debt_payment(&mut state, &debt.id, dec(600_000), &w.id, today, None).unwrap();
        assert_eq!(state.debts[0].status, DebtStatus::Settled);
        assert_eq!(state.debts[0].remaining_amount, Decimal::ZERO);
    }
}
