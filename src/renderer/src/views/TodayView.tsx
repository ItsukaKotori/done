import { useEffect, useMemo, useState } from 'react';
import { Plus, CircleCheck, Clock } from 'lucide-react';
import { Input } from '@/components/ui/input';
import { Button } from '@/components/ui/button';
import { toast } from 'sonner';
import { useTodos } from '@/hooks/useTodos';
import { api } from '@/lib/api';
import { TaskItem } from '@/components/TaskItem';
import { DaySpine, type SpineTick } from '@/components/DaySpine';
import { Elapsed } from '@/components/Elapsed';
import { markCompleted, occurrenceKey } from '@/lib/just-completed';
import { completeWithUndo } from '@/lib/complete-with-undo';
import { moveIndex } from '@/lib/keyboard-nav';
import { cn } from '@/lib/utils';
import { todayStr } from '@shared/recurrence';
import type { OccurrenceItem, Todo, TodoDraft } from '@shared/types';

const quickDraft = (title: string): TodoDraft => ({
  title, notes: null, priority: 1, dueDate: todayStr(Date.now()), timeOfDay: null,
  repeatType: 'none', repeatInterval: null, repeatWeekdays: null,
  monthlyMode: null, monthlyDay: null, monthlyWeekday: null, monthlyWhich: null,
  startDate: null, completedAt: null,
});

const WEEK_FULL = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];
const WEEK_EN = ['SUNDAY', 'MONDAY', 'TUESDAY', 'WEDNESDAY', 'THURSDAY', 'FRIDAY', 'SATURDAY'];

function ProgressRing({ value }: { value: number }) {
  const r = 28;
  const c = 2 * Math.PI * r;
  const pct = Math.max(0, Math.min(100, value));
  return (
    <div className="relative grid size-[72px] shrink-0 place-items-center">
      <svg viewBox="0 0 72 72" className="size-full -rotate-90">
        <circle cx="36" cy="36" r={r} fill="none" stroke="currentColor" strokeOpacity="0.14" strokeWidth="6" />
        <circle
          cx="36"
          cy="36"
          r={r}
          fill="none"
          stroke="var(--ink-accent)"
          strokeWidth="6"
          strokeLinecap="round"
          strokeDasharray={c}
          strokeDashoffset={c * (1 - pct / 100)}
          className="transition-[stroke-dashoffset] duration-700 ease-out"
        />
      </svg>
      <span className="absolute font-mono text-[11px] font-medium tabular-nums text-ink-panel-foreground">
        {Math.round(pct)}%
      </span>
    </div>
  );
}

export default function TodayView({ onEdit, focusTodoId }: {
  onEdit: (t: Todo) => void;
  focusTodoId?: number;
}) {
  const today = todayStr(Date.now());
  const { items } = useTodos('2020-01-01', today); // 含逾期一直到今天
  const [todoById, setTodoById] = useState<Map<number, Todo>>(new Map());
  const [quick, setQuick] = useState('');
  const [focusedKey, setFocusedKey] = useState<string | null>(null);

  useEffect(() => {
    void api.todos.listAll('all').then(ts => setTodoById(new Map(ts.map(t => [t.id, t]))));
  }, [items]);

  const { overdue, active, done } = useMemo(() => {
    const byTodo = new Map<number, OccurrenceItem>(); // 逾期按 todo 取最近一天，防历史刷屏
    const act: OccurrenceItem[] = [];
    const dn: OccurrenceItem[] = [];
    for (const it of items) {
      if (it.state === 'active' && it.date < today) {
        const cur = byTodo.get(it.todoId);
        if (!cur || it.date > cur.date) byTodo.set(it.todoId, it);
      } else if (it.date === today) {
        // skipped 仍渲染（opacity 区分），保证"恢复这一天"可达（审查发现）
        if (it.state === 'active' || it.state === 'skipped') act.push(it);
        else if (it.state === 'done') dn.push(it);
      }
    }
    return {
      overdue: [...byTodo.values()].sort((a, b) => b.date.localeCompare(a.date)),
      active: act,
      done: dn,
    };
  }, [items, today]);

  // 脊线刻度：今日有提醒时刻的期次，按真实钟点落位
  const ticks = useMemo<SpineTick[]>(
    () => [...active, ...done]
      .filter((i): i is OccurrenceItem & { timeOfDay: string } => !!i.timeOfDay)
      .map((i): SpineTick => {
        const tone: SpineTick['tone'] =
          i.state === 'done' ? 'done' : i.state === 'skipped' ? 'skipped' : i.overdue ? 'late' : 'future';
        return { time: i.timeOfDay, tone };
      }),
    [active, done],
  );

  const edit = (i: OccurrenceItem) => {
    const t = todoById.get(i.todoId);
    if (t) onEdit(t);
  };
  const toggle = async (i: OccurrenceItem) => {
    if (i.state === 'done') {
      await api.todos.setStatus(i.todoId, i.date, 'active');
      return;
    }
    markCompleted(occurrenceKey(i.todoId, i.date)); // 动效标记须在刷新前落位
    completeWithUndo({
      title: i.title,
      complete: () => api.todos.complete(i.todoId, i.repeatType === 'none' ? undefined : i.date),
      undo: () => api.todos.setStatus(i.todoId, i.date, 'active'),
    });
  };
  const submitQuick = async () => {
    const title = quick.trim();
    if (!title) return;
    await api.todos.create(quickDraft(title));
    setQuick('');
    toast.success('已添加到今日');
  };

  const now = new Date();
  const empty = overdue.length + active.length + done.length === 0;
  const total = overdue.length + active.length + done.length;
  const remaining = overdue.length + active.length;
  const pct = total ? Math.round((done.length / total) * 100) : 0;

  const running = useMemo(
    () => [...overdue, ...active, ...done].find(i => i.timer?.runningSince != null) ?? null,
    [overdue, active, done],
  );
  const nextItem = useMemo(() => {
    if (overdue.length > 0) return overdue[0];
    return [...active]
      .filter(i => i.state === 'active')
      .sort((a, b) => (a.timeOfDay ?? '99:99').localeCompare(b.timeOfDay ?? '99:99'))[0] ?? null;
  }, [overdue, active]);
  const nextIsOverdue = !!nextItem && overdue.some(i => i.todoId === nextItem.todoId && i.date === nextItem.date);

  // 键盘选择顺序：逾期 → 今日 → 已完成
  const flat = useMemo(() => [...overdue, ...active, ...done], [overdue, active, done]);

  // 滚动到当前选中行
  useEffect(() => {
    if (!focusedKey) return;
    document.querySelector(`[data-row-key="${focusedKey}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [focusedKey]);

  // 列表键盘流：j/k 选择、x 完成、Space 计时、Enter 编辑、Esc 取消
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) return;
      if (document.querySelector('[role="dialog"]')) return; // 弹窗内不拦截
      if (!flat.length) return;

      const idx = focusedKey ? flat.findIndex(i => occurrenceKey(i.todoId, i.date) === focusedKey) : -1;

      if (e.key === 'j' || e.key === 'k') {
        e.preventDefault();
        const next = moveIndex(flat.length, idx, e.key === 'j' ? 'down' : 'up');
        if (next >= 0) setFocusedKey(occurrenceKey(flat[next].todoId, flat[next].date));
        return;
      }
      if (e.key === 'Escape') {
        setFocusedKey(null);
        return;
      }
      if (idx < 0) return;
      const cur = flat[idx];
      if (e.key === 'x') {
        e.preventDefault();
        void toggle(cur);
      } else if (e.key === 'Enter') {
        e.preventDefault();
        edit(cur);
      } else if (e.key === ' ') {
        e.preventDefault();
        const dateArg = cur.repeatType === 'none' ? undefined : cur.date;
        if (cur.timer?.runningSince != null) void api.todos.pauseTimer(cur.todoId, dateArg);
        else void api.todos.startTimer(cur.todoId, dateArg);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [flat, focusedKey, toggle, edit]);

  const renderSection = (opts: {
    title: string;
    items: OccurrenceItem[];
    tone: 'overdue' | 'today' | 'done';
    showDate?: boolean;
  }) => {
    if (!opts.items.length) return null;
    const tone = {
      overdue: { dot: 'bg-overdue', label: 'text-overdue', pill: 'bg-overdue/10 text-overdue' },
      today: { dot: 'bg-primary', label: 'text-foreground/80', pill: 'bg-muted text-muted-foreground' },
      done: { dot: 'bg-muted-foreground/45', label: 'text-muted-foreground', pill: 'bg-muted/70 text-muted-foreground' },
    }[opts.tone];
    return (
      <section aria-label={opts.title}>
        <div className="mb-1.5 flex items-center gap-2 px-2">
          <span className={cn('size-1.5 rounded-full', tone.dot)} />
          <h2 className={cn('font-display text-[11px] font-semibold tracking-[0.14em]', tone.label)}>{opts.title}</h2>
          <span className={cn('rounded-full px-1.5 py-px font-mono text-[10px] leading-4 tabular-nums', tone.pill)}>
            {opts.items.length}
          </span>
          <span className="h-px flex-1 bg-border/70" />
        </div>
        <div className="space-y-0.5">
          {opts.items.map(i => {
            const k = occurrenceKey(i.todoId, i.date);
            return (
              <div
                key={k}
                data-row-key={k}
                className={cn(
                  'rounded-xl',
                  i.todoId === focusTodoId && 'bg-primary/[0.06] ring-1 ring-primary/30',
                  focusedKey === k && 'bg-primary/[0.05] ring-1 ring-primary/20',
                )}
              >
                <TaskItem
                  item={i}
                  timeLabel={opts.showDate ? i.date.slice(5) : undefined}
                  onToggle={() => void toggle(i)}
                  onSkip={() => void api.todos.setStatus(i.todoId, i.date, 'skipped')}
                  onUnskip={() => void api.todos.setStatus(i.todoId, i.date, 'active')}
                  onSnooze={() => void api.todos
                    .snooze(i.todoId, i.date, 10)
                    .then(() => toast('10 分钟后再提醒'))}
                  onEdit={() => edit(i)}
                />
              </div>
            );
          })}
        </div>
      </section>
    );
  };

  return (
    <div className="app-canvas h-full overflow-y-auto">
      <div className="mx-auto flex min-h-full w-full max-w-[1180px] flex-col px-7 pb-7 pt-6">
        <header className="view-enter shrink-0">
          <div className="min-w-0">
            <div className="flex items-center gap-2 font-mono text-[10.5px] font-medium tracking-[0.18em] text-muted-foreground">
              <span>{WEEK_EN[now.getDay()]}</span>
              <span className="size-1 rounded-full bg-primary/70" />
              <span>{now.getFullYear()}</span>
            </div>
            <div className="mt-2.5 flex items-end gap-4">
              <h1 className="font-display text-[68px] font-medium leading-[0.82] tracking-[-0.065em] tabular-nums text-foreground">
                {today.slice(5, 7)}<span className="mx-[0.07em] text-primary">·</span>{today.slice(8, 10)}
              </h1>
              <div className="mb-1 flex flex-col gap-1">
                <span className="font-display text-[14px] font-medium leading-none text-foreground/90">
                  {WEEK_FULL[now.getDay()]}
                </span>
                <span className="font-mono text-[10.5px] leading-relaxed text-muted-foreground">
                  {total === 0 ? '今天还没有安排' : remaining === 0 ? '今日任务全部完成' : `还剩 ${remaining} 件`}
                  {overdue.length > 0 && <span className="text-overdue"> · 逾期 {overdue.length}</span>}
                </span>
              </div>
            </div>
          </div>
        </header>

        <div className="today-layout mt-7">
          <div className="today-main">
            {/* 快速添加：回车存入今日 */}
            <div className="group flex shrink-0 items-center gap-1.5 rounded-2xl border border-border/85 bg-card/80 p-1.5 ps-3.5 shadow-[var(--shadow-card)] transition-[border-color,box-shadow,background-color] focus-within:border-primary/50 focus-within:bg-card focus-within:ring-4 focus-within:ring-primary/10">
              <Plus className="size-4 shrink-0 text-muted-foreground/70 transition-colors group-focus-within:text-primary" />
              <Input
                className="h-9 flex-1 border-0 bg-transparent px-1 text-[14px] shadow-none focus-visible:border-transparent focus-visible:bg-transparent focus-visible:ring-0"
                placeholder="记下一件事，回车加入今天"
                aria-label="快速添加今日任务"
                value={quick}
                onChange={e => setQuick(e.target.value)}
                onKeyDown={e => { if (e.key === 'Enter' && !e.nativeEvent.isComposing) void submitQuick(); }}
              />
              <kbd className="hidden h-6 shrink-0 items-center rounded-lg border border-border/70 bg-muted/50 px-1.5 font-mono text-[10px] text-muted-foreground sm:flex">
                Enter
              </kbd>
              <Button
                size="sm"
                className="h-8 shrink-0 rounded-full px-3.5"
                onClick={() => void submitQuick()}
                disabled={!quick.trim()}
              >
                添加
              </Button>
            </div>

            {empty ? (
              <div className="relative mt-6 flex min-h-[300px] flex-1 flex-col items-center justify-center overflow-hidden rounded-2xl border border-dashed border-border/90 bg-card/45 px-6 py-14 text-center">
                <div className="dot-grid pointer-events-none absolute inset-0 text-foreground opacity-[0.035]" aria-hidden="true" />
                <div className="relative flex flex-col items-center">
                  <div className="grid size-14 place-items-center rounded-full bg-primary/[0.08] text-primary">
                    <CircleCheck className="size-6" />
                  </div>
                  <h2 className="mt-4 font-display text-[17px] font-semibold tracking-[-0.01em]">今天还空着</h2>
                  <p className="mt-1.5 max-w-xs text-[12.5px] leading-relaxed text-muted-foreground">
                    在上面的输入框记下一件事，按回车就会加入今日。
                  </p>
                </div>
              </div>
            ) : (
              <div className="mt-6 flex flex-1 items-stretch gap-4">
                <DaySpine ticks={ticks} className="min-h-[220px]" />
                <div className="min-w-0 flex-1 space-y-6">
                  {renderSection({ title: '已逾期', items: overdue, tone: 'overdue', showDate: true })}
                  {renderSection({ title: '今日', items: active, tone: 'today' })}
                  {renderSection({ title: '已完成', items: done, tone: 'done' })}
                </div>
              </div>
            )}
          </div>

          <aside className="today-aside">
            {/* 今日进度：深墨面板 */}
            <section className="ink-panel relative overflow-hidden rounded-2xl p-4.5 shadow-[var(--shadow-float)]">
              <div className="dot-grid pointer-events-none absolute inset-0 text-ink-panel-foreground opacity-[0.07]" />
              <div className="relative flex items-center justify-between">
                <span className="text-[10.5px] font-medium tracking-[0.16em] text-ink-panel-muted">今日进度</span>
                <span className="font-mono text-[10.5px] tabular-nums text-ink-panel-muted">
                  {done.length} / {total}
                </span>
              </div>
              <div className="relative mt-4 flex items-center gap-4">
                <ProgressRing value={pct} />
                <div className="min-w-0">
                  <p className="font-display text-[24px] font-medium leading-none tracking-[-0.03em] tabular-nums text-ink-panel-foreground">
                    {done.length}
                    <span className="text-[15px] font-normal text-ink-panel-muted"> / {total}</span>
                  </p>
                  <p className="mt-1.5 text-[11.5px] text-ink-panel-muted">
                    {total === 0 ? '还没有任务' : remaining === 0 ? '今天全部完成' : `还剩 ${remaining} 件`}
                  </p>
                </div>
              </div>
              <div className="relative mt-4 grid grid-cols-3 gap-2 border-t border-white/10 pt-3">
                <div>
                  <p className="font-mono text-[15px] font-medium leading-none tabular-nums text-ink-panel-foreground">{active.length}</p>
                  <p className="mt-1.5 text-[10px] text-ink-panel-muted">今日待办</p>
                </div>
                <div>
                  <p className="font-mono text-[15px] font-medium leading-none tabular-nums text-ink-danger">{overdue.length}</p>
                  <p className="mt-1.5 text-[10px] text-ink-panel-muted">已逾期</p>
                </div>
                <div>
                  <p className="font-mono text-[15px] font-medium leading-none tabular-nums text-ink-success">{done.length}</p>
                  <p className="mt-1.5 text-[10px] text-ink-panel-muted">已完成</p>
                </div>
              </div>
            </section>

            {running ? (
              <section className="rounded-2xl border border-primary/25 bg-primary/[0.055] p-4">
                <div className="flex items-center justify-between">
                  <span className="text-[10.5px] font-medium tracking-[0.14em] text-primary">正在计时</span>
                  <span className="relative flex size-1.5">
                    <span className="absolute inline-flex size-full animate-ping rounded-full bg-primary opacity-50" />
                    <span className="relative inline-flex size-1.5 rounded-full bg-primary" />
                  </span>
                </div>
                <p className="mt-2 truncate text-[13px] font-medium text-foreground">{running.title}</p>
                <p className="mt-2 font-mono text-[24px] font-medium leading-none tracking-[-0.02em] tabular-nums text-primary">
                  <Elapsed accumulatedMs={running.timer!.accumulatedMs} runningSince={running.timer!.runningSince} />
                </p>
              </section>
            ) : (
              <section className="rounded-2xl border border-border/80 bg-card/85 p-4 shadow-[var(--shadow-card)]">
                <div className="flex items-center justify-between">
                  <span className="text-[10.5px] font-medium tracking-[0.14em] text-muted-foreground">接下来</span>
                  <Clock className="size-3.5 text-muted-foreground/70" />
                </div>
                {nextItem ? (
                  <>
                    <p className="mt-2 line-clamp-2 text-[13px] font-medium leading-snug text-foreground">{nextItem.title}</p>
                    <div className="mt-2 flex items-center gap-2 text-[11px] text-muted-foreground">
                      {nextItem.timeOfDay && (
                        <span className="font-mono tabular-nums text-due">{nextItem.timeOfDay}</span>
                      )}
                      <span className={cn(nextIsOverdue && 'text-overdue')}>{nextIsOverdue ? '已逾期' : '今日'}</span>
                    </div>
                  </>
                ) : (
                  <>
                    <p className="mt-2 text-[13px] font-medium leading-snug text-muted-foreground/90">还没有待办</p>
                    <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
                      新建的任务会按时间出现在这里。
                    </p>
                  </>
                )}
              </section>
            )}

            <section className="mt-auto rounded-2xl border border-border/70 bg-card/55 p-4">
              <p className="text-[10.5px] font-medium tracking-[0.14em] text-muted-foreground">键盘</p>
              <div className="mt-2.5 grid grid-cols-2 gap-x-3 gap-y-2 text-[11px] text-muted-foreground">
                {[['J / K', '选择'], ['X', '完成'], ['Space', '计时'], ['Enter', '编辑']].map(([k, l]) => (
                  <span key={k} className="flex items-center gap-1.5 whitespace-nowrap">
                    <kbd className="inline-flex h-5 items-center justify-center rounded-md border border-border/80 bg-background/60 px-1 font-mono text-[9.5px] text-muted-foreground">
                      {k}
                    </kbd>
                    {l}
                  </span>
                ))}
              </div>
            </section>
          </aside>
        </div>
      </div>
    </div>
  );
}
