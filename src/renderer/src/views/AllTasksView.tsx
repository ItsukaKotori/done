import { useEffect, useMemo, useRef, useState } from 'react';
import { History, Repeat2, Search, SearchX, X } from 'lucide-react';
import { cn } from '@/lib/utils';
import { matchesQuery } from '@/lib/search';
import { isMac } from '@/lib/platform';
import { completeWithUndo } from '@/lib/complete-with-undo';
import { PRIORITY_COLOR } from '@/lib/priority';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Checkbox } from '@/components/ui/checkbox';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { VirtualList } from '@/components/VirtualList';
import { OccurrenceHistoryDialog } from '@/components/OccurrenceHistoryDialog';
import { useDataVersion } from '@/hooks/useDataVersion';
import { api } from '@/lib/api';
import { todayStr } from '@shared/recurrence';
import type { Priority, Todo } from '@shared/types';

const REPEAT_SUMMARY: Record<string, string> = {
  none: '', daily: '每天', weekly: '每周', monthly: '每月', custom: '间隔',
};
const PRIORITY_META: Record<Priority, { label: string; text: string }> = {
  0: { label: '低', text: 'text-priority-low' },
  1: { label: '中', text: 'text-due' },
  2: { label: '高', text: 'text-overdue' },
};

export default function AllTasksView({ onEdit }: {
  onEdit: (t: Todo) => void;
}) {
  const [status, setStatus] = useState<'all' | 'open' | 'done'>('open');
  const [priority, setPriority] = useState<'all' | string>('all');
  const [tag, setTag] = useState<'all' | string>('all');
  const [query, setQuery] = useState('');
  const searchRef = useRef<HTMLInputElement>(null);
  const [todos, setTodos] = useState<Todo[]>([]);
  const [historyTodo, setHistoryTodo] = useState<Todo | null>(null);
  const [nextDates, setNextDates] = useState<Map<number, string>>(new Map());
  const version = useDataVersion(); // 主进程 broadcastChanged 后自动刷新
  const today = todayStr(Date.now());

  // Ctrl+F 聚焦搜索，Esc 清空
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  useEffect(() => {
    void api.todos.listAll(status).then(setTodos);
  }, [status, version]);

  // 下次发生日：对 open 任务一次性并发计算并缓存（<500 条可接受，规格 §5.3）；代次守卫防旧批覆盖新批
  useEffect(() => {
    let gen = false;
    const open = todos.filter(t => !t.completedAt);
    void Promise.all(
      open.map(async t => [t.id, (await api.todos.preview({ draft: t, todoId: t.id }))[0]] as const),
    ).then((pairs) => {
      if (gen) return;
      setNextDates(new Map(pairs.filter(([, d]) => !!d) as Array<[number, string]>));
    });
    return () => { gen = true; };
  }, [todos]);

  // 排序日：优先 nextDate，逾期/无 nextDate 的一次性回退到期日（审查 #4：逾期不沉底）
  const sortDate = (t: Todo): string =>
    nextDates.get(t.id) ?? t.dueDate ?? (t.completedAt ? '' : '9999-99-99');

  // 现有标签集合（供筛选下拉）
  const allTags = useMemo(() => {
    const set = new Set<string>();
    for (const t of todos) for (const g of (t.tags ?? [])) set.add(g);
    return [...set].sort((a, b) => a.localeCompare(b));
  }, [todos]);

  const rows = useMemo(() => {
    const list = todos
      .filter(t => priority === 'all' || t.priority === Number(priority))
      .filter(t => tag === 'all' || (t.tags ?? []).includes(tag))
      .filter(t => matchesQuery(t, query));
    return [...list].sort((a, b) =>
      (a.completedAt ? 1 : 0) - (b.completedAt ? 1 : 0)
      || (a.completedAt ? 0 : sortDate(a).localeCompare(sortDate(b)))
      || b.id - a.id);
  }, [todos, priority, tag, query, nextDates]);

  const hasFilters = query.trim().length > 0 || priority !== 'all' || tag !== 'all';
  const clearFilters = () => {
    setQuery('');
    setPriority('all');
    setTag('all');
  };

  return (
    <div className="app-canvas flex h-full flex-col overflow-hidden">
      <div className="mx-auto flex h-full min-h-0 w-full max-w-[1180px] flex-col px-7 pb-5 pt-6">
        <header className="view-enter shrink-0">
          <div>
            <div className="flex items-center gap-2 font-mono text-[10.5px] font-medium tracking-[0.18em] text-muted-foreground">
              <span>ALL TASKS</span>
              <span className="size-1 rounded-full bg-primary/70" />
              <span>{rows.length} 条结果</span>
            </div>
            <h1 className="mt-1.5 font-display text-[30px] font-semibold leading-tight tracking-[-0.035em] text-foreground">
              全部任务
            </h1>
          </div>
        </header>

        <div className="mt-5 flex shrink-0 flex-wrap items-center gap-2">
          <Tabs value={status} onValueChange={v => setStatus(v as typeof status)}>
            <TabsList>
              <TabsTrigger value="open">进行中</TabsTrigger>
              <TabsTrigger value="done">已完成</TabsTrigger>
              <TabsTrigger value="all">全部</TabsTrigger>
            </TabsList>
          </Tabs>
          <Select value={priority} onValueChange={setPriority}>
            <SelectTrigger className="h-9 w-[118px] rounded-full bg-card/65">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">所有优先级</SelectItem>
              <SelectItem value="0">低优先级</SelectItem>
              <SelectItem value="1">中优先级</SelectItem>
              <SelectItem value="2">高优先级</SelectItem>
            </SelectContent>
          </Select>
          {allTags.length > 0 && (
            <Select value={tag} onValueChange={setTag}>
              <SelectTrigger className="h-9 w-[106px] rounded-full bg-card/65">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="all">所有标签</SelectItem>
                {allTags.map(g => (
                  <SelectItem key={g} value={g}>{g}</SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}

          <div className="relative ms-auto w-[228px] max-w-full">
            <Search className="pointer-events-none absolute start-3 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/70" />
            <Input
              ref={searchRef}
              value={query}
              onChange={e => setQuery(e.target.value)}
              onKeyDown={e => {
                if (e.key === 'Escape') {
                  setQuery('');
                  e.currentTarget.blur();
                }
              }}
              placeholder="搜索标题或备注…"
              className="h-9 rounded-full bg-card/65 ps-8 pe-14 text-[12.5px]"
              aria-label="搜索任务"
            />
            {query ? (
              <button
                type="button"
                aria-label="清空搜索"
                onClick={() => { setQuery(''); searchRef.current?.focus(); }}
                className="absolute end-2 top-1/2 flex size-6 -translate-y-1/2 items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
              >
                <X className="size-3.5" />
              </button>
            ) : (
              <kbd className="pointer-events-none absolute end-2.5 top-1/2 hidden -translate-y-1/2 rounded-md border border-border/70 bg-muted/50 px-1.5 py-0.5 font-mono text-[9.5px] text-muted-foreground/80 sm:block">
                {isMac ? '⌘ F' : 'Ctrl F'}
              </kbd>
            )}
          </div>
        </div>

        <div className="mt-4 flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-border/80 bg-card/70 shadow-[var(--shadow-card)]">
          {rows.length === 0 ? (
            <div className="flex flex-1 flex-col items-center justify-center px-6 py-10 text-center">
              <div className="grid size-12 place-items-center rounded-full bg-muted/70 text-muted-foreground">
                <SearchX className="size-5" />
              </div>
              <h2 className="mt-3 font-display text-[15px] font-semibold tracking-[-0.01em]">没有符合条件的任务</h2>
              <p className="mt-1 text-xs text-muted-foreground">换个关键词或筛选条件，或新建一条任务。</p>
              {hasFilters && (
                <Button variant="outline" size="sm" className="mt-4" onClick={clearFilters}>
                  清除筛选
                </Button>
              )}
            </div>
          ) : (
            <>
              <div className="flex h-9 shrink-0 items-center gap-2.5 border-b border-border/70 bg-muted/25 px-4 font-mono text-[9.5px] uppercase tracking-[0.16em] text-muted-foreground/80">
                <span className="w-[18px] shrink-0" />
                <span className="min-w-0 flex-1">任务</span>
                <span className="w-11 shrink-0 text-end">优先级</span>
                <span className="hidden w-14 shrink-0 text-end sm:block">重复</span>
                <span className="w-[86px] shrink-0 text-end">日期</span>
                <span className="w-7 shrink-0" />
              </div>
              <VirtualList
                items={rows}
                rowHeight={52}
                keyOf={t => t.id}
                className="min-h-0 flex-1"
                renderRow={t => {
                  // 重复任务按"期"完成属今日/日历视图职责；任务级列表不整体完成（审查 W：避免连点扣多期且无反馈）
                  const isRepeat = t.repeatType !== 'none';
                  const checkDisabled = isRepeat && !t.completedAt;
                  const date = nextDates.get(t.id) ?? t.dueDate;
                  const dateText = t.completedAt ? '已完成' : date ?? '—';
                  const overdue = !t.completedAt && !!date && date < today;
                  const meta = PRIORITY_META[t.priority];
                  return (
                    <div
                      className="flex h-[52px] items-center gap-2.5 border-b border-border/45 px-4 transition-colors hover:bg-muted/35"
                      onDoubleClick={() => onEdit(t)}
                    >
                      <span className="flex w-[18px] shrink-0 justify-center">
                        <Checkbox
                          checked={!!t.completedAt}
                          disabled={checkDisabled}
                          aria-label={t.title}
                          title={checkDisabled ? '重复任务请在今日/日历视图按期完成' : undefined}
                          onCheckedChange={() => {
                            if (t.completedAt) {
                              void api.todos.update(t.id, { completedAt: null });
                              return;
                            }
                            completeWithUndo({
                              title: t.title,
                              complete: () => api.todos.complete(t.id),
                              undo: () => api.todos.update(t.id, { completedAt: null }),
                            });
                          }}
                        />
                      </span>
                      <div className="flex min-w-0 flex-1 items-center gap-2">
                        <span
                          className={cn(
                            'min-w-0 truncate text-[13.5px] text-foreground',
                            t.completedAt && 'text-muted-foreground line-through decoration-muted-foreground/45',
                          )}
                        >
                          {t.title}
                        </span>
                        {(t.tags ?? []).slice(0, 2).map(g => (
                          <span
                            key={g}
                            className="hidden shrink-0 rounded-full bg-muted/70 px-1.5 py-0.5 text-[10px] leading-none text-muted-foreground lg:inline-flex"
                          >
                            #{g}
                          </span>
                        ))}
                        {(t.tags?.length ?? 0) > 2 && (
                          <span className="hidden shrink-0 font-mono text-[10px] text-muted-foreground/70 lg:inline">
                            +{(t.tags?.length ?? 0) - 2}
                          </span>
                        )}
                      </div>
                      <span className={cn('flex w-11 shrink-0 items-center justify-end gap-1 text-[11px]', meta.text)}>
                        <span className={cn('size-1.5 rounded-full', PRIORITY_COLOR[t.priority])} />
                        {meta.label}
                      </span>
                      <span className="hidden w-14 shrink-0 items-center justify-end gap-1 text-[11px] text-muted-foreground sm:flex">
                        {isRepeat ? (
                          <>
                            <Repeat2 className="size-3 text-muted-foreground/65" />
                            {REPEAT_SUMMARY[t.repeatType]}
                          </>
                        ) : (
                          <span className="text-muted-foreground/25">—</span>
                        )}
                      </span>
                      <span
                        className={cn(
                          'w-[86px] shrink-0 text-end font-mono text-[10.5px] tabular-nums',
                          t.completedAt ? 'text-muted-foreground/70' : overdue ? 'text-overdue' : 'text-muted-foreground',
                        )}
                      >
                        {dateText}
                      </span>
                      <span className="flex w-7 shrink-0 justify-center">
                        {isRepeat && (
                          <button
                            type="button"
                            className="flex size-7 items-center justify-center rounded-full text-muted-foreground/60 transition-colors hover:bg-primary/10 hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/35"
                            aria-label="查看完成记录"
                            title="完成记录"
                            onClick={(e) => { e.stopPropagation(); setHistoryTodo(t); }}
                          >
                            <History className="size-3.5" />
                          </button>
                        )}
                      </span>
                    </div>
                  );
                }}
              />
            </>
          )}
        </div>
      </div>
      {historyTodo && (
        <OccurrenceHistoryDialog
          open={!!historyTodo}
          onOpenChange={(o) => { if (!o) setHistoryTodo(null); }}
          todoId={historyTodo.id}
          title={historyTodo.title}
        />
      )}
    </div>
  );
}
