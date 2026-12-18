import type { TodoDraft } from './types';
import type { ParsedTask } from './parse';

export interface PreviewRequest {
  draft: TodoDraft;
  todoId?: number;
}

export interface QuickAddDraftPayload {
  title: string;
  parsed: ParsedTask | null;
}

export interface ShowMainPayload {
  focusTodo?: { todoId: number; date: string };
  quickAddDraft?: QuickAddDraftPayload;
  openSettings?: boolean;
}

export interface StripState {
  expanded: boolean;
}

export interface ExportResult {
  saved: boolean;
  path?: string;
}
