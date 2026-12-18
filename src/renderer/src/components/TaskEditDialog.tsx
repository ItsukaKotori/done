import { useEffect, useRef, useState, type ReactNode } from 'react';
import { format } from 'date-fns';
import { zhCN } from 'date-fns/locale';
import {
  AlignLeft, BellOff, CalendarClock, CalendarIcon, Check, Hash, Repeat2, Tag, Trash2,
  TriangleAlert,
} from 'lucide-react';
import { toast } from 'sonner';
import {
  Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle,
} from '@/components/ui/dialog';
import {
  Popover, PopoverContent, PopoverTrigger,
} from '@/components/ui/popover';
import { Calendar } from '@/components/ui/calendar';
import {
  Select, SelectContent, SelectItem, SelectTrigger, SelectValue,
} from '@/components/ui/select';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { Button } from '@/components/ui/button';
import { RepeatField } from './RepeatField';
import { todayStr } from '@shared/recurrence';
import { parsedToDraft } from '@shared/parse';
import { normalizeTags } from '@shared/tags';
import { api } from '@/lib/api';
import { PRIORITY_COLOR } from '@/lib/priority';
import { cn } from '@/lib/utils';
import type { EditorState } from './editor-state';
import type { Todo, TodoDraft, Priority } from '@shared/types';

export type { EditorState };

const WEEK_SHORT = ['日', '一', '二', '三', '四', '五', '六'];

const emptyDraft = (dueDate: string): TodoDraft => ({
  title: '', notes: null, priority: 1, dueDate, timeOfDay: null,
  repeatType: 'none', repeatInterval: null, repeatWeekdays: null,
  monthlyMode: null, monthlyDay: null, monthlyWeekday: null, monthlyWhich: null,
  startDate: null, completedAt: null,
});

const todoToDraft = (t: Todo): TodoDraft => {
  const { id: _id, createdAt: _c, updatedAt: _u, ...rest } = t;
  return rest;
};

/** 规格 §5.5：创建/编辑共用；底部实时预览"下次出现"（防抖 300ms 走主进程展开引擎） */
export default function TaskEditDialog({ state, onClose }: {
  state: EditorState;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState<TodoDraft>(emptyDraft(todayStr(Date.now())));
  const [dateOpen, setDateOpen] = useState(false);
  const [previews, setPreviews] = useState<string[]>([]);
  const [saving, setSaving] = useState(false);
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const [tagText, setTagText] = useState('');
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // 打开时重置表单（新建带预填 / 编辑带既有任务）
  useEffect(() => {
    if (!state.open) return;
    const base = state.todo
      ? todoToDraft(state.todo)
      : emptyDraft(state.dueDate ?? todayStr(Date.now()));
    const prefill = state.draftTitle
      ? { ...base, title: state.draftTitle, ...(state.parsed ? parsedToDraft(state.parsed, Date.now()) : {}) }
      : base;
    setDraft(prefill);
    // 标签输入框必须与预填同步：保存时 tags 以 tagText 为准，不同步会静默丢标签
    setTagText((prefill.tags ?? []).join(', '));
    setPreviews([]);
    setConfirmingDelete(false); // 重开时重置删除确认态
  }, [state]);

  useEffect(() => {
    if (!state.open || !draft.dueDate) return;
    if (debounceRef.current) clearTimeout(debounceRef.current);
    debounceRef.current = setTimeout(() => {
      void api.todos
        .preview({ draft, todoId: state.todo?.id })
        .then(setPreviews)
        .catch(() => setPreviews([]));
    }, 300);
    return () => {
      if (debounceRef.current) clearTimeout(debounceRef.current);
    };
  }, [draft, state.open, state.todo?.id]);

  const canSave = draft.title.trim().length > 0 && !!draft.dueDate;

  const save = async () => {
    if (!canSave || saving) return;
    setSaving(true);
    try {
      const payload = { ...draft, title: draft.title.trim(), tags: normalizeTags(tagText.split(/[,，]/)) };
      if (state.todo) {
        await api.todos.update(state.todo.id, payload);
        toast.success('任务已更新');
      } else {
        await api.todos.create(payload);
        toast.success('任务已创建');
      }
      onClose();
    } catch (e) {
      toast.error(String((e as Error)?.message ?? e));
    } finally {
      setSaving(false);
    }
  };

  const remove = async () => {
    if (!state.todo || saving) return;
    setSaving(true);
    try {
      await api.todos.remove(state.todo.id);
      toast.success('任务已删除');
      onClose();
    } catch (e) {
      toast.error(String((e as Error)?.message ?? e));
    } finally {
      setSaving(false);
    }
  };

  const dateValue = draft.dueDate ? new Date(draft.dueDate + 'T00:00:00') : undefined;
  const previewLine = previews
    .slice(0, 5)
    .map(d => `${WEEK_SHORT[new Date(d + 'T00:00:00').getDay()]} ${d.slice(5)}`)
    .join(' · ');

  return (
    <Dialog open={state.open} onOpenChange={(o) => { if (!o) onClose(); }}>
      <DialogContent className="flex max-h-[min(88vh,760px)] flex-col gap-0 overflow-hidden rounded-[22px] p-0 sm:max-w-[600px]">
        <DialogHeader className="shrink-0 gap-0 border-b border-border/60 px-6 pb-4 pe-14 pt-5">
          <p className="flex items-center gap-2 font-mono text-[10px] font-medium uppercase tracking-[0.18em] text-muted-foreground">
            <span>{state.todo ? 'EDIT TASK' : 'NEW TASK'}</span>
            <span className="size-1 rounded-full bg-primary/70" />
            <span>{state.todo ? `#${state.todo.id}` : (state.dueDate ?? todayStr(Date.now()))}</span>
          </p>
          <DialogTitle className="mt-1.5 font-display text-[22px] font-semibold leading-tight tracking-[-0.025em] text-foreground">
            {state.todo ? '编辑任务' : '新建任务'}
          </DialogTitle>
        </DialogHeader>

        <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-6 py-5">
          <Field label="标题" required>
            <Input
              autoFocus
              className="h-11 rounded-xl text-[14px] font-medium"
              placeholder="要做什么？"
              value={draft.title}
              onChange={e => setDraft(d => ({ ...d, title: e.target.value }))}
              onKeyDown={e => { if (e.key === 'Enter' && !e.nativeEvent.isComposing) void save(); }}
            />
          </Field>

          <Field label="备注" optional icon={<AlignLeft className="size-3" />}>
            <Textarea
              className="min-h-[64px] resize-none rounded-xl text-[12.5px]"
              placeholder="补充细节或上下文…"
              rows={2}
              value={draft.notes ?? ''}
              onChange={e => setDraft(d => ({ ...d, notes: e.target.value || null }))}
            />
          </Field>

          <Field label="标签" optional icon={<Tag className="size-3" />}>
            <div className="relative">
              <Hash className="pointer-events-none absolute start-3 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/70" />
              <Input
                className="h-10 rounded-xl ps-8 text-[12.5px]"
                placeholder="工作, 生活（逗号分隔）"
                value={tagText}
                onChange={e => setTagText(e.target.value)}
              />
            </div>
          </Field>

          <div className="rounded-2xl border border-border/70 bg-muted/25 p-3.5">
            <p className="mb-2.5 flex items-center gap-1.5 font-mono text-[10px] font-medium uppercase tracking-[0.16em] text-muted-foreground">
              <CalendarClock className="size-3.5" />
              SCHEDULE · 日期与优先级
            </p>
            <div className="grid grid-cols-[minmax(0,1fr)_112px_92px] items-end gap-2.5">
              <label className="block space-y-1.5">
                <span className="block text-[11.5px] font-medium text-foreground/75">
                  日期 <span className="text-overdue">*</span>
                </span>
                <Popover open={dateOpen} onOpenChange={setDateOpen}>
                  <PopoverTrigger asChild>
                    <Button
                      type="button"
                      variant="outline"
                      className="h-10 w-full justify-start rounded-xl bg-card px-3 text-[12.5px] font-normal"
                    >
                      <CalendarIcon className="me-2 size-3.5 text-muted-foreground" />
                      <span className="truncate font-mono tabular-nums">
                        {dateValue ? format(dateValue, 'yyyy-MM-dd') : '选择日期'}
                      </span>
                    </Button>
                  </PopoverTrigger>
                  <PopoverContent className="w-auto p-2" align="start">
                    <Calendar
                      className="p-0"
                      locale={zhCN}
                      weekStartsOn={0}
                      mode="single"
                      selected={dateValue}
                      autoFocus
                      onSelect={(d) => {
                        if (d) {
                          setDraft(x => ({ ...x, dueDate: format(d, 'yyyy-MM-dd') }));
                          setDateOpen(false);
                        }
                      }}
                    />
                  </PopoverContent>
                </Popover>
              </label>
              <label className="block space-y-1.5">
                <span className="block text-[11.5px] font-medium text-foreground/75">提醒时刻</span>
                <Input
                  type="time"
                  className="h-10 rounded-xl bg-card px-2.5 font-mono text-[12.5px] tabular-nums"
                  value={draft.timeOfDay ?? ''}
                  onChange={e => setDraft(d => ({ ...d, timeOfDay: e.target.value || null }))}
                />
              </label>
              <div className="space-y-1.5">
                <span className="block text-[11.5px] font-medium text-foreground/75">优先级</span>
                <Select
                  value={String(draft.priority)}
                  onValueChange={v => setDraft(d => ({ ...d, priority: Number(v) as Priority }))}
                >
                  <SelectTrigger className="h-10 w-full rounded-xl bg-card px-3 text-[12.5px]"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    {([0, 1, 2] as Priority[]).map(p => (
                      <SelectItem key={p} value={String(p)}>
                        <span className="flex items-center gap-2">
                          <span className={cn('size-1.5 rounded-full', PRIORITY_COLOR[p])} />
                          {p === 0 ? '低' : p === 1 ? '中' : '高'}
                        </span>
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
            </div>
            <p className="mt-2.5 flex items-center gap-1.5 text-[11px] text-muted-foreground">
              <BellOff className="size-3.5 shrink-0" />
              提醒时刻留空 = 只显示在日历，不发送通知
            </p>
          </div>

          <div className="rounded-2xl border border-border/70 bg-muted/25 p-3.5">
            <p className="mb-2.5 flex items-center gap-1.5 font-mono text-[10px] font-medium uppercase tracking-[0.16em] text-muted-foreground">
              <Repeat2 className="size-3.5" />
              REPEAT · 重复
            </p>
            <RepeatField value={draft} onChange={v => setDraft(d => ({ ...d, ...v }))} />
            {previewLine && (
              <div className="mt-3 flex flex-wrap items-center gap-x-2 gap-y-1 rounded-xl border border-primary/15 bg-primary/[0.06] px-3 py-2">
                <CalendarClock className="size-3.5 shrink-0 text-primary" />
                <span className="text-[11.5px] text-foreground/80">下次出现：</span>
                <span className="font-mono text-[11px] tabular-nums text-primary">{previewLine}</span>
              </div>
            )}
          </div>

          {confirmingDelete && (
            <div className="flex items-start gap-2.5 rounded-xl border border-destructive/30 bg-destructive/[0.06] px-3.5 py-3">
              <TriangleAlert className="mt-0.5 size-4 shrink-0 text-destructive" />
              <p className="text-[12px] leading-relaxed text-destructive">
                确定删除该任务？关联的重复状态与计时记录会一并删除，无法恢复。
              </p>
            </div>
          )}
        </div>

        <DialogFooter className="mx-0 mb-0 flex-row items-center justify-between gap-2 rounded-none border-border/60 bg-muted/25 px-6 py-4">
          {state.todo ? (
            <Button
              variant={confirmingDelete ? 'destructive' : 'outline'}
              className={cn(
                'rounded-full',
                !confirmingDelete && 'border-destructive/30 text-destructive hover:bg-destructive/10 hover:text-destructive',
              )}
              disabled={saving}
              onClick={() => (confirmingDelete ? void remove() : setConfirmingDelete(true))}
            >
              <Trash2 className="size-3.5" />
              {confirmingDelete ? '确认删除' : '删除'}
            </Button>
          ) : <span />}
          <div className="flex items-center gap-2">
            {confirmingDelete ? (
              <Button variant="outline" disabled={saving} onClick={() => setConfirmingDelete(false)}>
                取消删除
              </Button>
            ) : (
              <>
                <Button variant="outline" onClick={onClose}>取消</Button>
                <Button onClick={() => void save()} disabled={!canSave || saving}>
                  <Check className="size-3.5" />
                  保存
                </Button>
              </>
            )}
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function Field({ label, required, optional, icon, children }: {
  label: string;
  required?: boolean;
  optional?: boolean;
  icon?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="space-y-1.5">
      <span className="flex items-center gap-1 text-[11.5px] font-medium text-foreground/75">
        {icon}
        {label}
        {required && <span className="text-overdue">*</span>}
        {optional && <span className="text-[10.5px] font-normal text-muted-foreground">可选</span>}
      </span>
      {children}
    </div>
  );
}
