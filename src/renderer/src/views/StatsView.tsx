import { useEffect, useState } from 'react';
import {
  ArrowRight, BarChart3, CalendarRange, CheckCheck, Flame, Timer, TriangleAlert,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useDataVersion } from '@/hooks/useDataVersion';
import { api } from '@/lib/api';
import { formatDuration } from '@/lib/duration';
import { cn } from '@/lib/utils';
import { todayStr } from '@shared/recurrence';
import type { StatsSummary } from '@shared/stats';

const WEEKDAY_SHORT = ['日', '一', '二', '三', '四', '五', '六'];

export default function StatsView({ onGoToday }: { onGoToday?: () => void }) {
  const [s, setS] = useState<StatsSummary | null>(null);
  const version = useDataVersion();

  useEffect(() => {
    void api.stats.summary().then(setS);
  }, [version]);

  if (!s) {
    return (
      <div className="app-canvas flex h-full items-center justify-center text-sm text-muted-foreground">
        加载中…
      </div>
    );
  }

  const today = todayStr(Date.now());
  const total = s.daily.reduce((sum, d) => sum + d.done, 0);
  const activeDays = s.daily.filter(d => d.done > 0).length;
  const avg = s.daily.length ? total / s.daily.length : 0;
  const best = s.daily.reduce<{ date: string; done: number } | null>(
    (b, d) => (d.done > 0 && (!b || d.done > b.done) ? d : b), null,
  );
  const max = Math.max(1, ...s.daily.map(d => d.done));

  return (
    <div className="app-canvas h-full overflow-y-auto">
      <div className="mx-auto w-full max-w-[1180px] px-7 pb-7 pt-6">
        <header className="view-enter flex flex-wrap items-end justify-between gap-3">
          <div>
            <p className="flex items-center gap-2 font-mono text-[10.5px] font-medium tracking-[0.18em] text-muted-foreground">
              <span>REVIEW</span>
              <span className="size-1 rounded-full bg-primary/70" />
              <span>LAST 14 DAYS</span>
            </p>
            <h1 className="mt-1.5 font-display text-[30px] font-semibold leading-tight tracking-[-0.035em] text-foreground">
              统计
            </h1>
          </div>
          {onGoToday && (
            <Button variant="outline" className="rounded-full" onClick={onGoToday}>
              回到今日
              <ArrowRight className="size-3.5" />
            </Button>
          )}
        </header>

        {s.overdueActive > 0 && (
          <div className="mt-4 flex flex-wrap items-center gap-3 rounded-2xl border border-overdue/25 bg-overdue/[0.06] px-4 py-3">
            <span className="grid size-8 shrink-0 place-items-center rounded-full bg-overdue/10 text-overdue">
              <TriangleAlert className="size-4" />
            </span>
            <p className="flex-1 text-[13px] text-foreground">
              还有 <span className="font-mono font-semibold text-overdue">{s.overdueActive}</span> 条逾期任务未完成
            </p>
            {onGoToday && (
              <Button
                size="sm"
                variant="outline"
                className="rounded-full border-overdue/30 text-overdue hover:bg-overdue/10 hover:text-overdue"
                onClick={onGoToday}
              >
                去处理
              </Button>
            )}
          </div>
        )}

        <div className="mt-4 grid gap-3 lg:grid-cols-[1.18fr_1fr]">
          <section className="ink-panel dot-grid relative overflow-hidden rounded-2xl p-5">
            <div className="flex items-center justify-between">
              <p className="font-mono text-[10px] font-medium uppercase tracking-[0.18em] text-ink-panel-muted">
                FOCUS · 累计专注
              </p>
              <span className="grid size-8 place-items-center rounded-full bg-white/[0.08] text-ink-accent ring-1 ring-white/10">
                <Timer className="size-3.5" />
              </span>
            </div>
            <p className="mt-4 font-display text-[42px] font-semibold leading-none tracking-[-0.035em] tabular-nums text-ink-panel-foreground">
              {formatDuration(s.totalFocusMs)}
            </p>
            <p className="mt-3 text-[11.5px] text-ink-panel-muted">
              所有任务计时时长之和
            </p>
            <div className="mt-5 flex items-center gap-1.5" aria-hidden="true">
              {Array.from({ length: 24 }, (_, i) => (
                <span
                  key={i}
                  className="h-1 flex-1 rounded-full bg-white/10"
                  style={{ opacity: 0.35 + ((s.totalFocusMs / 1000 / 60) > i * 10 ? 0.65 : 0) }}
                />
              ))}
            </div>
          </section>

          <div className="grid gap-3 sm:grid-cols-2">
            <section className="flex flex-col justify-between rounded-2xl border border-border/80 bg-card/75 p-5 shadow-[var(--shadow-card)]">
              <div className="flex items-center justify-between">
                <p className="font-mono text-[10px] font-medium uppercase tracking-[0.16em] text-muted-foreground">今日完成</p>
                <span className="grid size-8 place-items-center rounded-full bg-primary/10 text-primary">
                  <CheckCheck className="size-3.5" />
                </span>
              </div>
              <p className="mt-3 font-display text-[40px] font-semibold leading-none tracking-[-0.035em] tabular-nums text-foreground">
                {s.todayDone}
                <span className="ms-1.5 text-[13px] font-medium tracking-normal text-muted-foreground">条</span>
              </p>
              <p className="mt-3 text-[11.5px] text-muted-foreground">今天划掉的任务</p>
            </section>

            <section className="flex flex-col justify-between rounded-2xl border border-border/80 bg-card/75 p-5 shadow-[var(--shadow-card)]">
              <div className="flex items-center justify-between">
                <p className="font-mono text-[10px] font-medium uppercase tracking-[0.16em] text-muted-foreground">本周完成</p>
                <span className="grid size-8 place-items-center rounded-full bg-due/10 text-due">
                  <Flame className="size-3.5" />
                </span>
              </div>
              <p className="mt-3 font-display text-[40px] font-semibold leading-none tracking-[-0.035em] tabular-nums text-foreground">
                {s.weekDone}
                <span className="ms-1.5 text-[13px] font-medium tracking-normal text-muted-foreground">条</span>
              </p>
              <p className="mt-3 text-[11.5px] text-muted-foreground">本周累计完成的计数</p>
            </section>
          </div>
        </div>

        <section className="mt-3 rounded-2xl border border-border/80 bg-card/75 p-5 shadow-[var(--shadow-card)]">
          <div className="flex flex-wrap items-start justify-between gap-2">
            <div>
              <p className="font-mono text-[10px] font-medium uppercase tracking-[0.18em] text-muted-foreground">
                14-DAY PULSE
              </p>
              <h2 className="mt-1 font-display text-[17px] font-semibold tracking-[-0.02em] text-foreground">
                近 14 天完成数
              </h2>
            </div>
            <div className="flex items-center gap-1.5">
              <span className="rounded-full bg-muted/70 px-2.5 py-1 font-mono text-[10.5px] tabular-nums text-muted-foreground">
                合计 {total}
              </span>
              <span className="rounded-full bg-muted/70 px-2.5 py-1 font-mono text-[10.5px] tabular-nums text-muted-foreground">
                日均 {avg.toFixed(1)}
              </span>
            </div>
          </div>

          <div
            className="relative mt-6 ps-7"
            role="img"
            aria-label={`近 14 天完成数柱状图，合计 ${total} 条，日均 ${avg.toFixed(1)} 条`}
          >
            <div className="relative h-44">
              {[100, 75, 50, 25, 0].map((p, i) => (
                <div
                  key={p}
                  className={cn(
                    'pointer-events-none absolute inset-x-0 flex items-center',
                    p === 0 ? 'border-t border-border' : 'border-t border-dashed border-border/55',
                  )}
                  style={{ bottom: `${p}%` }}
                >
                  <span className="absolute -start-7 w-5 -translate-y-1/2 text-end font-mono text-[9.5px] tabular-nums text-muted-foreground/60">
                    {i === 0 ? max : i === 2 ? Math.max(1, Math.round(max / 2)) : i === 4 ? 0 : ''}
                  </span>
                </div>
              ))}

              {avg > 0 && (
                <div
                  className="pointer-events-none absolute inset-x-0 z-20 border-t border-dashed border-due/60"
                  style={{ bottom: `${(avg / max) * 100}%` }}
                >
                  <span className="absolute -top-2 end-0 rounded-full bg-card px-1.5 font-mono text-[9px] text-due">
                    日均 {avg.toFixed(1)}
                  </span>
                </div>
              )}

              <div className="relative z-10 flex h-full items-end gap-1.5 sm:gap-2">
                {s.daily.map((d) => {
                  const isToday = d.date === today;
                  const pct = (d.done / max) * 100;
                  const date = new Date(d.date + 'T00:00:00');
                  return (
                    <div
                      key={d.date}
                      className="group flex h-full flex-1 items-end justify-center"
                      title={`${d.date} · 完成 ${d.done} 条`}
                    >
                      {d.done > 0 ? (
                        <div
                          className={cn(
                            'bar-rise relative w-full max-w-[26px] rounded-t-[5px] transition-colors duration-150',
                            isToday
                              ? 'bg-primary shadow-[0_0_0_1px_color-mix(in_oklch,var(--primary)_45%,transparent)]'
                              : 'bg-primary/45 group-hover:bg-primary/75',
                          )}
                          style={{ height: `${pct}%`, minHeight: 6 }}
                        >
                          <span className="absolute -top-5 inset-x-0 text-center font-mono text-[9.5px] tabular-nums text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100">
                            {d.done}
                          </span>
                        </div>
                      ) : (
                        <div className="h-[3px] w-full max-w-[26px] rounded-full bg-muted-foreground/20 transition-colors group-hover:bg-muted-foreground/35" />
                      )}
                      <span className="sr-only">{date.getMonth() + 1} 月 {date.getDate()} 日 周{WEEKDAY_SHORT[date.getDay()]}</span>
                    </div>
                  );
                })}
              </div>

              {total === 0 && (
                <div className="pointer-events-none absolute inset-0 z-30 flex flex-col items-center justify-center gap-1.5 text-center">
                  <BarChart3 className="size-5 text-muted-foreground/50" />
                  <p className="text-[12px] text-muted-foreground">近 14 天还没有完成记录</p>
                </div>
              )}
            </div>

            <div className="mt-2 flex gap-1.5 sm:gap-2">
              {s.daily.map((d) => {
                const isToday = d.date === today;
                const date = new Date(d.date + 'T00:00:00');
                const weekend = date.getDay() === 0 || date.getDay() === 6;
                return (
                  <div key={d.date} className="flex flex-1 flex-col items-center gap-0.5">
                    <span
                      className={cn(
                        'font-mono text-[9.5px] leading-none',
                        isToday ? 'font-semibold text-primary' : weekend ? 'text-muted-foreground/45' : 'text-muted-foreground/70',
                      )}
                    >
                      {WEEKDAY_SHORT[date.getDay()]}
                    </span>
                    <span
                      className={cn(
                        'font-mono text-[10px] leading-none tabular-nums',
                        isToday ? 'font-semibold text-primary' : 'text-muted-foreground/75',
                      )}
                    >
                      {date.getDate()}
                    </span>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="mt-5 grid grid-cols-2 gap-3 border-t border-border/60 pt-4 sm:grid-cols-4">
            <Fact label="合计完成" value={`${total} 条`} icon={<CheckCheck className="size-3.5" />} />
            <Fact label="活跃天数" value={`${activeDays} 天`} icon={<CalendarRange className="size-3.5" />} />
            <Fact label="日均完成" value={`${avg.toFixed(1)} 条`} icon={<Timer className="size-3.5" />} />
            <Fact
              label="最高一天"
              value={best ? `${best.date.slice(5).replace('-', '/')} · ${best.done} 条` : '—'}
              icon={<Flame className="size-3.5" />}
            />
          </div>
        </section>
      </div>
    </div>
  );
}

function Fact({ label, value, icon }: { label: string; value: string; icon: React.ReactNode }) {
  return (
    <div className="flex items-start gap-2.5">
      <span className="mt-0.5 grid size-7 shrink-0 place-items-center rounded-full bg-muted/70 text-muted-foreground">
        {icon}
      </span>
      <div className="min-w-0">
        <p className="font-mono text-[9.5px] uppercase tracking-[0.14em] text-muted-foreground">{label}</p>
        <p className="mt-0.5 truncate text-[13px] font-medium tabular-nums text-foreground">{value}</p>
      </div>
    </div>
  );
}
