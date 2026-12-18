import brandMarkUrl from '@/assets/brand-mark.png';
import { cn } from '@/lib/utils';

/** 叶形丝带标记：与应用图标同源，用作标题栏、快添窗与关于卡片的品牌标记 */
export function BrandMark({ className, dragRegion = true }: { className?: string; dragRegion?: boolean }) {
  return (
    <span
      aria-hidden="true"
      data-tauri-drag-region={dragRegion ? true : undefined}
      className={cn(
        'relative inline-flex size-[19px] shrink-0 select-none overflow-hidden rounded-[22.5%] shadow-[0_1px_2px_color-mix(in_oklch,var(--foreground)_18%,transparent)] ring-1 ring-foreground/[0.06]',
        className,
      )}
    >
      <img
        src={brandMarkUrl}
        alt=""
        draggable={false}
        className="pointer-events-none size-full object-cover"
      />
    </span>
  );
}

export function Wordmark({ className }: { className?: string }) {
  return (
    <span
      data-tauri-drag-region
      className={cn('font-display text-[15px] font-semibold leading-none tracking-[-0.03em] text-foreground', className)}
    >
      Done<span data-tauri-drag-region className="text-primary">.</span>
    </span>
  );
}
