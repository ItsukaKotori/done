import { useEffect, useMemo, useState, type ReactNode } from 'react';
import {
  Bell, Check, Database, Download, FileText, FolderOpen, Info, Keyboard, KeyRound, Loader2,
  Monitor, Moon, PlugZap, RefreshCw, ShieldCheck, SlidersHorizontal, Sparkles, Sun,
  TriangleAlert,
} from 'lucide-react';
import { Switch } from '@/components/ui/switch';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Badge } from '@/components/ui/badge';
import { AI_PROVIDERS } from '@shared/ai-providers';
import { parseReleaseNotes } from '@shared/releaseNotes';
import { AiProviderIcon } from '@/components/AiProviderIcon';
import { BrandMark } from '@/components/Brand';
import { HotkeyRecorder } from '@/components/HotkeyRecorder';
import { ReleaseNotesDialog } from '@/components/ReleaseNotesDialog';
import { toast } from 'sonner';
import { useSettings } from '@/hooks/useSettings';
import { applyTheme, type ThemeMode } from '@/lib/theme';
import { defaultHotkeysFor, isMac } from '@/lib/platform';
import { api } from '@/lib/api';
import type { UpdateController } from '@/lib/useUpdateStatus';
import { cn } from '@/lib/utils';
import changelogText from '../../../../CHANGELOG.md?raw';

const isThemeMode = (v: unknown): v is ThemeMode =>
  v === 'light' || v === 'dark' || v === 'system';

function formatPublishedAt(value: string): string {
  const datePart = /^\d{4}-\d{2}-\d{2}/.exec(value);
  if (datePart) return datePart[0];
  const parsed = new Date(value);
  return Number.isNaN(parsed.getTime()) ? value : parsed.toISOString().slice(0, 10);
}

function formatMegabytes(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function SettingsView({ update }: { update: UpdateController }) {
  // 开机自启：真相来自系统（规格 §5.4 回显真实状态）
  const [autostart, setAutostart] = useState<boolean | null>(null);
  useEffect(() => {
    void api.autostart.get().then(setAutostart);
  }, []);
  const toggleAuto = async (v: boolean) => {
    try {
      await api.autostart.set(v);
      setAutostart(await api.autostart.get()); // 再读一次防系统侧失败
    } catch (e) {
      toast.error(String((e as Error)?.message ?? e));
    }
  };

  // 主题
  const [theme, setTheme] = useSettings<string>('theme', 'system');
  const changeTheme = (m: string) => {
    const t: ThemeMode = isThemeMode(m) ? m : 'system';
    void setTheme(t);
    applyTheme(t);
  };

  // 通知
  const [sound, setSound] = useSettings<boolean>('notify_sound', true);
  const [notifyOk, setNotifyOk] = useState(true);
  useEffect(() => {
    void api.notifySupported().then(setNotifyOk);
  }, []);

  // 快捷键（三个全局热键）
  const [hotkeys, setHotkeys] = useState(() => defaultHotkeysFor(isMac));
  useEffect(() => {
    void api.settings.get<string>('quickadd_shortcut')
      .then(v => { if (v) setHotkeys(h => ({ ...h, quickadd: v })); });
    void api.settings.get<string>('show_main_shortcut')
      .then(v => { if (v) setHotkeys(h => ({ ...h, showMain: v })); });
    void api.settings.get<string>('toggle_strip_shortcut')
      .then(v => { if (v) setHotkeys(h => ({ ...h, toggleStrip: v })); });
  }, []);

  // 数据
  const [dbPath, setDbPath] = useState('');
  useEffect(() => {
    void api.dbPath().then(setDbPath);
  }, []);

  const exportData = async () => {
    try {
      const r = await api.exportData();
      if (r.saved && r.path) toast.success(`已导出到 ${r.path}`);
    } catch (e) {
      toast.error(String((e as Error)?.message ?? e));
    }
  };

  const exportLogs = async () => {
    try {
      const r = await api.exportLogs();
      if (r.saved && r.path) toast.success(`日志已导出到 ${r.path}`);
    } catch (e) {
      toast.error(String((e as Error)?.message ?? e));
    }
  };

  // 智能快添（AI）
  const [aiEnabled, setAiEnabled] = useSettings<boolean>('ai_enabled', false);
  const [aiProvider, setAiProvider] = useSettings<string>('ai_provider', 'deepseek');
  const [aiModel, setAiModel] = useSettings<string>('ai_model', '');
  const [aiBaseUrl, setAiBaseUrl] = useSettings<string>('ai_base_url', '');
  const [keyInput, setKeyInput] = useState('');
  const [keyHint, setKeyHint] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);
  useEffect(() => {
    // 失败（如 key 解密异常）静默回落未保存态，不进全局 unhandledrejection toast
    api.ai.keyHint().then(setKeyHint).catch(() => setKeyHint(null));
  }, []);

  const preset = AI_PROVIDERS.find((p) => p.id === aiProvider) ?? AI_PROVIDERS[0];

  const saveKey = async () => {
    try {
      await api.ai.setKey(keyInput.trim());
      setKeyInput('');
      setKeyHint(await api.ai.keyHint());
      toast.success('API Key 已加密保存');
    } catch (e) {
      toast.error(String((e as Error)?.message ?? e));
    }
  };

  const testConn = async () => {
    setTesting(true);
    try {
      await api.ai.testConnection();
      toast.success('连接成功');
    } catch (e) {
      toast.error(String((e as Error)?.message ?? e));
    } finally {
      setTesting(false);
    }
  };

  const themeValue = isThemeMode(theme) ? theme : 'system';

  // 版本更新
  const updateStatus = update.status;
  const latest = updateStatus?.latest;
  const downloaded = updateStatus?.downloaded;
  const progress = updateStatus?.download;
  const checking = updateStatus?.phase === 'checking';
  const downloading = updateStatus?.phase === 'downloading' || progress !== undefined;
  const autoCheck = updateStatus?.autoCheck ?? true;
  const downloadedMatchesLatest =
    latest !== undefined && downloaded !== undefined && downloaded.tag === latest.tag;
  const downloadPercent =
    progress && progress.total !== null && progress.total > 0
      ? Math.min(100, Math.round((progress.received / progress.total) * 100))
      : null;
  // 只播报阶段变化，不播报下载百分比，避免淹没屏幕阅读器。
  const liveMessage = ((): string => {
    if (updateStatus?.error) return updateStatus.error;
    switch (updateStatus?.phase) {
      case 'checking':
        return '正在检查更新';
      case 'up-to-date':
        return '当前已是最新版本';
      case 'available':
        return latest ? `发现新版本 ${latest.tag}` : '';
      case 'downloading':
        return '正在下载更新';
      case 'downloaded':
        return downloaded ? `已下载 ${downloaded.tag}` : '更新已下载';
      default:
        return '';
    }
  })();
  const [notesView, setNotesView] = useState<'release' | 'changelog' | null>(null);
  // 正文不变就不重复解析：更新状态每次变化都会重画设置面板。
  const changelogBlocks = useMemo(() => parseReleaseNotes(changelogText), []);
  const releaseBlocks = useMemo(() => parseReleaseNotes(latest?.notes ?? ''), [latest?.notes]);

  return (
    <div className="app-canvas h-full overflow-y-auto">
      <div className="mx-auto w-full max-w-[1180px] px-7 pb-12 pt-6">
        <header className="view-enter flex flex-wrap items-end justify-between gap-3">
          <div>
            <p className="flex items-center gap-2 font-mono text-[10.5px] font-medium tracking-[0.18em] text-muted-foreground">
              <span>PREFERENCES</span>
              <span className="size-1 rounded-full bg-primary/70" />
              <span>LOCAL ONLY</span>
            </p>
            <h1 className="mt-1.5 font-display text-[30px] font-semibold leading-tight tracking-[-0.035em] text-foreground">
              设置
            </h1>
          </div>
          <p className="flex items-center gap-1.5 text-[11.5px] text-muted-foreground">
            <ShieldCheck className="size-3.5 text-primary/75" />
            所有设置与数据只保存在这台电脑
          </p>
        </header>

        <div className="settings-layout mt-5">
          <div className="settings-columns">
            <div className="settings-column">
          {/* 通用 */}
          <SettingsCard eyebrow="GENERAL" title="通用" icon={<SlidersHorizontal className="size-4" />}>
            <div className="divide-y divide-border/55">
              <Row
                title="开机自启"
                desc="登录后静默启动到系统托盘，保证提醒随时送达"
              >
                <Switch
                  checked={!!autostart}
                  onCheckedChange={v => void toggleAuto(v)}
                  disabled={autostart === null}
                />
              </Row>

              <Row title="外观" desc="主题会立即应用到主窗、快添与长条">
                <Tabs value={themeValue} onValueChange={changeTheme}>
                  <TabsList>
                    <TabsTrigger value="light" className="gap-1.5">
                      <Sun className="size-3.5" />
                      浅色
                    </TabsTrigger>
                    <TabsTrigger value="dark" className="gap-1.5">
                      <Moon className="size-3.5" />
                      深色
                    </TabsTrigger>
                    <TabsTrigger value="system" className="gap-1.5">
                      <Monitor className="size-3.5" />
                      跟随系统
                    </TabsTrigger>
                  </TabsList>
                </Tabs>
              </Row>

              <Row title="通知声音" desc="提醒与操作反馈的提示音">
                <Switch checked={sound} onCheckedChange={v => void setSound(v)} />
              </Row>

              <Row title="测试通知" desc="发送一条系统通知，确认提醒可以送达">
                <Button
                  variant="outline"
                  size="sm"
                  className="rounded-full"
                  onClick={() => api.notifyTest()
                    .then(() => toast.success('测试通知已发送'))
                    .catch(e => {
                      setNotifyOk(false);
                      toast.error(String((e as Error)?.message ?? e));
                    })}
                >
                  <Bell className="size-3.5" />
                  发送测试通知
                </Button>
              </Row>

              {!notifyOk && (
                <div className="flex flex-wrap items-center gap-3 border-t border-due/25 bg-due/[0.06] px-5 py-3.5">
                  <span className="grid size-8 shrink-0 place-items-center rounded-full bg-due/10 text-due">
                    <TriangleAlert className="size-4" />
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="text-[12.5px] font-medium text-due">系统通知权限已关闭</p>
                    <p className="mt-0.5 text-[11.5px] text-muted-foreground">提醒无法送达，请在系统设置中允许本应用发送通知</p>
                  </div>
                  <Button size="sm" variant="outline" className="rounded-full border-due/35 text-due hover:bg-due/10 hover:text-due" onClick={() => void api.openNotifySettings()}>
                    打开系统通知设置
                  </Button>
                </div>
              )}
            </div>
          </SettingsCard>

          {/* 快捷键 */}
          <SettingsCard eyebrow="SHORTCUTS" title="快捷键" icon={<Keyboard className="size-4" />}>
            <div className="divide-y divide-border/55">
              <Row title="快速添加" desc="任意界面下唤起快添小窗" stack>
                <HotkeyRecorder
                  value={hotkeys.quickadd}
                  onSave={async (a) => {
                    await api.hotkey.set(a);
                    setHotkeys(h => ({ ...h, quickadd: a }));
                  }}
                />
              </Row>
              <Row title="呼出主界面" desc="从后台显示 Done. 主窗口" stack>
                <HotkeyRecorder
                  value={hotkeys.showMain}
                  onSave={async (a) => {
                    await api.hotkey.setShowMain(a);
                    setHotkeys(h => ({ ...h, showMain: a }));
                  }}
                />
              </Row>
              <Row title="呼出 / 收起长条" desc="在桌面小长条与主窗之间切换" stack>
                <HotkeyRecorder
                  value={hotkeys.toggleStrip}
                  onSave={async (a) => {
                    await api.hotkey.setToggleStrip(a);
                    setHotkeys(h => ({ ...h, toggleStrip: a }));
                  }}
                />
              </Row>
            </div>
          </SettingsCard>
            </div>

            <div className="settings-column">
          {/* 智能快添 */}
          <SettingsCard
            eyebrow="SMART QUICK ADD"
            title="智能快添"
            icon={<Sparkles className="size-4" />}
            action={
              <Badge variant={aiEnabled ? 'default' : 'outline'} className={cn('rounded-full', !aiEnabled && 'text-muted-foreground')}>
                {aiEnabled ? '已启用' : '未启用'}
              </Badge>
            }
          >
            <div className="space-y-4 p-5">
              <div className="flex items-center justify-between gap-4 rounded-xl border border-border/70 bg-card px-3.5 py-3 shadow-[0_1px_2px_color-mix(in_oklch,var(--foreground)_4%,transparent)]">
                <div className="min-w-0">
                  <p className="text-[13px] font-medium text-foreground">启用 AI 增强</p>
                  <p className="mt-0.5 text-[11.5px] leading-relaxed text-muted-foreground">用自然语言描述任务与时间，由所选服务商解析</p>
                </div>
                <Switch checked={aiEnabled ?? false} onCheckedChange={(v) => void setAiEnabled(v)} />
              </div>

              <div className="space-y-2">
                <div className="flex items-baseline justify-between gap-2">
                  <span className="text-[12px] font-medium text-foreground/85">服务商</span>
                  <span className="truncate font-mono text-[10px] text-muted-foreground">{preset.label}</span>
                </div>
                <div role="radiogroup" aria-label="AI 服务商" className="grid grid-cols-2 gap-2">
                  {AI_PROVIDERS.map((p) => {
                    const selected = p.id === aiProvider;
                    return (
                      <button
                        key={p.id}
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        onClick={() => { void setAiProvider(p.id); void setAiModel(''); }}
                        className={cn(
                          'group flex items-center gap-2.5 rounded-xl border px-3 py-2.5 text-start transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/35',
                          p.id === 'custom' && 'col-span-2',
                          selected
                            ? 'border-primary/45 bg-primary/[0.06] shadow-[0_0_0_1px_color-mix(in_oklch,var(--primary)_28%,transparent)]'
                            : 'border-border/70 bg-card hover:border-border hover:bg-muted/35',
                        )}
                      >
                        <AiProviderIcon provider={p.id} className="size-7" />
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[12.5px] font-medium text-foreground">{p.label}</span>
                          <span className="mt-0.5 block truncate font-mono text-[9.5px] text-muted-foreground">
                            {p.defaultModel || 'OpenAI 兼容接口'}
                          </span>
                        </span>
                        <span
                          className={cn(
                            'grid size-4 shrink-0 place-items-center rounded-full border transition-colors',
                            selected ? 'border-primary bg-primary text-primary-foreground' : 'border-border/80 text-transparent',
                          )}
                        >
                          <Check className="size-2.5" strokeWidth={3} />
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <Field
                label="模型名"
                hint={`留空使用默认 ${preset.defaultModel || '—'}`}
              >
                <Input
                  className="h-10 rounded-xl"
                  value={aiModel}
                  onChange={(e) => void setAiModel(e.target.value)}
                  placeholder={preset.defaultModel || '模型名'}
                />
              </Field>

              {aiProvider === 'custom' && (
                <Field label="Base URL" hint="OpenAI 兼容接口地址">
                  <Input
                    className="h-10 rounded-xl font-mono text-[12px]"
                    value={aiBaseUrl}
                    onChange={(e) => void setAiBaseUrl(e.target.value)}
                    placeholder="https://example.com/v1"
                  />
                </Field>
              )}

              <Field
                label="API Key"
                hint={keyHint ? `已保存 · ${keyHint}` : '未保存'}
                hintTone={keyHint ? 'saved' : 'empty'}
              >
                <div className="flex gap-2">
                  <div className="relative min-w-0 flex-1">
                    <KeyRound className="pointer-events-none absolute start-3 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/70" />
                    <Input
                      className="h-10 w-full rounded-xl ps-8 font-mono text-[12px]"
                      type="password"
                      value={keyInput}
                      onChange={(e) => setKeyInput(e.target.value)}
                      placeholder="sk-…"
                    />
                  </div>
                  <Button
                    variant="outline"
                    className="h-10 shrink-0 rounded-full px-4"
                    disabled={!keyInput.trim()}
                    onClick={() => void saveKey()}
                  >
                    保存
                  </Button>
                </div>
              </Field>

              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border/55 pt-4">
                <p className="flex min-w-0 flex-1 items-start gap-1.5 text-[11px] leading-relaxed text-muted-foreground">
                  <ShieldCheck className="mt-0.5 size-3.5 shrink-0 text-primary/70" />
                  <span>启用后输入文本将发送至所选服务商；未启用时使用本地规则解析，任务不会离开这台电脑。密钥仅保存在本机。</span>
                </p>
                <Button variant="outline" size="sm" className="shrink-0 rounded-full" disabled={testing} onClick={() => void testConn()}>
                  {testing
                    ? <Loader2 className="size-3.5 animate-spin" />
                    : <PlugZap className="size-3.5" />}
                  {testing ? '测试中…' : '测试连接'}
                </Button>
              </div>
            </div>
          </SettingsCard>

          {/* 数据 */}
          <SettingsCard eyebrow="DATA" title="数据" icon={<Database className="size-4" />}>
            <div className="space-y-3.5 p-5">
              <div className="rounded-xl border border-border/70 bg-muted/35 px-3 py-2.5">
                <p className="mb-1 font-mono text-[9.5px] uppercase tracking-[0.14em] text-muted-foreground">数据库位置</p>
                <p className="break-all font-mono text-[11px] leading-relaxed text-foreground/80">{dbPath || '…'}</p>
              </div>
              <div className="flex flex-wrap gap-2">
                <Button variant="outline" size="sm" className="rounded-full" onClick={() => void api.openDbFolder()}>
                  <FolderOpen className="size-3.5" />
                  打开所在文件夹
                </Button>
                <Button variant="outline" size="sm" className="rounded-full" onClick={() => void exportData()}>
                  <Download className="size-3.5" />
                  导出数据…
                </Button>
                <Button variant="outline" size="sm" className="rounded-full" onClick={() => void exportLogs()}>
                  <FileText className="size-3.5" />
                  导出日志…
                </Button>
              </div>
              <p className="flex items-start gap-1.5 text-[11px] leading-relaxed text-muted-foreground">
                <Info className="mt-0.5 size-3 shrink-0" />
                数据库损坏时将自动备份为 todo.db.corrupt.&lt;时间戳&gt; 并重建空库
              </p>
            </div>
          </SettingsCard>
            </div>
          </div>

          {/* 更新与关于 */}
          <SettingsCard
            eyebrow="UPDATES"
            title="更新与关于"
            icon={<RefreshCw className="size-4" />}
            action={
              <button
                type="button"
                onClick={() => setNotesView('changelog')}
                className="font-mono text-[10.5px] text-muted-foreground underline-offset-2 transition-colors hover:text-primary hover:underline"
              >
                更新日志
              </button>
            }
          >
            <div className="space-y-4 p-5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className={cn('flex items-center gap-2', update.autoCheckPending && 'opacity-60')}>
                  <Switch
                    id="update-auto-check"
                    aria-label="启动时检查更新"
                    checked={autoCheck}
                    disabled={update.autoCheckPending || !updateStatus}
                    onCheckedChange={(v) => {
                      if (update.autoCheckPending) return;
                      void update.setAutoCheck(v);
                    }}
                  />
                  <label htmlFor="update-auto-check" className="text-[12.5px] text-foreground/85">
                    启动时检查更新
                  </label>
                </div>
                <Button
                  variant="outline"
                  size="sm"
                  className="rounded-full"
                  disabled={checking || downloading || !updateStatus}
                  aria-busy={checking}
                  onClick={() => void update.check()}
                >
                  <RefreshCw className={cn('size-3.5', checking && 'animate-spin')} />
                  {checking ? '正在检查…' : '检查更新'}
                </Button>
              </div>

              <div className="space-y-2.5 border-t border-border/55 pt-4">
                <span role="status" aria-live="polite" className="sr-only">
                  {liveMessage}
                </span>

                {updateStatus?.phase === 'up-to-date' && (
                  <p className="text-[12px] text-muted-foreground">当前已是最新版本</p>
                )}

                {latest && (
                  <div className="rounded-xl border border-border/70 bg-muted/35 px-4 py-3">
                    <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
                      <span className="text-[12.5px] text-foreground/85">
                        发现 <strong className="font-semibold text-primary">{latest.tag}</strong>
                      </span>
                      <span className="font-mono text-[10.5px] text-muted-foreground">
                        发布于 {formatPublishedAt(latest.publishedAt)}
                      </span>
                    </div>
                    <div className="mt-2.5 flex flex-wrap items-center gap-2">
                      {!downloadedMatchesLatest && (
                        <Button
                          size="sm"
                          className="rounded-full"
                          disabled={downloading}
                          onClick={() => void update.download()}
                        >
                          <Download className="size-3.5" />
                          下载更新
                        </Button>
                      )}
                      <Button
                        variant="outline"
                        size="sm"
                        className="rounded-full"
                        onClick={() => setNotesView('release')}
                      >
                        更新内容
                      </Button>
                    </div>
                  </div>
                )}

                {downloading && (
                  <div className="rounded-xl border border-border/70 bg-muted/35 px-4 py-3">
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-[12.5px] text-foreground/85">
                        下载中{downloadPercent !== null ? ` ${downloadPercent}%` : ''}
                      </span>
                      <button
                        type="button"
                        onClick={() => void update.cancel()}
                        className="flex-none text-[11.5px] text-primary underline-offset-2 transition-colors hover:underline"
                      >
                        取消
                      </button>
                    </div>
                    <div
                      role="progressbar"
                      aria-label="更新下载进度"
                      aria-valuemin={0}
                      aria-valuemax={100}
                      aria-valuenow={downloadPercent ?? undefined}
                      className="mt-2 h-1.5 overflow-hidden rounded-full bg-muted"
                    >
                      <div
                        className={cn(
                          'h-full rounded-full bg-primary transition-[width] duration-200',
                          downloadPercent === null && 'animate-pulse',
                        )}
                        style={{ width: downloadPercent !== null ? `${downloadPercent}%` : '35%' }}
                      />
                    </div>
                    <div className="mt-1.5 font-mono text-[10.5px] text-muted-foreground">
                      {progress
                        ? progress.total !== null && downloadPercent !== null
                          ? `${formatMegabytes(progress.received)} / ${formatMegabytes(progress.total)}`
                          : `已接收 ${formatMegabytes(progress.received)}`
                        : '正在准备下载…'}
                    </div>
                  </div>
                )}

                {downloaded && (
                  <div className="rounded-xl border border-border/70 bg-muted/35 px-4 py-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-[12.5px] font-medium text-foreground">
                        已下载并校验{' '}
                        <strong className="font-semibold text-primary">{downloaded.tag}</strong>
                      </span>
                      <Button
                        variant="outline"
                        size="sm"
                        className="rounded-full"
                        onClick={() => void update.showDownload()}
                      >
                        <FolderOpen className="size-3.5" />
                        在 Finder 中显示
                      </Button>
                    </div>
                    <p className="mt-1.5 text-[11px] leading-relaxed text-muted-foreground">
                      退出 Done. 后打开 dmg，把 Done 拖进「应用程序」并替换旧版本。
                    </p>
                  </div>
                )}

                {updateStatus?.error && (
                  <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-due/30 bg-due/[0.06] px-3.5 py-2.5 text-[12px] leading-relaxed text-due">
                    <span>{updateStatus.error}</span>
                    {!latest && (
                      <button
                        type="button"
                        onClick={() => void update.check()}
                        className="flex-none underline underline-offset-2 transition-opacity hover:opacity-80"
                      >
                        重试
                      </button>
                    )}
                  </div>
                )}
              </div>

              <div className="flex items-center gap-3 border-t border-border/55 pt-4">
                <BrandMark dragRegion={false} className="size-10" />
                <div className="min-w-0 flex-1">
                  <p className="font-display text-[14px] font-semibold tracking-[-0.01em] text-foreground">
                    Done. v{updateStatus?.currentVersion ?? '…'}
                  </p>
                  <p className="mt-0.5 text-[11.5px] leading-relaxed text-muted-foreground">
                    本地优先待办应用
                  </p>
                </div>
                <p className="flex max-w-[260px] items-start gap-1.5 text-[10.5px] leading-relaxed text-muted-foreground">
                  <ShieldCheck className="mt-0.5 size-3.5 shrink-0 text-primary/70" />
                  检查与下载更新会访问 GitHub，不上传本地数据
                </p>
              </div>
            </div>
          </SettingsCard>
        </div>
      </div>

      <ReleaseNotesDialog
        open={notesView !== null}
        title={notesView === 'changelog' ? '更新日志' : (latest?.tag ?? '更新内容')}
        description={
          notesView === 'changelog'
            ? `当前版本 ${updateStatus?.currentVersion ?? '…'}`
            : latest
              ? `${latest.name} · 发布于 ${formatPublishedAt(latest.publishedAt)}`
              : undefined
        }
        blocks={notesView === 'changelog' ? changelogBlocks : releaseBlocks}
        onOpenChange={(open) => {
          if (!open) setNotesView(null);
        }}
        footer={
          <Button
            variant="outline"
            size="sm"
            className="rounded-full"
            onClick={() => void update.openRelease()}
          >
            {notesView === 'changelog' ? '在 GitHub 查看 Release 页面' : '在 GitHub 打开发布页'}
          </Button>
        }
      />
    </div>
  );
}

function SettingsCard({ eyebrow, title, icon, action, className, children }: {
  eyebrow: string;
  title: string;
  icon: ReactNode;
  action?: ReactNode;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section className={cn('overflow-hidden rounded-2xl border border-border/80 bg-card/75 shadow-[var(--shadow-card)]', className)}>
      <header className="flex items-center justify-between gap-3 border-b border-border/55 px-5 py-3.5">
        <div className="flex items-center gap-2.5">
          <span className="grid size-8 place-items-center rounded-full bg-primary/[0.08] text-primary">
            {icon}
          </span>
          <div>
            <p className="font-mono text-[9.5px] font-medium uppercase tracking-[0.16em] text-muted-foreground">{eyebrow}</p>
            <h2 className="font-display text-[15px] font-semibold leading-tight tracking-[-0.015em] text-foreground">{title}</h2>
          </div>
        </div>
        {action}
      </header>
      {children}
    </section>
  );
}

function Row({ title, desc, children, stack }: {
  title: string;
  desc?: string;
  children: ReactNode;
  stack?: boolean;
}) {
  return (
    <div className={cn('px-5 py-3.5', stack ? 'space-y-2.5' : 'flex flex-wrap items-center justify-between gap-3')}>
      <div className="min-w-0">
        <p className="text-[13px] font-medium text-foreground">{title}</p>
        {desc && <p className="mt-0.5 text-[11.5px] leading-relaxed text-muted-foreground">{desc}</p>}
      </div>
      <div className={cn(stack && 'flex justify-start')}>{children}</div>
    </div>
  );
}

function Field({ label, hint, hintTone, children }: {
  label: string;
  hint?: string;
  hintTone?: 'saved' | 'empty';
  children: ReactNode;
}) {
  return (
    <div className="space-y-1.5">
      <div className="flex items-baseline justify-between gap-2">
        <span className="text-[12px] font-medium text-foreground/85">{label}</span>
        {hint && (
          <span
            className={cn(
              'truncate font-mono text-[10px]',
              hintTone === 'saved' ? 'text-primary' : 'text-muted-foreground',
            )}
            title={hint}
          >
            {hint}
          </span>
        )}
      </div>
      {children}
    </div>
  );
}
