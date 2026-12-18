import { invoke } from '@tauri-apps/api/core';
import type {
  OccurrenceItem,
  OccurrenceQuery,
  OccurrenceStatus,
  Todo,
  TodoDraft,
} from '@shared/types';
import type { StatsSummary } from '@shared/stats';
import type { OccurrenceHistory } from '@shared/history';
import type { ParsedTask } from '@shared/parse';
import type { UpdateStatus } from '@shared/update';
import type {
  ExportResult,
  PreviewRequest,
  QuickAddDraftPayload,
  ShowMainPayload,
  StripState,
} from '@shared/api-types';
import { toApiError } from './errors';
import { listenEvent } from './events';

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toApiError(e);
  }
}

export interface Api {
  todos: {
    list(range: OccurrenceQuery): Promise<OccurrenceItem[]>;
    listAll(status: 'all' | 'open' | 'done'): Promise<Todo[]>;
    create(draft: TodoDraft): Promise<Todo>;
    update(id: number, patch: Partial<TodoDraft>): Promise<Todo | null>;
    remove(id: number): Promise<void>;
    complete(todoId: number, date?: string): Promise<void>;
    setStatus(todoId: number, date: string, status: OccurrenceStatus): Promise<void>;
    snooze(todoId: number, date: string, minutes: number): Promise<void>;
    preview(req: PreviewRequest): Promise<string[]>;
    startTimer(todoId: number, date?: string): Promise<void>;
    pauseTimer(todoId: number, date?: string): Promise<void>;
    history(todoId: number, limit?: number): Promise<OccurrenceHistory>;
  };
  settings: {
    get<T>(key: string): Promise<T | null>;
    set<T>(key: string, value: T): Promise<void>;
  };
  autostart: { get(): Promise<boolean>; set(enabled: boolean): Promise<void> };
  hotkey: {
    set(accelerator: string): Promise<void>;
    setShowMain(accelerator: string): Promise<void>;
    setToggleStrip(accelerator: string): Promise<void>;
  };
  notifyTest(): Promise<void>;
  notifySupported(): Promise<boolean>;
  openNotifySettings(): Promise<void>;
  dbPath(): Promise<string>;
  openDbFolder(): Promise<void>;
  exportData(): Promise<ExportResult>;
  exportLogs(): Promise<ExportResult>;
  win: {
    minimize(): Promise<void>;
    maximizeToggle(): Promise<void>;
    hideToTray(): Promise<void>;
    selfHide(): Promise<void>;
    closeQuickAdd(): Promise<void>;
    openEditor(draft: QuickAddDraftPayload): Promise<void>;
    collapseStrip(): Promise<void>;
    stripToggle(): Promise<void>;
    expandMain(): Promise<void>;
    mainReady(): Promise<void>;
  };
  onDataChanged(cb: () => void): Promise<() => void>;
  onShowMain(cb: (p: ShowMainPayload) => void): Promise<() => void>;
  onQuickAddFocusInput(cb: () => void): Promise<() => void>;
  onStripState(cb: (state: StripState) => void): Promise<() => void>;
  ai: {
    parse(input: string, today: string): Promise<ParsedTask>;
    setKey(key: string): Promise<void>;
    keyHint(): Promise<string | null>;
    testConnection(): Promise<void>;
  };
  stats: {
    summary(): Promise<StatsSummary>;
  };
  update: {
    getStatus(): Promise<UpdateStatus>;
    check(): Promise<UpdateStatus>;
    download(): Promise<UpdateStatus>;
    cancelDownload(): Promise<UpdateStatus>;
    setAutoCheck(enabled: boolean): Promise<UpdateStatus>;
    openRelease(): Promise<void>;
    showDownloaded(): Promise<void>;
  };
  onUpdateChanged(cb: (status: UpdateStatus) => void): Promise<() => void>;
}

export const api: Api = {
  todos: {
    list: (range) => call('todos_list', { query: range }),
    listAll: (status) => call('todos_list_all', { status }),
    create: (draft) => call('todos_create', { draft }),
    update: (id, patch) => call('todos_update', { id, patch }),
    remove: (id) => call('todos_delete', { id }),
    complete: (todoId, date) => call('todos_complete', { todoId, date: date ?? null }),
    setStatus: (todoId, date, status) => call('todos_set_status', { todoId, date, status }),
    snooze: (todoId, date, minutes) => call('todos_snooze', { todoId, date, minutes }),
    preview: (req) => call('todos_preview', { request: req }),
    startTimer: (todoId, date) => call('todos_start_timer', { todoId, date: date ?? null }),
    pauseTimer: (todoId, date) => call('todos_pause_timer', { todoId, date: date ?? null }),
    history: (todoId, limit) => call('todos_history', { todoId, limit: limit ?? null }),
  },
  settings: {
    get: <T>(key: string) => call<T | null>('settings_get', { key }),
    set: <T>(key: string, value: T) => call('settings_set', { key, value }),
  },
  autostart: {
    get: () => call('autostart_get'),
    set: (enabled) => call('autostart_set', { enabled }),
  },
  hotkey: {
    set: (accelerator) => call('hotkey_set', { acc: accelerator }),
    setShowMain: (accelerator) => call('hotkey_set_show_main', { acc: accelerator }),
    setToggleStrip: (accelerator) => call('hotkey_set_toggle_strip', { acc: accelerator }),
  },
  notifyTest: () => call('notify_test'),
  notifySupported: () => call('notify_is_supported'),
  openNotifySettings: () => call('notify_open_settings'),
  dbPath: () => call('settings_db_path'),
  openDbFolder: () => call('settings_open_db_folder'),
  exportData: () => call('settings_export_data'),
  exportLogs: () => call('settings_export_logs'),
  win: {
    minimize: () => call('win_minimize'),
    maximizeToggle: () => call('win_maximize_toggle'),
    hideToTray: () => call('win_hide'),
    selfHide: () => call('win_self_hide'),
    closeQuickAdd: () => call('win_close_quickadd'),
    openEditor: (draft) => call('win_open_editor', { draft }),
    collapseStrip: () => call('win_collapse_strip'),
    stripToggle: () => call('win_strip_toggle'),
    expandMain: () => call('win_expand_main'),
    mainReady: () => call('win_main_ready'),
  },
  onDataChanged: (cb) => listenEvent('event:data-changed', () => cb()),
  onShowMain: (cb) => listenEvent<ShowMainPayload>('event:show-main', cb),
  onQuickAddFocusInput: (cb) => listenEvent('event:quickadd-focus-input', () => cb()),
  onStripState: (cb) => listenEvent<StripState>('strip:state', cb),
  ai: {
    parse: (input, today) => call('ai_parse', { input, today }),
    setKey: (key) => call('ai_set_key', { key }),
    keyHint: () => call('ai_key_hint'),
    testConnection: () => call('ai_test_connection'),
  },
  stats: {
    summary: () => call('stats_summary'),
  },
  update: {
    getStatus: () => call('update_get_status'),
    check: () => call('update_check'),
    download: () => call('update_download'),
    cancelDownload: () => call('update_cancel_download'),
    setAutoCheck: (enabled) => call('update_set_auto_check', { enabled }),
    openRelease: () => call('update_open_release'),
    showDownloaded: () => call('update_show_downloaded'),
  },
  onUpdateChanged: (cb) => listenEvent<UpdateStatus>('event:update-changed', cb),
};
