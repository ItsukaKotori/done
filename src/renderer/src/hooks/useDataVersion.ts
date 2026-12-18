import { useEffect, useState } from 'react';
import { api } from '@/lib/api';

/** 数据变更广播时自增；作为所有查询 useEffect 的依赖 */
export function useDataVersion(): number {
  const [v, setV] = useState(0);
  useEffect(() => {
    let off: (() => void) | undefined;
    let cancelled = false;
    void api.onDataChanged(() => setV((x) => x + 1)).then((fn) => {
      if (cancelled) fn();
      else off = fn;
    });
    return () => {
      cancelled = true;
      off?.();
    };
  }, []);
  return v;
}
