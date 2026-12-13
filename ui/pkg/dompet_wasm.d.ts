/* tslint:disable */
/* eslint-disable */

/**
 * Mesin utama DompetWASM yang diekspos ke browser via WebAssembly.
 */
export class FinanceApp {
    free(): void;
    [Symbol.dispose](): void;
    add_bill(input: any): any;
    add_debt(input: any): any;
    add_goal(input: any): any;
    add_transaction(input: any): any;
    add_wallet(input: any): any;
    allocate_to_goal(goal_id: string, from_wallet_id: string, amount_str: string, date_str?: string | null): any;
    delete_bill(bill_id: string): void;
    delete_budget(budget_id: string): void;
    delete_debt(debt_id: string): void;
    delete_goal(goal_id: string): void;
    delete_transaction(tx_id: string): void;
    delete_wallet(wallet_id: string): void;
    export_backup_json(): string;
    export_excel(month: string): Uint8Array;
    get_backup_filename(): string;
    get_budget_report(month: string): any;
    /**
     * Mengembalikan bulan berjalan dalam format `YYYY-MM`.
     */
    get_current_month(): string;
    get_dashboard(month: string): any;
    get_excel_filename(month: string): string;
    /**
     * Mengembalikan seluruh state untuk inspeksi cepat di UI.
     */
    get_state(): any;
    /**
     * Mengembalikan tanggal lokal saat ini dalam format `YYYY-MM-DD`.
     */
    get_today(): string;
    import_backup_json(json_str: string, mode: string): any;
    list_bills(): any;
    list_debts(): any;
    list_goals(): any;
    list_transactions(filter: any): any;
    list_wallets(): any;
    load_sample_data(): any;
    constructor();
    pay_bill(bill_id: string, wallet_id?: string | null, pay_date?: string | null): any;
    record_debt_payment(debt_id: string, amount_str: string, wallet_id: string, date_str?: string | null, note?: string | null): any;
    reset_all_data(): void;
    rollover_budgets(from_month: string, to_month: string): number;
    update_transaction(input: any): any;
    update_wallet(input: any): any;
    upsert_budget(input: any): any;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_financeapp_free: (a: number, b: number) => void;
    readonly financeapp_add_bill: (a: number, b: any) => [number, number, number];
    readonly financeapp_add_debt: (a: number, b: any) => [number, number, number];
    readonly financeapp_add_goal: (a: number, b: any) => [number, number, number];
    readonly financeapp_add_transaction: (a: number, b: any) => [number, number, number];
    readonly financeapp_add_wallet: (a: number, b: any) => [number, number, number];
    readonly financeapp_allocate_to_goal: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => [number, number, number];
    readonly financeapp_delete_bill: (a: number, b: number, c: number) => [number, number];
    readonly financeapp_delete_budget: (a: number, b: number, c: number) => [number, number];
    readonly financeapp_delete_debt: (a: number, b: number, c: number) => [number, number];
    readonly financeapp_delete_goal: (a: number, b: number, c: number) => [number, number];
    readonly financeapp_delete_transaction: (a: number, b: number, c: number) => [number, number];
    readonly financeapp_delete_wallet: (a: number, b: number, c: number) => [number, number];
    readonly financeapp_export_backup_json: (a: number) => [number, number, number, number];
    readonly financeapp_export_excel: (a: number, b: number, c: number) => [number, number, number, number];
    readonly financeapp_get_backup_filename: (a: number) => [number, number];
    readonly financeapp_get_budget_report: (a: number, b: number, c: number) => [number, number, number];
    readonly financeapp_get_current_month: (a: number) => [number, number];
    readonly financeapp_get_dashboard: (a: number, b: number, c: number) => [number, number, number];
    readonly financeapp_get_excel_filename: (a: number, b: number, c: number) => [number, number];
    readonly financeapp_get_state: (a: number) => [number, number, number];
    readonly financeapp_get_today: (a: number) => [number, number];
    readonly financeapp_import_backup_json: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly financeapp_list_bills: (a: number) => [number, number, number];
    readonly financeapp_list_debts: (a: number) => [number, number, number];
    readonly financeapp_list_goals: (a: number) => [number, number, number];
    readonly financeapp_list_transactions: (a: number, b: any) => [number, number, number];
    readonly financeapp_list_wallets: (a: number) => [number, number, number];
    readonly financeapp_load_sample_data: (a: number) => [number, number, number];
    readonly financeapp_new: () => number;
    readonly financeapp_pay_bill: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly financeapp_record_debt_payment: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number) => [number, number, number];
    readonly financeapp_reset_all_data: (a: number) => [number, number];
    readonly financeapp_rollover_budgets: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly financeapp_update_transaction: (a: number, b: any) => [number, number, number];
    readonly financeapp_update_wallet: (a: number, b: any) => [number, number, number];
    readonly financeapp_upsert_budget: (a: number, b: any) => [number, number, number];
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
