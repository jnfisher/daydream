// A record being edited on its card: the row as saved, what each input holds as typed, and
// what the record was when the world was last published. The card's parts share one.

import { toShown, toWire } from '../ansi';
import type { Cell, ColumnInfo, Row, TableInfo } from '../api';
import { checkValue } from './problems';

/** A value as an input shows it: escapes as ␛. */
export const shown = (v: Cell | undefined) => (v === null || v === undefined ? '' : toShown(String(v)));

export class Draft {
  readonly table: TableInfo;
  /** The record as the realm has it. */
  row = $state<Row | null>(null);
  /** What each input holds, as typed, by column. */
  edits = $state<Record<string, string>>({});
  /** Grid slots opened to fill, by grid template and number (`Ability #:3`). */
  opened = $state<Record<string, boolean>>({});
  private readonly columns: Map<string, ColumnInfo>;

  constructor(table: TableInfo) {
    this.table = table;
    this.columns = new Map(table.columns.map((c) => [c.name, c]));
  }

  load(row: Row) {
    this.row = row;
    this.edits = Object.fromEntries(Object.entries(row.values).map(([k, v]) => [k, shown(v)]));
    this.opened = {};
  }

  /** The record as it is now, read again after someone else changed it, keeping what was
   * typed into the inputs edited here (so a second Save puts those over the new record). */
  rebase(row: Row) {
    const mine = Object.keys(this.changed());
    const typed = Object.fromEntries(mine.map((c) => [c, this.edits[c]!]));
    this.row = row;
    this.edits = { ...Object.fromEntries(Object.entries(row.values).map(([k, v]) => [k, shown(v)])), ...typed };
  }

  /** What the record held, as read, in each column edited here: a save's `expect`. */
  expected(): Record<string, Cell> {
    return Object.fromEntries(Object.keys(this.changed()).map((c) => [c, this.row?.values[c] ?? null]));
  }

  column(col: string): ColumnInfo | undefined {
    return this.columns.get(col);
  }

  has(col: string): boolean {
    return this.columns.has(col);
  }

  isNumber(col: string): boolean {
    const t = this.columns.get(col)?.type;
    return t === 'long' || t === 'double';
  }

  isKey(col: string): boolean {
    return this.table.key.includes(col);
  }

  /** The input's text. */
  typed(col: string): string {
    return this.edits[col] ?? '';
  }

  set(col: string, text: string) {
    this.edits[col] = text;
  }

  /** The value as the record would hold it: a number column's as a number (0 when blank). */
  get = (col: string): Cell => {
    const t = this.edits[col];
    if (t === undefined) return null;
    if (this.isNumber(col)) {
      const n = Number(t);
      return t.trim() === '' ? 0 : Number.isFinite(n) ? n : t;
    }
    return toWire(t);
  };

  /** Why what an input holds will not do (not a number, more than the field holds, a
   * character the game cannot store), or null when it will. */
  check(col: string): string | null {
    const c = this.columns.get(col);
    if (!c || this.isKey(col) || !(col in this.edits)) return null;
    // text is checked as it is stored: ␛ is ESC
    const typed = this.isNumber(col) ? this.typed(col) : toWire(this.typed(col));
    return checkValue(c, typed, this.table.name === 'Textblocks' && col === 'Data');
  }

  /** The columns whose inputs will not do. */
  get invalid(): string[] {
    return Object.keys(this.edits).filter((col) => this.check(col) !== null);
  }

  /** The value as saved. */
  saved(col: string): Cell {
    return this.row?.values[col] ?? null;
  }

  /** Whether the input holds something other than the saved value. */
  edited(col: string): boolean {
    return !!this.row && col in this.edits && this.typed(col) !== shown(this.row.values[col]);
  }

  /** The edited columns, as the server takes them: a blank number as 0. */
  changed(): Record<string, Cell> {
    const out: Record<string, Cell> = {};
    if (!this.row) return out;
    for (const [col, typed] of Object.entries(this.edits)) {
      if (typed === shown(this.row.values[col])) continue;
      // a blank number is 0, as get() reads it (the server takes no empty number)
      out[col] = this.isNumber(col) ? (typed.trim() === '' ? 0 : typed) : toWire(typed);
    }
    return out;
  }

  get dirty(): boolean {
    return Object.keys(this.changed()).length > 0;
  }

  /** What a column was at the last publish, when it changed since (undefined when not). */
  was(col: string): Cell | undefined {
    const p = this.row?.published;
    return p && 'was' in p ? p.was[col] : undefined;
  }

  /** The record is new since the last publish. */
  get added(): boolean {
    const p = this.row?.published;
    return !!p && 'added' in p;
  }

  /** How many of its columns changed since the last publish. */
  get unpublished(): number {
    const p = this.row?.published;
    return p && 'was' in p ? Object.keys(p.was).length : 0;
  }

  /** Puts the inputs back to the saved record. */
  discard() {
    if (this.row) this.load(this.row);
  }
}
