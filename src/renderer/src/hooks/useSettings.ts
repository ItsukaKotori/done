import { useEffect, useState } from 'react';
import { api } from '@/lib/api';

export function useSettings<K>(key: string, initial: K) {
  const [value, setValue] = useState<K>(initial);
  useEffect(() => {
    void api.settings.get<K>(key).then((v) => {
      if (v != null) setValue(v);
    });
  }, [key]);
  const set = async (v: K) => {
    setValue(v);
    await api.settings.set(key, v);
  };
  return [value, set] as const;
}
