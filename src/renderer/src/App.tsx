import { useEffect } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import QuickAddView from './views/QuickAddView';
import MainShell from './views/MainShell';
import StripView from './views/StripView';
import { applyTheme, type ThemeMode } from './lib/theme';
import { api } from './lib/api';

const isThemeMode = (v: unknown): v is ThemeMode =>
  v === 'light' || v === 'dark' || v === 'system';

/** 三个窗口（主窗 / 快添 / 长条）共用主题应用：启动读设置，跟随系统时监听系统变化 */
function useAppTheme() {
  useEffect(() => {
    let cancelled = false;
    let off: (() => void) | undefined;
    const load = () => {
      void api.settings.get<string>('theme').then((v) => {
        if (!cancelled) applyTheme(isThemeMode(v) ? v : 'system');
      });
    };
    load();
    void api.onDataChanged(load).then((fn) => {
      if (cancelled) fn();
      else off = fn;
    });
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onMq = () => {
      void api.settings.get<string>('theme').then((v) => {
        if ((v ?? 'system') === 'system') applyTheme('system');
      });
    };
    mq.addEventListener('change', onMq);
    return () => {
      cancelled = true;
      off?.();
      mq.removeEventListener('change', onMq);
    };
  }, []);
}

export default function App() {
  useAppTheme();
  const label = getCurrentWindow().label;
  if (label === 'quickadd') return <QuickAddView />;
  if (label === 'strip') return <StripView />;
  return <MainShell />;
}
