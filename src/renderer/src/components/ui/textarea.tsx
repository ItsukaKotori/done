import * as React from "react"
import { cn } from "cn"

function Textarea({ className, ...props }: React.ComponentProps<"textarea">) {
  return (
    <textarea
      data-slot="textarea"
      className={cn(
        "flex field-sizing-content min-h-[68px] w-full resize-none rounded-xl border border-border bg-card/60 px-3 py-2 text-[13px] leading-relaxed text-foreground shadow-[inset_0_1px_0_color-mix(in_oklch,var(--foreground)_3%,transparent)] transition-[border-color,box-shadow,background-color] outline-none placeholder:text-muted-foreground/55 focus-visible:border-primary/55 focus-visible:bg-card focus-visible:ring-3 focus-visible:ring-primary/15 disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20",
        className
      )}
      {...props}
    />
  )
}

export { Textarea }
