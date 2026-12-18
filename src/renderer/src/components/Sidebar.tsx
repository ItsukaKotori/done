import { Sun, CalendarDays, ListTodo, BarChart3, Settings2, Plus } from 'lucide-react';
import { cn } from '@/lib/utils';
import type { ComponentType } from 'react';

export type NavKey = 'today' | 'calendar' | 'all' | 'stats' | 'settings';

const PRIMARY: Array<{ key: NavKey; label: string; icon: ComponentType<{ className?: string }> }> = [
  { key: 'today', label: '今日', icon: Sun },
  { key: 'calendar', label: '日历', icon: CalendarDays },
  { key: 'all', label: '全部任务', icon: ListTodo },
  { key: 'stats', label: '统计', icon: BarChart3 },
];

/** 纸页侧栏：新建任务 + 视图导航 + 设置 */
export function Sidebar({ active, onChange, onNew, hasUpdate = false }: {
  active: NavKey;
  onChange: (k: NavKey) => void;
  onNew: () => void;
  hasUpdate?: boolean;
}) {
  const NavButton = ({ item }: { item: (typeof PRIMARY)[number] }) => {
    const Icon = item.icon;
    const isActive = active === item.key;
    return (
      <button
        data-active={isActive}
        onClick={() => onChange(item.key)}
        aria-current={isActive ? 'page' : undefined}
        className="nav-item w-full text-start"
      >
        <Icon className={cn('size-[16px] shrink-0', isActive ? 'text-primary' : 'text-muted-foreground/70')} />
        <span>{item.label}</span>
      </button>
    );
  };

  const settingsActive = active === 'settings';

  return (
    <aside className="flex w-[212px] shrink-0 flex-col border-e border-border/70 bg-sidebar px-3 pb-3 pt-4">
      <button
        onClick={onNew}
        className="group flex h-9 w-full items-center justify-center gap-1.5 rounded-full bg-primary px-3 text-[13px] font-medium text-primary-foreground shadow-[0_1px_2px_rgba(19,26,45,0.18),inset_0_1px_0_rgba(255,255,255,0.16)] transition-all hover:brightness-105 active:translate-y-px focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-primary/25"
      >
        <Plus className="size-4 transition-transform duration-200 group-hover:rotate-90" />
        新建任务
      </button>

      <nav aria-label="主导航" className="mt-5 flex flex-col gap-0.5">
        <p className="px-2.5 pb-1.5 font-mono text-[9.5px] uppercase tracking-[0.2em] text-muted-foreground/65">
          视图
        </p>
        {PRIMARY.map(item => <NavButton key={item.key} item={item} />)}
      </nav>

      <div className="mt-auto pt-4">
        <div className="mb-3 h-px bg-border/70" />
        <button
          data-active={settingsActive}
          onClick={() => onChange('settings')}
          aria-current={settingsActive ? 'page' : undefined}
          aria-label={hasUpdate ? '设置，有新版本可用' : undefined}
          className="nav-item w-full text-start"
        >
          <Settings2 className={cn('size-[16px] shrink-0', settingsActive ? 'text-primary' : 'text-muted-foreground/70')} />
          <span>设置</span>
          {hasUpdate && (
            <span className="ms-auto size-1.5 rounded-full bg-primary" aria-hidden="true" />
          )}
        </button>
      </div>
    </aside>
  );
}
