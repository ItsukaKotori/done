import type { CSSProperties, MouseEvent } from 'react';
import { Pause, Play, Timer } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Elapsed } from '@/components/Elapsed';
import { formatDuration } from '@/lib/duration';
import { api } from '@/lib/api';
import { cn } from '@/lib/utils';
import type { OccurrenceItem } from '@shared/types';

/** 计时控件：idle=开始 / running=暂停 / paused=继续 / done=用时；重复任务带发生日 */
export function TaskTimer({ item, onDark = false }: { item: OccurrenceItem; onDark?: boolean }) {
  const timer = item.timer ?? null;
  const done = item.state === 'done';
  const running = timer?.runningSince != null;
  const dateArg = item.repeatType === 'none' ? undefined : item.date;

  if (done) {
    return timer?.totalMs != null ? (
      <span
        className={cn(
          'inline-flex shrink-0 items-center gap-1 rounded-full px-1.5 py-0.5 font-mono text-[10.5px] tabular-nums',
          onDark ? 'bg-white/[0.07] text-white/50' : 'bg-muted/60 text-muted-foreground',
        )}
      >
        <Timer className="size-2.5" />
        {formatDuration(timer.totalMs)}
      </span>
    ) : null;
  }

  const hasTime = !!timer && (timer.accumulatedMs > 0 || running);

  const toggle = (e: MouseEvent) => {
    e.stopPropagation();
    if (running) void api.todos.pauseTimer(item.todoId, dateArg);
    else void api.todos.startTimer(item.todoId, dateArg);
  };

  return (
    <span
      className="flex shrink-0 items-center gap-1"
      style={{ WebkitAppRegion: 'no-drag' } as CSSProperties} // 在长条拖拽区内仍可点击
      onPointerDown={(e) => e.stopPropagation()} // 阻止外层 DropdownMenuTrigger 在 pointerdown 时打开菜单
    >
      {hasTime && (
        <span
          className={cn(
            'font-mono text-[11px] tabular-nums',
            onDark
              ? running ? 'font-medium text-[#8fb0ff]' : 'text-white/45'
              : running ? 'font-medium text-primary' : 'text-muted-foreground',
          )}
        >
          <Elapsed accumulatedMs={timer!.accumulatedMs} runningSince={timer!.runningSince} />
        </span>
      )}
      <Button
        variant="ghost"
        size="icon-xs"
        onClick={toggle}
        aria-label={running ? '暂停计时' : '开始计时'}
        title={running ? '暂停计时' : hasTime ? '继续计时' : '开始计时'}
        className={cn(
          'size-7 rounded-full transition-all',
          onDark
            ? running
              ? 'bg-[#8fb0ff]/15 text-[#8fb0ff] hover:bg-[#8fb0ff]/25 hover:text-[#8fb0ff]'
              : 'text-white/45 hover:bg-white/10 hover:text-white'
            : running
              ? 'bg-primary/12 text-primary hover:bg-primary/18 hover:text-primary'
              : 'text-muted-foreground/70 hover:bg-primary/10 hover:text-primary',
          !onDark && !running && !hasTime && 'opacity-0 group-hover/task:opacity-100 focus-visible:opacity-100',
        )}
      >
        {running ? <Pause className="size-3 fill-current" /> : <Play className="ms-px size-3 fill-current" />}
      </Button>
    </span>
  );
}
