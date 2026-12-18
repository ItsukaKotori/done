import { ChevronDown, Minus, Square, X } from 'lucide-react';
import { isMac } from '@/lib/platform';
import { api } from '@/lib/api';
import { BrandMark, Wordmark } from '@/components/Brand';

/** 无边框主窗的标题栏：拖拽区 + 品牌 + 收起长条；win 自绘三键；mac 上窗口控制归系统红绿灯（规格 §5） */
export function Titlebar() {
  return (
    <header
      data-tauri-drag-region
      className="relative flex h-9 shrink-0 items-center border-b border-border/70 bg-background/80"
    >
      {/* 品牌铭牌：mac 左移让位红绿灯（ps-20 ≈ 红绿灯区宽） */}
      <div
        data-tauri-drag-region
        className={`flex items-center gap-2.5 select-none ${isMac ? 'ps-[82px]' : 'ps-3.5'}`}
      >
        <BrandMark />
        <Wordmark />
        <span data-tauri-drag-region className="hidden h-3 w-px bg-border/90 sm:block" />
        <span data-tauri-drag-region className="hidden text-[11px] text-muted-foreground/75 sm:block">日常任务台</span>
      </div>

      <div className="ms-auto flex h-full items-center">
        <button
          className="me-1.5 flex h-7 items-center gap-1.5 rounded-full px-2.5 text-[11px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40"
          aria-label="收起为长条"
          title="收起为长条"
          onClick={() => void api.win.collapseStrip()}
        >
          <ChevronDown className="size-3.5" />
          <span className="hidden md:inline">收起为长条</span>
        </button>
        {/* win：自绘三键（关窗=隐藏到托盘）；mac：红绿灯归系统，红=关窗应用留后台 */}
        {!isMac && (
          <div className="flex h-full">
            <button
              className="flex h-full w-10 items-center justify-center text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
              aria-label="最小化"
              onClick={() => void api.win.minimize()}
            >
              <Minus className="size-3.5" />
            </button>
            <button
              className="flex h-full w-10 items-center justify-center text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
              aria-label="最大化或还原"
              onClick={() => void api.win.maximizeToggle()}
            >
              <Square className="size-3" />
            </button>
            <button
              className="flex h-full w-10 items-center justify-center text-muted-foreground transition-colors hover:bg-destructive hover:text-white"
              aria-label="隐藏到托盘"
              onClick={() => void api.win.hideToTray()}
            >
              <X className="size-3.5" />
            </button>
          </div>
        )}
      </div>
    </header>
  );
}
