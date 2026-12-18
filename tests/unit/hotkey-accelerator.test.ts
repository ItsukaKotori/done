import { describe, it, expect } from 'vitest';
import { acceleratorKeyFromEvent, isFunctionKey } from '@/lib/hotkey';

describe('acceleratorKeyFromEvent', () => {
  it('Option+字母：e.key 被改写成非 ASCII，仍按 e.code 取字母', () => {
    expect(acceleratorKeyFromEvent({ key: 'å', code: 'KeyA' })).toBe('A');
    expect(acceleratorKeyFromEvent({ key: '∑', code: 'KeyW' })).toBe('W');
  });

  it('Option+Shift+字母取大写', () => {
    expect(acceleratorKeyFromEvent({ key: 'Å', code: 'KeyW' })).toBe('W');
  });

  it('Cmd+数字取数字', () => {
    expect(acceleratorKeyFromEvent({ key: '9', code: 'Digit9' })).toBe('9');
  });

  it('Option+标点映射为 ASCII 标点', () => {
    expect(acceleratorKeyFromEvent({ key: '≤', code: 'Comma' })).toBe(',');
    expect(acceleratorKeyFromEvent({ key: '–', code: 'Minus' })).toBe('-');
  });

  it('空格与方向键映射为 Rust 可识别的键名', () => {
    expect(acceleratorKeyFromEvent({ key: ' ', code: 'Space' })).toBe('Space');
    expect(acceleratorKeyFromEvent({ key: 'ArrowUp', code: 'ArrowUp' })).toBe('ArrowUp');
  });

  it('功能键 F1–F24 保留', () => {
    expect(acceleratorKeyFromEvent({ key: 'F5', code: 'F5' })).toBe('F5');
    expect(acceleratorKeyFromEvent({ key: 'F24', code: 'F24' })).toBe('F24');
  });

  it('仅按修饰键返回 null（不误报快捷键失败）', () => {
    expect(acceleratorKeyFromEvent({ key: 'Alt', code: 'AltLeft' })).toBeNull();
    expect(acceleratorKeyFromEvent({ key: 'Meta', code: 'MetaLeft' })).toBeNull();
    expect(acceleratorKeyFromEvent({ key: 'Shift', code: 'ShiftRight' })).toBeNull();
  });

  it('没有 e.code 时回退到 ASCII e.key，拒绝非 ASCII', () => {
    expect(acceleratorKeyFromEvent({ key: 'a' })).toBe('A');
    expect(acceleratorKeyFromEvent({ key: 'F2' })).toBe('F2');
    expect(acceleratorKeyFromEvent({ key: 'å' })).toBeNull();
  });
});

describe('isFunctionKey', () => {
  it('只接受 F1–F24', () => {
    expect(isFunctionKey('F1')).toBe(true);
    expect(isFunctionKey('F24')).toBe(true);
    expect(isFunctionKey('F0')).toBe(false);
    expect(isFunctionKey('F25')).toBe(false);
    expect(isFunctionKey('A')).toBe(false);
  });
});
