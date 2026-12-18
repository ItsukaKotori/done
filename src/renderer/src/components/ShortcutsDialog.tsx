import type { ReactNode } from 'react';
import { Keyboard } from 'lucide-react';
import { isMac } from '@/lib/platform';
import { Dialog, DialogContent, DialogHeader, DialogTitle, DialogDescription } from '@/components/ui/dialog';

const GLOBAL_KEYS: Array<[string, string]> = isMac
  ? [
      ['Alt+Cmd+A', '快速添加窗口'],
      ['Alt+Cmd+W', '呼出主界面'],
      ['Alt+Cmd+S', '呼出 / 收起长条'],
    ]
  : [
      ['Ctrl+Alt+A', '快速添加窗口'],
      ['Ctrl+Alt+W', '呼出主界面'],
      ['Ctrl+Alt+S', '呼出 / 收起长条'],
    ];

const GROUPS: Array<{ title: string; items: Array<[string, string]> }> = [
  {
    title: '全局（系统级）',
    items: GLOBAL_KEYS,
  },
  {
    title: '应用内',
    items: [
      [isMac ? 'Cmd+F' : 'Ctrl+F', '在「全部任务」中搜索'],
      ['j / k', '今日视图上 / 下选择任务'],
      ['x', '完成 / 取消完成选中任务'],
      ['Space', '开始 / 暂停选中任务计时'],
      ['Enter', '编辑选中任务'],
      ['Esc', '取消选择 / 清空搜索'],
      ['?', '显示本帮助'],
    ],
  },
];

function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-6 min-w-6 shrink-0 items-center justify-center rounded-md border border-border/80 bg-card px-1.5 font-mono text-[10.5px] font-medium text-foreground/85 shadow-[0_1px_0_color-mix(in_oklch,var(--foreground)_12%,transparent)]">
      {children}
    </kbd>
  );
}

export function ShortcutsDialog({ open, onOpenChange }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[min(88vh,720px)] flex-col gap-0 overflow-hidden rounded-[22px] p-0 sm:max-w-[460px]">
        <DialogHeader className="shrink-0 gap-0 border-b border-border/60 px-6 pb-4 pe-14 pt-5">
          <p className="flex items-center gap-2 font-mono text-[10px] font-medium uppercase tracking-[0.18em] text-muted-foreground">
            <Keyboard className="size-3.5" />
            <span>KEYBOARD</span>
            <span className="size-1 rounded-full bg-primary/70" />
            <span>SHORTCUTS</span>
          </p>
          <DialogTitle className="mt-1.5 font-display text-[22px] font-semibold leading-tight tracking-[-0.025em] text-foreground">
            快捷键
          </DialogTitle>
          <DialogDescription className="mt-1 text-[11.5px] text-muted-foreground">
            全局热键可在「设置 → 快捷键」中重新录制。
          </DialogDescription>
        </DialogHeader>
        <div className="min-h-0 flex-1 space-y-5 overflow-y-auto px-6 py-5">
          {GROUPS.map(g => (
            <section key={g.title}>
              <h3 className="mb-2 flex items-center gap-2 font-mono text-[10px] font-medium uppercase tracking-[0.16em] text-muted-foreground">
                <span>{g.title}</span>
                <span className="h-px flex-1 bg-border/70" />
              </h3>
              <ul className="divide-y divide-border/50 overflow-hidden rounded-xl border border-border/70 bg-card/60">
                {g.items.map(([keys, desc]) => (
                  <li key={keys} className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-[12.5px]">
                    <span className="text-foreground/80">{desc}</span>
                    <Kbd>{keys}</Kbd>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}
