import { useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';
import {
  CalendarDays, Clock3, Flag, Hash, Repeat2, Sparkles,
} from 'lucide-react';
import { Toaster } from '@/components/ui/sonner';
import { toast } from 'sonner';
import { BrandMark } from '@/components/Brand';
import { isMac } from '@/lib/platform';
import { api } from '@/lib/api';
import { ApiError } from '@/lib/errors';
import { todayStr } from '@shared/recurrence';
import { parsedToDraft, type ParsedTask } from '@shared/parse';
import { AI_PROVIDERS } from '@shared/ai-providers';
import { parseTaskInput } from '@/lib/nlp/rules';

export default function QuickAddView() {
  const inputRef = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [parsed, setParsed] = useState<ParsedTask | null>(null);
  const [aiBadge, setAiBadge] = useState<string | null>(null);
  const aiTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const seqRef = useRef(0);
  const failToastedRef = useRef(false);
  const providerLabelRef = useRef('AI');
  const aiEnabledRef = useRef(false);

  // 快添窗每次唤起：清输入、作废在途 AI 响应（重开即新会话，防止旧结果写进已清空的输入框）
  useEffect(() => {
    let cancelled = false;
    let off: (() => void) | undefined;
    void api
      .onQuickAddFocusInput(() => {
        if (aiTimerRef.current) {
          clearTimeout(aiTimerRef.current);
          aiTimerRef.current = null;
        }
        seqRef.current += 1;
        if (inputRef.current) {
          inputRef.current.value = '';
          inputRef.current.focus();
        }
        setParsed(null);
        setAiBadge(null);
      })
      .then((fn) => {
        if (cancelled) fn();
        else off = fn;
      });
    return () => {
      cancelled = true;
      off?.();
    };
  }, []);

  // 快添窗每次唤起刷新 provider label（徽章文案，spec §6）与启用开关（spec §1/§6：未启用不发 IPC）
  useEffect(() => {
    let cancelled = false;
    let off: (() => void) | undefined;
    void api
      .onQuickAddFocusInput(() => {
        void api.settings.get<string>('ai_provider').then((id) => {
          providerLabelRef.current =
            AI_PROVIDERS.find((p) => p.id === id)?.label ?? 'AI';
        });
        void api.settings.get<boolean>('ai_enabled').then((v) => {
          aiEnabledRef.current = v === true;
        });
      })
      .then((fn) => {
        if (cancelled) fn();
        else off = fn;
      });
    return () => {
      cancelled = true;
      off?.();
    };
  }, []);

  // 最后一次键入 400ms 后调 AI 增强；序号守卫只让最新一次请求写回
  const scheduleAi = () => {
    const v = inputRef.current?.value ?? '';
    if (aiTimerRef.current) clearTimeout(aiTimerRef.current);
    if (!aiEnabledRef.current) return; // 未启用 AI：不发 IPC、不 toast（spec §1/§6）
    const seq = ++seqRef.current;
    if (!v.trim()) return;
    aiTimerRef.current = setTimeout(() => {
      void api.ai
        .parse(v, todayStr(Date.now()))
        .then((t) => {
          if (seqRef.current === seq) {
            setParsed(t);
            setAiBadge(providerLabelRef.current);
          }
        })
        .catch((e) => {
          if (seqRef.current !== seq) return; // 已被更新的输入取代：不写状态、不花会话 toast
          const code = e instanceof ApiError ? e.code : (e as { code?: string } | undefined)?.code;
          // 未启用/未配置属预期状态，静默降级（spec §7：toast 只留给超时/网络/鉴权/非法输出）
          if (code === 'AI_DISABLED' || code === 'AI_NOT_CONFIGURED') return;
          if (!failToastedRef.current) {
            failToastedRef.current = true;
            toast.info('AI 增强暂不可用，已使用本地解析');
          }
        });
    }, 400);
  };

  // 用输入框当前值重置规则解析并重排 AI（onInput 与 compositionend 共用）
  const reparse = () => {
    const v = inputRef.current?.value ?? '';
    setParsed(v.trim() ? parseTaskInput(v, todayStr(Date.now())) : null);
    setAiBadge(null);
    scheduleAi();
  };

  const close = () => {
    void api.win.closeQuickAdd();
  };

  const currentDraft = (): { title: string; draft: ReturnType<typeof parsedToDraft> } | null => {
    const title = inputRef.current?.value.trim() ?? '';
    if (!title) return null;
    const base = parseTaskInput(title, todayStr(Date.now()));
    // 解析失败兜底（空标题）与现状一致
    const p = parsed ?? base;
    return { title, draft: parsedToDraft({ ...p, title: p.title || title }, Date.now()) };
  };

  const submit = async (openEditor: boolean) => {
    const cur = currentDraft();
    if (!cur || busy) {
      close();
      return;
    }
    setBusy(true);
    try {
      // meta-only 输入会把 parsed.title 清空，编辑器预填需回退到原文（与 currentDraft 的兜底一致）
      if (openEditor)
        await api.win.openEditor({ title: cur.title, parsed: parsed ? { ...parsed, title: parsed.title || cur.title } : null });
      else await api.todos.create(cur.draft);
      close();
    } catch (e) {
      inputRef.current?.focus();
      toast.error(String((e as Error)?.message ?? e));
    } finally {
      setBusy(false);
    }
  };

  const onInput = (e: FormEvent<HTMLInputElement>) => {
    if ((e.nativeEvent as InputEvent).isComposing) return; // IME 组合期间不解析（spec §3.2）
    reparse();
  };

  return (
    <div className="app-canvas flex h-screen flex-col overflow-hidden text-foreground">
      <header
        data-tauri-drag-region
        className="flex h-8 shrink-0 items-center justify-between gap-2 border-b border-border/55 bg-card/45 px-4 select-none"
      >
        <div data-tauri-drag-region className="flex items-center gap-2">
          <BrandMark className="size-[17px]" />
          <span
            data-tauri-drag-region
            className="font-display text-[13.5px] font-semibold leading-none tracking-[-0.03em] text-foreground"
          >
            Done<span data-tauri-drag-region className="text-primary">.</span>
          </span>
          <span data-tauri-drag-region className="h-3 w-px bg-border/80" aria-hidden="true" />
          <span
            data-tauri-drag-region
            className="font-mono text-[10px] font-medium uppercase tracking-[0.16em] text-muted-foreground"
          >
            快速添加
          </span>
        </div>
        <span
          data-tauri-drag-region
          className="font-mono text-[10px] tabular-nums tracking-[0.08em] text-muted-foreground/80"
        >
          {todayStr(Date.now())}
        </span>
      </header>

      <div className="flex min-h-0 flex-1 flex-col justify-center gap-1.5 px-4 py-1.5">
        <div className="flex min-w-0 items-center gap-3">
          <span
            aria-hidden="true"
            className="ms-1 size-2 shrink-0 rounded-full bg-primary shadow-[0_0_0_4px_color-mix(in_oklch,var(--primary)_14%,transparent)]"
          />
          <input
            ref={inputRef}
            autoFocus
            className="h-9 min-w-0 flex-1 bg-transparent font-display text-[22px] font-medium leading-9 tracking-[-0.02em] caret-primary outline-none placeholder:font-normal placeholder:tracking-normal placeholder:text-muted-foreground/45"
            placeholder={busy ? '保存中…' : '试试：每周三五下午3点开周会 #工作'}
            disabled={busy}
            onInput={onInput}
            // Chromium：compositionend 后不再补发 input 事件，必须在此用最终文本重解析，
            // 否则 IME 会话前的旧 parsed 一直滞留，Enter 会提交预编辑期的解析结果
            onCompositionEnd={reparse}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                e.preventDefault();
                void submit(e.ctrlKey || e.metaKey);
              } else if (e.key === 'Escape') {
                e.preventDefault();
                close();
              }
            }}
          />
        </div>
        <div className="flex h-6 min-w-0 items-center overflow-hidden ps-[27px] select-none">
          <Chips parsed={parsed} ai={aiBadge} />
        </div>
      </div>

      <footer className="flex h-8 shrink-0 items-center justify-between border-t border-border/50 bg-card/35 px-4 font-mono text-[10px] text-muted-foreground select-none">
        <div className="flex items-center gap-3">
          <Hint kbd="Enter">添加</Hint>
          <Hint kbd={isMac ? '⌘ Enter' : 'Ctrl+Enter'}>详细编辑</Hint>
        </div>
        <Hint kbd="Esc">关闭</Hint>
      </footer>
      <Toaster position="top-center" />
    </div>
  );
}

function Chip({ icon, children }: { icon: ReactNode; children: ReactNode }) {
  return (
    <span className="inline-flex h-5 shrink-0 items-center gap-1 rounded-full border border-border/60 bg-card/65 px-2 text-[10.5px] leading-none text-foreground/80">
      <span className="text-muted-foreground/75">{icon}</span>
      {children}
    </span>
  );
}

function Chips({ parsed, ai }: { parsed: ParsedTask | null; ai: string | null }) {
  const p = parsed;
  const empty = !p || (!p.dueDate && !p.timeOfDay && p.repeat.repeatType === 'none' && p.priority === 1 && p.tags.length === 0);
  if (empty) {
    return (
      <span className="flex items-center gap-1.5 truncate text-[10.5px] text-muted-foreground/75">
        <Sparkles className="size-3 shrink-0 opacity-60" />
        支持：日期 · 时刻 · 重复 · 优先级 · #标签
      </span>
    );
  }
  return (
    <div className="flex min-w-0 items-center gap-1.5 overflow-hidden whitespace-nowrap">
      {ai && (
        <span className="inline-flex h-5 shrink-0 items-center gap-1 rounded-full border border-primary/20 bg-primary/[0.08] px-2 text-[10px] font-medium leading-none text-primary">
          <Sparkles className="size-2.5" />
          {ai}
        </span>
      )}
      {p.dueDate && (
        <Chip icon={<CalendarDays className="size-2.5" />}>
          <span className="font-mono tabular-nums">{p.dueDate}</span>
        </Chip>
      )}
      {p.timeOfDay && (
        <Chip icon={<Clock3 className="size-2.5" />}>
          <span className="font-mono tabular-nums">{p.timeOfDay}</span>
        </Chip>
      )}
      {p.repeat.repeatType !== 'none' && (
        <Chip icon={<Repeat2 className="size-2.5" />}>{repeatLabel(p.repeat)}</Chip>
      )}
      {p.priority !== 1 && (
        <Chip icon={<Flag className="size-2.5" />}>
          <span className={p.priority === 2 ? 'text-overdue' : 'text-priority-low'}>
            {p.priority === 2 ? '高优先级' : '低优先级'}
          </span>
        </Chip>
      )}
      {p.tags.map((t) => (
        <span
          key={t}
          className="inline-flex h-5 shrink-0 items-center gap-0.5 rounded-full bg-primary/[0.07] px-2 font-mono text-[10px] leading-none text-primary"
        >
          <Hash className="size-2.5" />
          {t}
        </span>
      ))}
    </div>
  );
}

function Hint({ kbd, children }: { kbd: string; children: ReactNode }) {
  return (
    <span className="flex items-center gap-1.5">
      <kbd className="inline-flex h-[18px] items-center rounded-md border border-border/70 bg-card px-1.5 font-mono text-[9.5px] text-foreground/75 shadow-[0_1px_0_color-mix(in_oklch,var(--foreground)_10%,transparent)]">
        {kbd}
      </kbd>
      {children}
    </span>
  );
}

function repeatLabel(r: ParsedTask['repeat']): string {
  const W = ['日', '一', '二', '三', '四', '五', '六'];
  switch (r.repeatType) {
    case 'daily': return '每天';
    case 'weekly': return `每周 ${(r.repeatWeekdays ?? []).map((d) => W[d]).join('/')}`;
    case 'monthly':
      // ?? 兜底：AI 输出 by_weekday 缺 which/weekday 时渲染安全文案而非「第null个」
      return r.monthlyMode === 'by_weekday'
        ? `每月第${r.monthlyWhich === 5 ? '最后一个' : r.monthlyWhich ?? 1}个周${W[r.monthlyWeekday ?? 1]}`
        : `每月${r.monthlyDay ?? 1}号`;
    case 'custom': return `每${r.repeatInterval}天`;
    default: return '';
  }
}
