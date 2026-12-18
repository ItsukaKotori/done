import { useEffect, useMemo, useState } from 'react';
import { ChevronLeft, ChevronRight, SlidersHorizontal } from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  Sheet, SheetContent, SheetHeader, SheetTitle,
} from '@/components/ui/sheet';
import MonthCalendar, { buildGrid } from '@/components/calendar/MonthCalendar';
import DayPanel from '@/components/calendar/DayPanel';
import { useTodos } from '@/hooks/useTodos';
import { api } from '@/lib/api';
import { todayStr } from '@shared/recurrence';
import type { Todo, TodoDraft } from '@shared/types';

const WEEK_LABELS = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];

/** 网格首末日期即查询区间（相邻月覆盖，规格 §5.2） */
function monthRange(y: number, m: number): { from: string; to: string } {
  const grid = buildGrid(y, m);
  return { from: grid[0], to: grid[grid.length - 1] };
}

export default function CalendarView({ onEdit, onNewOnDate }: {
  onEdit: (t: Todo) => void;
  onNewOnDate: (date: string) => void;
}) {
  const now = new Date();
  const today = todayStr(Date.now());
  const [cursor, setCursor] = useState({ y: now.getFullYear(), m: now.getMonth() + 1 });
  const [selected, setSelected] = useState<string | null>(null);
  const { from, to } = useMemo(() => monthRange(cursor.y, cursor.m), [cursor]);
  const { items } = useTodos(from, to);
  const [todoById, setTodoById] = useState<Map<number, Todo>>(new Map());

  useEffect(() => {
    void api.todos.listAll('all').then(ts => setTodoById(new Map(ts.map(t => [t.id, t]))));
  }, [items]);

  // 面板保留 skipped（"恢复这一天"可达，审查 W1）；网格层自行隐藏
  const selectedItems = items.filter(i => i.date === selected);
  const selDate = selected ? new Date(selected + 'T00:00:00') : null;

  const prev = () => setCursor(c => (c.m === 1 ? { y: c.y - 1, m: 12 } : { y: c.y, m: c.m - 1 }));
  const next = () => setCursor(c => (c.m === 12 ? { y: c.y + 1, m: 1 } : { y: c.y, m: c.m + 1 }));
  const goToday = () => {
    const d = new Date();
    setCursor({ y: d.getFullYear(), m: d.getMonth() + 1 });
    setSelected(today);
  };

  return (
    <div className="app-canvas flex h-full flex-col overflow-hidden">
      <div className="mx-auto flex h-full min-h-0 w-full max-w-[1180px] flex-col px-7 pb-5 pt-6">
        <header className="view-enter flex shrink-0 flex-wrap items-end justify-between gap-3">
          <div>
            <div className="flex items-center gap-2 font-mono text-[10.5px] font-medium tracking-[0.18em] text-muted-foreground">
              <span>CALENDAR</span>
              <span className="size-1 rounded-full bg-primary/70" />
              <span>{cursor.y}</span>
            </div>
            <h1 className="mt-1.5 flex items-baseline gap-1.5 font-display text-[30px] font-semibold leading-tight tracking-[-0.035em] tabular-nums text-foreground">
              {cursor.y} 年 <span className="text-primary">{cursor.m}</span> 月
            </h1>
          </div>
          <div className="flex items-center gap-2">
            <div className="flex items-center gap-1 rounded-full border border-border/80 bg-card/70 p-1 shadow-[0_1px_2px_color-mix(in_oklch,var(--foreground)_4%,transparent)]">
              <Button size="icon-sm" variant="ghost" className="size-7 rounded-full" onClick={prev} aria-label="上个月">
                <ChevronLeft />
              </Button>
              <Button size="sm" variant="ghost" className="h-7 rounded-full px-3 text-[12px]" onClick={goToday}>
                今天
              </Button>
              <Button size="icon-sm" variant="ghost" className="size-7 rounded-full" onClick={next} aria-label="下个月">
                <ChevronRight />
              </Button>
            </div>
          </div>
        </header>
        <div className="mt-4 min-h-0 flex-1">
          <MonthCalendar
            days={items} y={cursor.y} m={cursor.m} selected={selected}
            onSelect={setSelected}
          />
        </div>
      </div>

      <Sheet open={!!selected} onOpenChange={(o) => { if (!o) setSelected(null); }}>
        <SheetContent className="flex w-[480px] flex-col gap-0 border-s border-border/70 bg-card p-0 sm:max-w-[480px]">
          <SheetHeader className="shrink-0 gap-0 px-5 pb-4 pe-14 pt-5 text-start">
            <p className="flex items-center gap-2 font-mono text-[10px] font-medium uppercase tracking-[0.18em] text-muted-foreground">
              <span>DAY VIEW</span>
              <span className="size-1 rounded-full bg-primary/70" />
              <span>{selected?.slice(0, 4) ?? ''}</span>
            </p>
            <SheetTitle className="mt-1.5 font-display text-[26px] font-semibold leading-tight tracking-[-0.03em] tabular-nums">
              {selDate ? `${selDate.getMonth() + 1} 月 ${selDate.getDate()} 日` : ''}
            </SheetTitle>
            <p className="mt-1 text-xs text-muted-foreground">
              {selDate ? `周${WEEK_LABELS[selDate.getDay()].slice(1)} · ${selectedItems.length ? `${selectedItems.length} 条安排` : '还没有安排'}` : ''}
            </p>
          </SheetHeader>
          {selected && (
            <div className="min-h-0 flex-1 overflow-hidden border-t border-border/60">
              <DayPanel
                date={selected}
                items={selectedItems}
                todoById={todoById}
                onEdit={onEdit}
                onNew={async (d: TodoDraft) => { await api.todos.create(d); }}
              />
            </div>
          )}
          <div className="shrink-0 border-t border-border/60 bg-muted/20 p-4">
            <Button
              variant="outline"
              className="w-full"
              onClick={() => {
                if (selected) {
                  const d = selected;
                  setSelected(null);
                  onNewOnDate(d);
                }
              }}
            >
              <SlidersHorizontal className="size-3.5" />
              带完整选项新建…
            </Button>
          </div>
        </SheetContent>
      </Sheet>
    </div>
  );
}
