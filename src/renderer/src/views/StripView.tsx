import { useEffect, useMemo, useState } from 'react';
import { Check, ChevronDown, ChevronUp, Maximize2 } from 'lucide-react';
import { Checkbox } from '@/components/ui/checkbox';
import { TaskTimer } from '@/components/TaskTimer';
import { useTodos } from '@/hooks/useTodos';
import { markCompleted, occurrenceKey } from '@/lib/just-completed';
import { completeWithUndo } from '@/lib/complete-with-undo';
import { PRIORITY_COLOR } from '@/lib/priority';
import { cn } from '@/lib/utils';
import { api } from '@/lib/api';
import { todayStr } from '@shared/recurrence';
import type { StripState } from '@shared/api-types';
import type { OccurrenceItem } from '@shared/types';

/**
 * 收缩长条视图：
 * - collapsed (32px)：今日待办逐条上下轮换 + 计数
 * - expanded (380px)：快速完成列表
 */
export default function StripView() {
  const [expanded, setExpanded] = useState(false);
  const today = todayStr(Date.now());
  const { items } = useTodos('2020-01-01', today);

  useEffect(() => {
    let cancelled = false;
    let off: (() => void) | undefined;
    void api
      .onStripState((state: StripState) => setExpanded(state.expanded))
      .then((fn) => {
        if (cancelled) fn();
        else off = fn;
      });
    return () => {
      cancelled = true;
      off?.();
    };
  }, []);

  const { overdueCount, activeEntries, overdueItems, todayItems } = useMemo(() => {
    const ovList: OccurrenceItem[] = [];
    const tdList: OccurrenceItem[] = [];
    for (const it of items) {
      if (it.state !== 'active') continue;
      if (it.date < today) ovList.push(it);
      else tdList.push(it);
    }
    // 逾期按 todo 去重取最近
    const byTodo = new Map<number, OccurrenceItem>();
    for (const it of ovList) {
      const cur = byTodo.get(it.todoId);
      if (!cur || it.date > cur.date) byTodo.set(it.todoId, it);
    }
    const dedupedOv = [...byTodo.values()].sort((a, b) => b.date.localeCompare(a.date));
    return {
      overdueCount: dedupedOv.length,
      activeEntries: tdList,
      overdueItems: dedupedOv,
      todayItems: tdList,
    };
  }, [items, today]);

  // 有任务在计时 → 停止轮播，并停在正在计时那条上
  const runningItem = [...overdueItems, ...todayItems]
    .find(i => i.timer?.runningSince != null) ?? null;
  const paused = runningItem != null;
  const focusIdx = runningItem
    ? todayItems.findIndex(i => i.todoId === runningItem.todoId && i.date === runningItem.date)
    : -1;

  return (
    <div className="strip-surface flex h-screen flex-col overflow-hidden select-none">
      {/* 32px 长条：整条可拖，交互元素不加 drag 属性保证可点击 */}
      <div
        data-tauri-drag-region
        className="flex h-8 shrink-0 items-center gap-2 px-2"
      >
        <button
          className="flex size-6 shrink-0 items-center justify-center rounded-full text-white/55 transition-colors hover:bg-white/10 hover:text-white"
          aria-label="展开主窗"
          onClick={() => void api.win.expandMain()}
        >
          <Maximize2 className="size-3" />
        </button>
        <span
          aria-hidden="true"
          data-tauri-drag-region
          className="size-1.5 shrink-0 rounded-full bg-[var(--ink-accent)] shadow-[0_0_0_3px_color-mix(in_oklch,var(--ink-accent)_18%,transparent)]"
        />
        {/* 今日待办逐条上下轮换（计时中暂停并锁定到当前任务） */}
        <Rotator items={activeEntries} paused={paused} focusIndex={focusIdx >= 0 ? focusIdx : null} />
        {/* 计数 */}
        <span
          data-tauri-drag-region
          className="flex shrink-0 items-center gap-1.5 font-mono text-[10px] tabular-nums text-ink-panel-muted"
        >
          {overdueCount > 0 && (
            <span data-tauri-drag-region className="text-[var(--ink-danger)]">逾期{overdueCount}</span>
          )}
          <span data-tauri-drag-region>今日{activeEntries.length}</span>
        </span>
        {/* 展开/收起切换（拖动区会吞点击，故单独放按钮） */}
        <button
          className="flex size-6 shrink-0 items-center justify-center rounded-full text-white/55 transition-colors hover:bg-white/10 hover:text-white"
          aria-label={expanded ? '收起' : '展开列表'}
          title={expanded ? '收起列表' : '展开列表'}
          onClick={() => void api.win.stripToggle()}
        >
          {expanded ? <ChevronUp className="size-3.5" /> : <ChevronDown className="size-3.5" />}
        </button>
      </div>

      {/* 展开面板（无 drag 属性，保证可点击/滚动） */}
      {expanded && (
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden border-t border-white/[0.08]">
          <div className="flex shrink-0 items-center justify-between px-3 pb-1.5 pt-2.5">
            <div className="flex items-baseline gap-2">
              <span className="font-display text-[12.5px] font-semibold tracking-[-0.01em] text-ink-panel-foreground">
                今日清单
              </span>
              <span className="font-mono text-[9.5px] tabular-nums tracking-[0.1em] text-ink-panel-muted">
                {today.slice(5).replace('-', ' · ')}
              </span>
            </div>
            <span className="font-mono text-[9.5px] tabular-nums text-ink-panel-muted">
              未完成 {overdueItems.length + todayItems.length}
            </span>
          </div>

          <div className="strip-scroll min-h-0 flex-1 overflow-y-auto px-2.5 pb-2">
            {overdueItems.length > 0 && (
              <section className="mb-2.5">
                <h3 className="mb-1 flex items-center gap-1.5 px-1 font-mono text-[9.5px] font-medium uppercase tracking-[0.14em] text-[var(--ink-danger)]">
                  <span className="size-1 rounded-full bg-[var(--ink-danger)]" />
                  已逾期
                  <span className="text-ink-panel-muted">· {overdueItems.length}</span>
                </h3>
                <div className="divide-y divide-white/[0.05] overflow-hidden rounded-xl bg-white/[0.035] ring-1 ring-white/[0.06]">
                  {overdueItems.map(i => <StripRow key={`${i.todoId}-${i.date}`} item={i} />)}
                </div>
              </section>
            )}
            {todayItems.length > 0 && (
              <section>
                <h3 className="mb-1 flex items-center gap-1.5 px-1 font-mono text-[9.5px] font-medium uppercase tracking-[0.14em] text-ink-panel-muted">
                  <span className="size-1 rounded-full bg-[var(--ink-accent)]" />
                  今日
                  <span>· {todayItems.length}</span>
                </h3>
                <div className="divide-y divide-white/[0.05] overflow-hidden rounded-xl bg-white/[0.035] ring-1 ring-white/[0.06]">
                  {todayItems.map(i => <StripRow key={`${i.todoId}-${i.date}`} item={i} />)}
                </div>
              </section>
            )}
            {overdueItems.length === 0 && todayItems.length === 0 && (
              <div className="flex h-full flex-col items-center justify-center gap-1.5 py-8 text-center">
                <span className="grid size-10 place-items-center rounded-full bg-[var(--ink-success)]/12 text-[var(--ink-success)] ring-1 ring-[var(--ink-success)]/20">
                  <Check className="size-4" />
                </span>
                <p className="mt-1 font-display text-[13px] font-medium text-ink-panel-foreground">今天全部完成</p>
                <p className="text-[10.5px] text-ink-panel-muted">没有未完成的任务，休息一下。</p>
              </div>
            )}
          </div>

          <div className="flex shrink-0 items-center justify-between border-t border-white/[0.08] px-3 py-2">
            <button
              className="flex items-center gap-1.5 rounded-full bg-white/[0.07] px-3 py-1.5 text-[11px] font-medium text-ink-panel-foreground transition-colors hover:bg-white/[0.13]"
              onClick={() => void api.win.expandMain()}
            >
              <Maximize2 className="size-3" />
              展开主窗
            </button>
            <span className="font-mono text-[9.5px] text-ink-panel-muted">勾选即可完成</span>
          </div>
        </div>
      )}
    </div>
  );
}

/**
 * 垂直轮播：一行一条，每 3.5s 上滑切换。
 * 末尾复制首项 + 滑动结束后无动画归位，形成无缝循环。
 */
const LINE_H = '1.5rem'; // h-6 = 24px（容下 icon-xs 按钮）

function Rotator({ items, paused = false, focusIndex = null }: {
  items: OccurrenceItem[];
  paused?: boolean;          // 计时中：停止自动轮播
  focusIndex?: number | null; // 锁定到指定项（正在计时的任务）
}) {
  const n = items.length;
  const [pos, setPos] = useState(0);
  const [snap, setSnap] = useState(false);

  // 条数变化（完成/新增）时归位；若正在计时则仍锁在计时项
  useEffect(() => {
    setSnap(false);
    setPos(paused && focusIndex != null ? focusIndex : 0);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- 仅在条数变化时归位，暂停切换不重置
  }, [n]);

  useEffect(() => {
    if (n <= 1 || paused) return;
    const id = setInterval(() => setPos(p => p + 1), 3500);
    return () => clearInterval(id);
  }, [n, paused]);

  // 计时开始：滑到正在计时的那条并停住
  useEffect(() => {
    if (focusIndex == null) return;
    setPos(focusIndex);
  }, [focusIndex]);

  const onEnd = () => {
    if (paused) return; // 锁定态不归位
    if (pos >= n) {
      setSnap(true);
      setPos(0);
    }
  };

  useEffect(() => {
    if (!snap) return;
    const r = requestAnimationFrame(() => setSnap(false));
    return () => cancelAnimationFrame(r);
  }, [snap]);

  if (n === 0) {
    return (
      <span data-tauri-drag-region className="min-w-0 flex-1 truncate text-[11px] leading-6 text-ink-panel-muted">
        今天暂无安排
      </span>
    );
  }

  const loop = n === 1 ? items : [...items, items[0]];
  return (
    <div data-tauri-drag-region className="h-6 min-w-0 flex-1 overflow-hidden">
      <div
        data-tauri-drag-region
        className={cn(!snap && 'transition-transform duration-500 ease-out')}
        style={{ transform: `translateY(calc(-${pos} * ${LINE_H}))` }}
        onTransitionEnd={n > 1 ? onEnd : undefined}
      >
        {loop.map((t, i) => (
          <div
            key={i}
            data-tauri-drag-region
            className="flex h-6 items-center gap-2 text-[11.5px] leading-6 text-ink-panel-foreground"
          >
            <span
              data-tauri-drag-region
              className={cn('size-1.5 shrink-0 rounded-full', PRIORITY_COLOR[t.priority])}
            />
            <span data-tauri-drag-region className="min-w-0 flex-1 truncate">{t.title}</span>
            {t.timeOfDay && (
              <span
                data-tauri-drag-region
                className={cn(
                  'shrink-0 font-mono text-[10px] tabular-nums',
                  t.overdue ? 'text-[var(--ink-danger)]' : 'text-[var(--ink-due)]',
                )}
              >
                {t.timeOfDay}
              </span>
            )}
            <TaskTimer item={t} onDark />
          </div>
        ))}
      </div>
    </div>
  );
}

/** 长条展开态单行：勾选完成 + 优先级色点 + 标题 + 时刻 */
function StripRow({ item }: { item: OccurrenceItem }) {
  const done = item.state === 'done';
  const toggle = () => {
    if (done) return;
    markCompleted(occurrenceKey(item.todoId, item.date));
    completeWithUndo({
      title: item.title,
      complete: () => api.todos.complete(item.todoId, item.repeatType === 'none' ? undefined : item.date),
      undo: () => api.todos.setStatus(item.todoId, item.date, 'active'),
    });
  };
  return (
    <div className="flex items-center gap-2 px-2 py-1.5 text-[12px] transition-colors hover:bg-white/[0.04]">
      <Checkbox
        checked={done}
        onCheckedChange={toggle}
        aria-label={item.title}
        className="border-white/30 data-checked:border-[var(--ink-accent)] data-checked:bg-[var(--ink-accent)] data-checked:text-[#111319] focus-visible:ring-white/25 [&_[data-slot=checkbox-indicator]]:text-[#111319]"
      />
      <span className="flex w-2 shrink-0 items-center justify-center">
        {!done && <span className={cn('size-1.5 rounded-full', PRIORITY_COLOR[item.priority])} />}
      </span>
      <span className={cn(
        'min-w-0 flex-1 truncate text-ink-panel-foreground',
        done && 'text-ink-panel-muted line-through',
      )}>
        {item.title}
      </span>
      {item.timeOfDay && (
        <span className={cn(
          'shrink-0 font-mono text-[10px] tabular-nums',
          done ? 'text-ink-panel-muted/70' : item.overdue ? 'text-[var(--ink-danger)]' : 'text-[var(--ink-due)]',
        )}>
          {item.timeOfDay}
        </span>
      )}
      <TaskTimer item={item} onDark />
    </div>
  );
}
