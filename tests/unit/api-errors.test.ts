import { describe, it, expect } from 'vitest';
import { ApiError, toApiError } from '@/lib/errors';

describe('toApiError', () => {
  it('保留结构化 code/message', () => {
    const e = toApiError({ code: 'AI_DISABLED', message: '智能快添未启用' });
    expect(e).toBeInstanceOf(ApiError);
    expect(e.code).toBe('AI_DISABLED');
    expect(e.message).toBe('智能快添未启用');
    expect(e.name).toBe('ApiError');
  });

  it('ApiError 原样返回', () => {
    const orig = new ApiError('HOTKEY_CONFLICT', '占用');
    expect(toApiError(orig)).toBe(orig);
  });

  it('字符串与未知错误归为 INTERNAL', () => {
    expect(toApiError('boom').code).toBe('INTERNAL');
    expect(toApiError('boom').message).toBe('boom');
    expect(toApiError(new Error('x')).code).toBe('INTERNAL');
    expect(toApiError({ foo: 1 }).code).toBe('INTERNAL');
  });
});
