// The server's JSON API, for setting a world up and reading back what the UI did. The same
// routes the UI calls (web/src/api.ts); add more here as tests need them.
export type Cell = string | number | boolean | null;
export type Key = Cell[];

export interface Row {
  table: string;
  key: Key;
  values: Record<string, Cell>;
  published?: { added: true } | { was: Record<string, Cell> } | null;
}
export interface Change {
  stem: string;
  id: number;
  table: string | null;
  how: 'added' | 'changed' | 'deleted';
  what: string;
  name: string | null;
  members: string[];
  labels: string[] | null;
}
export interface Step {
  step: number;
  at: number;
  label: string;
  records: number;
  state: 'done' | 'undone' | 'too_big';
}
export interface TableInfo {
  name: string;
  key: string[];
  columns: { name: string; type: string }[];
  [more: string]: unknown;
}

/** A game the picker lists (web/src/games.ts). */
export interface Game {
  id: string;
  kind: 'wcc' | 'db' | 'silvermere';
  label: string;
  /** Its folder or database. */
  location: string;
  found_by: string;
  live: boolean;
  copy: { dir: string; pulled: string } | null;
  current: boolean;
}
export interface GameListing {
  current: { id?: string; kind?: Game['kind']; label?: string; location?: string; realm_dir: string } | null;
  games: Game[];
  looked: unknown[];
  custom: boolean;
  workspace: string;
}

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

const k = (key: Key) => `?key=${encodeURIComponent(JSON.stringify(key))}`;
const t = (table: string) => `/api/tables/${encodeURIComponent(table)}`;

export class Api {
  constructor(readonly url: string) {}

  async call<T = any>(method: string, route: string, body?: unknown): Promise<T> {
    const res = await fetch(this.url + route, {
      method,
      headers: body === undefined ? {} : { 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await res.text();
    let json: any = null;
    try {
      json = text ? JSON.parse(text) : null;
    } catch {
      // not JSON
    }
    if (!res.ok) throw new ApiError(res.status, `${method} ${route}: ${res.status} ${json?.error ?? text}`);
    return json as T;
  }
  get = <T = any>(route: string) => this.call<T>('GET', route);
  post = <T = any>(route: string, body: unknown = {}) => this.call<T>('POST', route, body);

  tables = () => this.get<{ tables: TableInfo[] }>('/api/tables').then((r) => r.tables);
  /** Every row's key and title. */
  rows = (table: string) => this.get<{ rows: [Key, Cell][] }>(`${t(table)}/rows`).then((r) => r.rows);
  row = (table: string, key: Key) => this.get<Row>(`${t(table)}/row${k(key)}`);
  /** The row's values, or null when the world has no such record. */
  rowIfAny = (table: string, key: Key) => this.get<{ values: Row['values'] | null }>(`${t(table)}/row${k(key)}&missing=null`).then((r) => r.values);
  save = (table: string, key: Key, values: Record<string, Cell>) => this.call('PUT', `${t(table)}/row${k(key)}`, { values });
  insert = (table: string, values: Record<string, Cell>) => this.post(`${t(table)}/row`, { values });
  remove = (table: string, key: Key) => this.call('DELETE', `${t(table)}/row${k(key)}`);
  changes = () => this.get<{ since: number | null; changes: Change[] }>('/api/changes').then((r) => r.changes);
  history = (limit = 20) => this.get<{ steps: Step[]; undo: Step | null; redo: Step | null }>(`/api/history?limit=${limit}`);
  undo = () => this.post<Step>('/api/undo');
  redo = () => this.post<Step>('/api/redo');
  /** The games the picker lists; `openGame` opens one as the picker does (`{ id }`). */
  games = (refresh = false) => this.get<GameListing>(`/api/games${refresh ? '?refresh=true' : ''}`);
  openGame = (body: Record<string, unknown>) => this.post('/api/games/open', body);
}
