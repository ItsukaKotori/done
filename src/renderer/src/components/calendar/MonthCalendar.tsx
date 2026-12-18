import { cn } from '@/lib/utils';
import { PRIORITY_COLOR } from '@/lib/priority';
import { addDays } from '@shared/recurrence';
import type { OccurrenceItem } from '@shared/types';

const WEEK_LABELS = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];

/** 6×7 网格日期串（本地日历，周日起排） */
export function buildGrid(y: number, m: number): string[] {
  const first = `${y}-${String(m).padStart(2, '0')}-01`;
  const startIdx = new Date(first + 'T00:00:00').getDay();
  const gridStart = addDays(first, -startIdx);
  return Array.from({ length: 42 }, (_, i) => addDays(gridStart, i));
}

/** 规格 §5.2：每格色点 + 最多 2 条标题 + "+n"；点选日期 */
export default function MonthCalendar({ days, y, m, selected, onSelect }: {
  days: OccurrenceItem[];
  y: number;
  m: number;
  selected: string | null;
  onSelect: (date: string) => void;
}) {
  const grid = buildGrid(y, m);
  const byDate = new Map<string, OccurrenceItem[]>();
  for (const d of days) {
    byDate.set(d.date, [...(byDate.get(d.date) ?? []), d]);
  }
  const todayIso = new Date();
  const today = `${todayIso.getFullYear()}-${String(todayIso.getMonth() + 1).padStart(2, '0')}-${String(todayIso.getDate()).padStart(2, '0')}`;

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl border border-border/80 bg-card/75 shadow-[var(--shadow-card)]">
      <div className="grid shrink-0 grid-cols-7 border-b border-border/70 bg-muted/25">
        {WEEK_LABELS.map((w, i) => (
          <div
            key={w}
            className={cn(
              'py-2 text-center font-mono text-[10px] font-medium tracking-[0.16em] text-muted-foreground/80',
              (i === 0 || i === 6) && 'text-muted-foreground/55',
            )}
          >
            {w}
          </div>
        ))}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="grid h-full min-h-[516px] grid-cols-7 grid-rows-6">
        {grid.map((date, idx) => {
          const col = idx % 7;
          const row = Math.floor(idx / 7);
          const inMonth = date.slice(5, 7) === String(m).padStart(2, '0');
          const weekend = col === 0 || col === 6;
          const list = byDate.get(date) ?? [];
          const visible = list.filter(i => i.state !== 'skipped');
          const activeList = visible.filter(i => i.state === 'active');
          const shown = activeList.slice(0, 2);
          const extra = activeList.length - shown.length;
          const isSelected = selected === date;
          return (
            <button
              key={date}
              onClick={() => onSelect(date)}
              className={cn(
                'group/cell relative flex min-h-0 flex-col items-stretch overflow-hidden border-border/55 p-1.5 text-left transition-colors duration-150 outline-none',
                row < 5 && 'border-b',
                col < 6 && 'border-e',
                !inMonth && 'bg-muted/20 text-muted-foreground/55',
                !inMonth && weekend && 'bg-muted/30',
                inMonth && weekend && 'bg-muted/[0.18]',
                'hover:bg-accent/45 focus-visible:z-10 focus-visible:shadow-[inset_0_0_0_2px_color-mix(in_oklch,var(--primary)_55%,transparent)]',
                isSelected && 'z-10 bg-primary/[0.07] shadow-[inset_0_0_0_2px_color-mix(in_oklch,var(--primary)_55%,transparent)] hover:bg-primary/[0.09]',
              )}
              title={list.map(i => i.title).join('\n')}
            >
              <div className="flex items-center justify-between">
                <span
                  className={cn(
                    'flex size-6 items-center justify-center rounded-full font-mono text-[12px] font-medium tabular-nums transition-colors',
                    date === today
                      ? 'bg-primary text-primary-foreground shadow-[0_2px_6px_color-mix(in_oklch,var(--primary)_35%,transparent)]'
                      : inMonth ? 'text-foreground' : 'text-muted-foreground/55',
                  )}
                >
                  {Number(date.slice(8, 10))}
                </span>
                {visible.length > 0 && (
                  <span className="flex items-center gap-[3px] pe-0.5" aria-hidden="true">
                    {visible.slice(0, 5).map(i => (
                      <span
                        key={`${i.todoId}-${i.date}`}
                        className={cn(
                          'size-[5px] rounded-full',
                          i.state === 'done' ? 'bg-muted-foreground/30' : PRIORITY_COLOR[i.priority],
                        )}
                      />
                    ))}
                  </span>
                )}
              </div>
              <div className="mt-1 flex min-h-0 flex-1 flex-col gap-[2px] overflow-hidden">
                {shown.map(i => (
                  <span
                    key={`${i.todoId}-${i.date}`}
                    className="flex w-full min-w-0 items-baseline gap-1 truncate text-[10.5px] leading-[1.45] text-foreground/85"
                  >
                    {i.timeOfDay && (
                      <span className={cn('shrink-0 font-mono text-[9.5px] tabular-nums', i.overdue ? 'text-overdue' : 'text-due')}>
                        {i.timeOfDay}
                      </span>
                    )}
                    <span className="truncate">{i.title}</span>
                  </span>
                ))}
                {extra > 0 && (
                  <span className="mt-auto ps-0.5 font-mono text-[9.5px] leading-none text-muted-foreground/75">
                    +{extra} 项
                  </span>
                )}
              </div>
            </button>
          );
        })}
        </div>
      </div>
    </div>
  );
}
