import type { ReactNode } from 'react';
import { parseNoteInline, type NoteBlock, type NoteInline } from '@shared/releaseNotes';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { cn } from '@/lib/utils';

/**
 * 行内内容：纯文本、粗体和行内代码，都按文字渲染。
 * muted 表示文字不单独上色，跟随容器的颜色。
 */
function renderInline(inline: NoteInline[], muted: boolean): ReactNode[] {
  return inline.map((node, index) => {
    switch (node.type) {
      case 'code':
        return (
          <code
            key={index}
            className="rounded-[4px] bg-muted px-1 py-0.5 font-mono text-[11px] text-foreground/85"
          >
            {node.text}
          </code>
        );
      case 'strong':
        return (
          <strong
            key={index}
            className={cn('font-semibold', muted ? 'text-foreground/85' : 'text-foreground')}
          >
            {node.text}
          </strong>
        );
      default:
        return (
          <span key={index} className={muted ? undefined : 'text-foreground/75'}>
            {node.text}
          </span>
        );
    }
  });
}

function renderBlock(block: NoteBlock, key: number): ReactNode {
  switch (block.type) {
    case 'heading': {
      const inline = renderInline(parseNoteInline(block.text), true);
      if (block.level === 3) {
        return (
          <h4 key={key} className="mt-4 text-[12.5px] font-semibold text-foreground/85 first:mt-0">
            {inline}
          </h4>
        );
      }
      return (
        <h3
          key={key}
          className="mt-5 font-display text-[16px] font-semibold tracking-[-0.01em] text-foreground first:mt-0"
        >
          {inline}
        </h3>
      );
    }
    case 'paragraph':
      return (
        <p key={key} className="mt-2 text-[12.5px] leading-[1.85] text-foreground/75">
          {renderInline(block.inline, false)}
        </p>
      );
    case 'quote':
      return (
        <blockquote
          key={key}
          className="mt-3 border-l-2 border-primary/40 bg-muted/40 px-3 py-2 text-[12px] leading-[1.8] text-muted-foreground"
        >
          {renderInline(block.inline, true)}
        </blockquote>
      );
    case 'list': {
      const items = block.items.map((item, index) => (
        <li key={index}>{renderInline(item, false)}</li>
      ));
      if (block.ordered) {
        return (
          <ol
            key={key}
            className="mt-2 list-decimal space-y-1 pl-5 text-[12.5px] leading-[1.8] text-foreground/75"
          >
            {items}
          </ol>
        );
      }
      return (
        <ul
          key={key}
          className="mt-2 list-disc space-y-1 pl-5 text-[12.5px] leading-[1.8] text-foreground/75"
        >
          {items}
        </ul>
      );
    }
    case 'code':
      return (
        <pre
          key={key}
          className="mt-3 overflow-x-auto rounded-xl bg-muted/60 px-3 py-2 font-mono text-[11px] leading-[1.7] text-foreground/80"
        >
          <code>{block.code}</code>
        </pre>
      );
    default:
      return null;
  }
}

function ReleaseNotesContent({ blocks }: { blocks: NoteBlock[] }): ReactNode {
  // 开头的一级标题和对话框标题重复，不再显示。
  const [first, ...rest] = blocks;
  const visible = first !== undefined && first.type === 'heading' && first.level === 1 ? rest : blocks;

  if (visible.length === 0) {
    return <p className="text-[12.5px] leading-[1.85] text-muted-foreground">这个版本没有提供更新内容。</p>;
  }

  return <div>{visible.map((block, index) => renderBlock(block, index))}</div>;
}

export function ReleaseNotesDialog(props: {
  open: boolean;
  title: string;
  description?: string;
  blocks: NoteBlock[];
  onOpenChange(open: boolean): void;
  footer?: ReactNode;
}) {
  const { open, title, description, blocks, onOpenChange, footer } = props;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        {...(description === undefined && { 'aria-describedby': undefined })}
        className="flex max-h-[min(76vh,680px)] w-full flex-col gap-0 rounded-[20px] p-6 sm:max-w-[560px]"
      >
        <DialogHeader className="gap-1.5 pr-8">
          <DialogTitle className="font-display text-[20px] font-semibold leading-tight tracking-[-0.02em] text-foreground">
            {title}
          </DialogTitle>
          {description !== undefined && (
            <DialogDescription className="text-[11.5px] leading-relaxed text-muted-foreground">
              {description}
            </DialogDescription>
          )}
        </DialogHeader>

        <div className="mt-4 min-h-0 flex-1 overflow-y-auto pr-2">
          <ReleaseNotesContent blocks={blocks} />
        </div>

        {footer !== undefined && (
          <div className="mt-5 flex justify-end gap-2 border-t border-border/55 pt-4">{footer}</div>
        )}
      </DialogContent>
    </Dialog>
  );
}
