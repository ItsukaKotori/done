import { useEffect, useState } from 'react';
import { Titlebar } from '@/components/Titlebar';
import { Sidebar, type NavKey } from '@/components/Sidebar';
import { Toaster } from '@/components/ui/sonner';
import { toast } from 'sonner';
import TodayView from './TodayView';
import CalendarView from './CalendarView';
import AllTasksView from './AllTasksView';
import StatsView from './StatsView';
import SettingsView from './SettingsView';
import TaskEditDialog, { type EditorState } from '@/components/TaskEditDialog';
import { ShortcutsDialog } from '@/components/ShortcutsDialog';
import type { ShowMainPayload } from '@shared/api-types';
import { api } from '@/lib/api';
import { useUpdateStatus } from '@/lib/useUpdateStatus';

export default function MainShell() {
  const [nav, setNav] = useState<NavKey>('today');
  const [editor, setEditor] = useState<EditorState>({ open: false });
  const [helpOpen, setHelpOpen] = useState(false);
  const update = useUpdateStatus();

  useEffect(() => {
    let cancelled = false;
    let off: (() => void) | undefined;
    void api
      .onShowMain((p: ShowMainPayload) => {
        if (p.quickAddDraft) {
          setNav('today');
          // 快添 Ctrl+Enter：标题 + 解析结果全字段预填（parsed 缺省时编辑器走规则/空表单兜底）
          setEditor({
            open: true,
            draftTitle: p.quickAddDraft.title,
            parsed: p.quickAddDraft.parsed ?? undefined,
          });
        } else if (p.focusTodo) {
          // 通知点击：切今日视图并携带定位信息（重置陈旧编辑态）
          setNav('today');
          setEditor({
            open: false,
            focusTodoId: p.focusTodo.todoId,
            focusDate: p.focusTodo.date,
          });
          toast.info('已定位到提醒任务', { description: p.focusTodo.date });
        } else if (p.openSettings) {
          setNav('settings');
        }
      })
      .then((fn) => {
        if (cancelled) {
          fn();
          return;
        }
        off = fn;
        void api.win.mainReady();
      });
    return () => {
      cancelled = true;
      off?.();
    };
  }, []);

  // '?' 打开快捷键帮助（输入态不拦截）
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== '?') return;
      const el = e.target as HTMLElement | null;
      if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) return;
      e.preventDefault();
      setHelpOpen(true);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // IPC 错误统一 toast；非 ApiError 的 rejection 只进 console（防噪音刷屏）
  useEffect(() => {
    const handler = (e: PromiseRejectionEvent) => {
      const code = (e.reason as { code?: string } | undefined)?.code;
      const name = (e.reason as { name?: string } | undefined)?.name;
      if (code || name === 'ApiError') {
        e.preventDefault();
        toast.error(String(e.reason?.message ?? e.reason));
      } else {
        console.error('[renderer unhandled rejection]', e.reason);
      }
    };
    window.addEventListener('unhandledrejection', handler);
    return () => window.removeEventListener('unhandledrejection', handler);
  }, []);

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-background text-foreground">
      <Titlebar />
      <div className="flex min-h-0 flex-1">
        <Sidebar
          active={nav}
          onChange={setNav}
          onNew={() => setEditor({ open: true })}
          hasUpdate={update.status?.phase === 'available'}
        />
        <main className="min-w-0 flex-1 overflow-hidden">
          {nav === 'today' && (
            <TodayView
              onEdit={(t) => setEditor({ open: true, todo: t })}
              focusTodoId={editor.focusTodoId}
            />
          )}
          {nav === 'calendar' && (
            <CalendarView
              onEdit={(t) => setEditor({ open: true, todo: t })}
              onNewOnDate={(d) => setEditor({ open: true, dueDate: d })}
            />
          )}
          {nav === 'all' && (
            <AllTasksView onEdit={(t) => setEditor({ open: true, todo: t })} />
          )}
          {nav === 'stats' && <StatsView onGoToday={() => setNav('today')} />}
          {nav === 'settings' && <SettingsView update={update} />}
        </main>
      </div>
      <TaskEditDialog state={editor} onClose={() => setEditor({ open: false })} />
      <ShortcutsDialog open={helpOpen} onOpenChange={setHelpOpen} />
      <Toaster position="top-center" />
    </div>
  );
}
