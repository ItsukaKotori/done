import { describe, it, expect } from 'vitest';
import { defaultHotkeysFor } from '@/lib/platform';

describe('defaultHotkeysFor', () => {
  it('macOS 默认 Alt+Cmd 系', () => {
    expect(defaultHotkeysFor(true)).toEqual({
      quickadd: 'Alt+Cmd+A', showMain: 'Alt+Cmd+W', toggleStrip: 'Alt+Cmd+S',
    });
  });
  it('非 mac 保留既有默认', () => {
    expect(defaultHotkeysFor(false)).toEqual({
      quickadd: 'Ctrl+Alt+A', showMain: 'Ctrl+Alt+W', toggleStrip: 'Ctrl+Alt+S',
    });
  });
});
