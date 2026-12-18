/**
 * 把键盘事件映射为 accelerator 主键（与 Rust `normalize_electron_accelerator` 的 key 语法一致）。
 * macOS 上按住 Option 会改写 e.key（如 Option+A 得到 "å"），因此优先使用与布局无关的 e.code。
 */
const CODE_MAIN_KEYS: Record<string, string> = {
  Space: 'Space',
  Tab: 'Tab',
  Enter: 'Enter',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Insert: 'Insert',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  ArrowUp: 'ArrowUp',
  ArrowDown: 'ArrowDown',
  ArrowLeft: 'ArrowLeft',
  ArrowRight: 'ArrowRight',
  Comma: ',',
  Period: '.',
  Slash: '/',
  Semicolon: ';',
  Quote: "'",
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Backquote: '`',
  Minus: '-',
  Equal: '=',
};

const NAMED_KEYS = new Set([
  'Space', 'Tab', 'Enter', 'Escape', 'Backspace', 'Delete', 'Insert', 'Home', 'End',
  'PageUp', 'PageDown', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight',
]);

const PUNCTUATION = ",./;'[]\\`-=";

export function isFunctionKey(key: string): boolean {
  const m = /^F(\d+)$/.exec(key);
  if (!m) return false;
  const n = Number(m[1]);
  return n >= 1 && n <= 24;
}

export function acceleratorKeyFromEvent(e: { key: string; code?: string }): string | null {
  const code = e.code ?? '';
  let m = /^Key([A-Z])$/.exec(code);
  if (m) return m[1];
  m = /^Digit([0-9])$/.exec(code);
  if (m) return m[1];
  if (isFunctionKey(code)) return code;
  if (Object.prototype.hasOwnProperty.call(CODE_MAIN_KEYS, code)) return CODE_MAIN_KEYS[code];

  // 无 code 时回退到 e.key；只接受 ASCII，拒绝 Option 组合产生的非 ASCII 字符
  if (e.key.length === 1) {
    const k = e.key.toUpperCase();
    if (/^[A-Z0-9]$/.test(k)) return k;
    if (PUNCTUATION.includes(k)) return k;
    return null;
  }
  if (isFunctionKey(e.key)) return e.key;
  if (NAMED_KEYS.has(e.key)) return e.key;
  return null;
}
