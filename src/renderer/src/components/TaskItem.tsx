import { useState } from 'react';
import { BellRing, Check, History, Pencil, RotateCcw, SkipForward } from 'lucide-react';
import { Checkbox } from '@/components/ui/checkbox';
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import { consumeCompleted, occurrenceKey } from '@/lib/just-completed';
import { PRIORITY_COLOR } from '@/lib/priority';
import { TaskTimer } from '@/components/TaskTimer';
import { OccurrenceHistoryDialog } from '@/components/OccurrenceHistoryDialog';
import type { OccurrenceItem } from '@shared/types';

/** 时间状态色：只落在时刻文字/徽标上，逾期另有文字作色盲冗余 */
const TIME_TONE = {
  overdue: 'text-overdue',
  due: 'text-due',
  quiet: 'text-muted-foreground',
};

/** 规格 §5.1：条目 = 勾选完成 + 优先级色点 + 标题 + 时刻/逾期/重复徽标；右键菜单操作 */
export function TaskItem({ item, timeLabel, onToggle, onSkip, onUnskip, onSnooze, onEdit }: {
  item: OccurrenceItem;
  timeLabel?: string;
  onToggle: () => void;
  onSkip: () => void;
  onUnskip: () => void;
  onSnooze: () => void;
  onEdit: () => void;
}) {
  const isRepeat = item.repeatType !== 'none';
  const done = item.state === 'done';
  // 刚完成 → 播放一次下沉动效（数据刷新后条目会被重挂载，故在挂载时消费标记）
  const [settling] = useState(() => done && consumeCompleted(occurrenceKey(item.todoId, item.date)));
  const [historyOpen, setHistoryOpen] = useState(false);
  const overdue = item.overdue && !done;
  const tone = overdue ? TIME_TONE.overdue : done ? TIME_TONE.quiet : TIME_TONE.due;

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <div
            className={cn(
              'group/task relative flex min-h-[46px] cursor-default items-center gap-2.5 rounded-xl border border-transparent py-2 pe-2 ps-2.5 transition-[background-color,border-color,box-shadow] duration-150 select-none',
              'hover:border-border/80 hover:bg-card hover:shadow-[0_2px_8px_color-mix(in_oklch,var(--foreground)_5%,transparent)]',
              'data-[state=open]:border-border data-[state=open]:bg-card',
              item.state === 'skipped' && 'opacity-45',
              settling && 'animate-settle',
            )}
            onDoubleClick={onEdit}
          >
            <Checkbox
              checked={done}
              onCheckedChange={onToggle}
              aria-label={item.title}
              onClick={(e) => e.stopPropagation()}
            />
            {/* 优先级色点固定在 8px 槽内居中：颜色区分低/中/高；已完成行留空 */}
            <span className="flex w-2 shrink-0 items-center justify-center" aria-hidden="true">
              {!done && (
                <span
                  className={cn('size-[7px] rounded-full ring-2 ring-background', PRIORITY_COLOR[item.priority])}
                  title={item.priority === 2 ? '高优先级' : item.priority === 0 ? '低优先级' : '中优先级'}
                />
              )}
            </span>
            <span
              className={cn(
                'min-w-0 flex-1 truncate text-[14px] leading-5',
                done && 'text-muted-foreground line-through decoration-muted-foreground/45',
              )}
            >
              {item.title}
            </span>

            <span className="flex shrink-0 items-center gap-1.5">
              {timeLabel && (
                <span className={cn('rounded-md px-1.5 py-0.5 font-mono text-[10.5px] tabular-nums', tone, !done && 'bg-muted/60')}>
                  {timeLabel}
                </span>
              )}
              {item.timeOfDay && (
                <span className={cn('font-mono text-[11px] tabular-nums', tone)}>
                  {item.timeOfDay}
                </span>
              )}
              {overdue && (
                <span className="rounded-full bg-overdue/10 px-1.5 py-0.5 font-mono text-[10px] font-medium leading-none text-overdue">
                  逾期
                </span>
              )}
              {isRepeat && (
                <span className="hidden items-center rounded-full border border-border/80 px-1.5 py-0.5 font-mono text-[10px] leading-none text-muted-foreground sm:inline-flex">
                  重复
                </span>
              )}
            </span>
            <TaskTimer item={item} />
          </div>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" sideOffset={6} className="w-52 rounded-xl border border-border/70 p-1.5 shadow-[var(--shadow-float)]">
          <DropdownMenuItem onSelect={onToggle} className="rounded-lg px-2 py-1.5">
            <Check className="size-3.5" />
            {done ? '取消完成' : '完成'}
          </DropdownMenuItem>
          {isRepeat && item.state === 'active' && (
            <DropdownMenuItem onSelect={onSkip} className="rounded-lg px-2 py-1.5">
              <SkipForward className="size-3.5" />
              跳过这一天
            </DropdownMenuItem>
          )}
          {isRepeat && item.state === 'skipped' && (
            <DropdownMenuItem onSelect={onUnskip} className="rounded-lg px-2 py-1.5">
              <RotateCcw className="size-3.5" />
              恢复这一天
            </DropdownMenuItem>
          )}
          {item.timeOfDay && !done && (
            <DropdownMenuItem onSelect={onSnooze} className="rounded-lg px-2 py-1.5">
              <BellRing className="size-3.5" />
              稍后再提醒（10 分钟）
            </DropdownMenuItem>
          )}
          <DropdownMenuSeparator />
          {isRepeat && (
            <DropdownMenuItem onSelect={() => setHistoryOpen(true)} className="rounded-lg px-2 py-1.5">
              <History className="size-3.5" />
              完成记录…
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onSelect={onEdit} className="rounded-lg px-2 py-1.5">
            <Pencil className="size-3.5" />
            编辑任务…
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      {isRepeat && (
        <OccurrenceHistoryDialog
          open={historyOpen}
          onOpenChange={setHistoryOpen}
          todoId={item.todoId}
          title={item.title}
        />
      )}
    </>
  );
}
