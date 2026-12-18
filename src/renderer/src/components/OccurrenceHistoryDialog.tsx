import { useEffect, useState } from 'react';
import { History } from 'lucide-react';
import {
  Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle,
} from '@/components/ui/dialog';
import { cn } from '@/lib/utils';
import { api } from '@/lib/api';
import type { OccurrenceHistory } from '@shared/history';
import type { OccurrenceStatus } from '@shared/types';

const WEEK = ['日', '一', '二', '三', '四', '五', '六'];

const dateLabel = (date: string): string => {
  const d = new Date(`${date}T00:00:00`);
  return `${date.slice(5)} 周${WEEK[d.getDay()]}`;
};

const timeLabel = (ms: number): string => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
};

const STATE_TEXT: Record<OccurrenceStatus, string> = {
  done: '完成',
  skipped: '跳过',
  active: '未完成',
};

const STATE_CLASS: Record<OccurrenceStatus, string> = {
  done: 'border-primary/20 bg-primary/[0.08] text-primary',
  skipped: 'border-border/80 bg-muted/60 text-muted-foreground',
  active: 'border-overdue/25 bg-overdue/[0.08] text-overdue',
};

/** 重复任务的逐期完成记录（最近若干期 + 完成率） */
export function OccurrenceHistoryDialog({ open, onOpenChange, todoId, title }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  todoId: number;
  title: string;
}) {
  const [h, setH] = useState<OccurrenceHistory | null>(null);

  useEffect(() => {
    if (!open) return;
    setH(null);
    void api.todos.history(todoId).then(setH);
  }, [open, todoId]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[min(88vh,720px)] flex-col gap-0 overflow-hidden rounded-[22px] p-0 sm:max-w-[460px]">
        <DialogHeader className="shrink-0 gap-0 border-b border-border/60 px-6 pb-4 pe-14 pt-5">
          <p className="flex items-center gap-2 font-mono text-[10px] font-medium uppercase tracking-[0.18em] text-muted-foreground">
            <History className="size-3.5" />
            <span>HISTORY</span>
            <span className="size-1 rounded-full bg-primary/70" />
            <span>完成记录</span>
          </p>
          <DialogTitle className="mt-1.5 truncate font-display text-[20px] font-semibold leading-tight tracking-[-0.02em] text-foreground">
            {title}
          </DialogTitle>
          <DialogDescription className="mt-0.5 text-[11.5px] text-muted-foreground">
            重复任务的逐期完成情况
          </DialogDescription>
        </DialogHeader>

        {!h ? (
          <p className="py-12 text-center text-[12.5px] text-muted-foreground">加载中…</p>
        ) : (
          <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-6 py-5">
            <div className="grid grid-cols-3 gap-2">
              <Metric label="完成率" value={`${h.rate}%`} tone="primary" />
              <Metric label="已完成" value={`${h.doneCount}/${h.total}`} />
              <Metric label="已跳过" value={String(h.skippedCount)} />
            </div>

            <div className="overflow-hidden rounded-xl border border-border/70 bg-card/60">
              {h.items.length === 0 ? (
                <p className="py-10 text-center text-[12px] text-muted-foreground">暂无可统计的期次</p>
              ) : (
                <div className="divide-y divide-border/50">
                  {h.items.map(i => (
                    <div key={i.date} className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-[12px]">
                      <span className="font-mono text-[11.5px] tabular-nums text-foreground/75">
                        {dateLabel(i.date)}
                      </span>
                      <span className="flex items-center gap-2">
                        {i.state === 'done' && i.doneAt != null && (
                          <span className="font-mono text-[10.5px] tabular-nums text-muted-foreground">
                            {timeLabel(i.doneAt)}
                          </span>
                        )}
                        <span
                          className={cn(
                            'inline-flex h-[20px] items-center rounded-full border px-2 font-mono text-[9.5px] font-medium',
                            STATE_CLASS[i.state],
                          )}
                        >
                          {STATE_TEXT[i.state]}
                        </span>
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {h.total > h.items.length && (
              <p className="text-center font-mono text-[10px] text-muted-foreground">
                仅显示最近 {h.items.length} 期（共 {h.total} 期）
              </p>
            )}
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
}

function Metric({ label, value, tone }: { label: string; value: string; tone?: 'primary' }) {
  return (
    <div className="rounded-xl border border-border/70 bg-muted/25 px-3 py-3 text-center">
      <p className={cn(
        'font-display text-[20px] font-semibold leading-none tracking-[-0.02em] tabular-nums',
        tone === 'primary' ? 'text-primary' : 'text-foreground',
      )}>
        {value}
      </p>
      <p className="mt-1.5 font-mono text-[9.5px] uppercase tracking-[0.14em] text-muted-foreground">{label}</p>
    </div>
  );
}
