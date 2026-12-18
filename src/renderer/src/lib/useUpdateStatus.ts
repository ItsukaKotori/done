import { useEffect, useRef, useState } from 'react';
import type { UpdateStatus } from '@shared/update';
import { api } from './api';

export interface UpdateController {
  status: UpdateStatus | null;
  autoCheckPending: boolean;
  check(): Promise<void>;
  download(): Promise<void>;
  cancel(): Promise<void>;
  setAutoCheck(enabled: boolean): Promise<void>;
  openRelease(): Promise<void>;
  showDownload(): Promise<void>;
}

const SERVICE_ERROR = '更新服务暂时不可用';

function withServiceError(previous: UpdateStatus | null): UpdateStatus {
  return {
    ...(previous ?? {
      phase: 'idle',
      currentVersion: '…',
      autoCheck: true,
    }),
    phase: 'error',
    download: undefined,
    error: SERVICE_ERROR,
  };
}

export function useUpdateStatus(): UpdateController {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [autoCheckPending, setAutoCheckPending] = useState(false);
  const mountedRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    let cancelled = false;
    let off: (() => void) | undefined;

    void api
      .onUpdateChanged((next) => {
        if (mountedRef.current) setStatus(next);
      })
      .then((fn) => {
        if (cancelled) {
          fn();
          return;
        }
        off = fn;
      });

    void api.update.getStatus().then(
      (initial) => {
        if (cancelled || !mountedRef.current) return;
        // 初始读取返回前可能已收到广播，不用旧快照覆盖新状态。
        setStatus((previous) => previous ?? initial);
      },
      () => {
        if (cancelled || !mountedRef.current) return;
        setStatus((previous) => withServiceError(previous));
      },
    );

    return () => {
      cancelled = true;
      mountedRef.current = false;
      off?.();
    };
  }, []);

  async function run(action: () => Promise<UpdateStatus | void>): Promise<void> {
    try {
      const next = await action();
      if (mountedRef.current && next) setStatus(next);
    } catch {
      if (mountedRef.current) setStatus((previous) => withServiceError(previous));
    }
  }

  return {
    status,
    autoCheckPending,
    check: () => run(() => api.update.check()),
    download: () => run(() => api.update.download()),
    cancel: () => run(() => api.update.cancelDownload()),
    setAutoCheck: async (enabled) => {
      setAutoCheckPending(true);
      try {
        await run(() => api.update.setAutoCheck(enabled));
      } finally {
        if (mountedRef.current) setAutoCheckPending(false);
      }
    },
    openRelease: () => run(() => api.update.openRelease()),
    showDownload: () => run(() => api.update.showDownloaded()),
  };
}
