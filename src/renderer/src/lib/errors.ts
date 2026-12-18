export class ApiError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = 'ApiError';
    this.code = code;
  }
}

export function toApiError(e: unknown): ApiError {
  if (e instanceof ApiError) return e;
  if (e && typeof e === 'object' && typeof (e as { code?: unknown }).code === 'string') {
    const obj = e as { code: string; message?: unknown };
    return new ApiError(
      obj.code,
      typeof obj.message === 'string' ? obj.message : String(obj.message ?? ''),
    );
  }
  if (typeof e === 'string') return new ApiError('INTERNAL', e);
  const message = (e as { message?: unknown } | null | undefined)?.message;
  return new ApiError('INTERNAL', String(message ?? e));
}
