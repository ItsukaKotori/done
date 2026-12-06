// scripts/make-icons-from-bitmap.mjs
// 用位图艺术稿（AI 生成图）生成全套应用图标：
//   build/icon-1024.png（母版）、build/icon.icns、build/icon.ico、build/icon.png、
//   resources/icon.png、resources/trayTemplate{,@2x}.png
// 与 make-mac-icons.mjs 同一渲染管线（Electron 屏外窗口 + capturePage，透明圆角保留 alpha）。
// 运行：npx electron scripts/make-icons-from-bitmap.mjs [art.png]
import pngToIco from 'png-to-ico';
import { app, BrowserWindow, screen } from 'electron';
import { mkdirSync, writeFileSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const buildDir = join(root, 'build');
const iconsetDir = join(buildDir, 'icon.iconset');
const resourcesDir = join(root, 'resources');
const artPath =
  process.argv[2] ||
  join(root, 'docs/icon-candidates/Flat_minimalist_macOS_style_ap_2026-11-21T06-33-27.png');

// AI 稿四周常有细白边：图像放大 5% 居中裁掉白边，再套标准圆角裁剪框（rx=224 与字标版一致）
const artB64 = readFileSync(artPath).toString('base64');

function iconSvg(size) {
  const z = 1.05;
  const off = -((z - 1) / 2) * 1024;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 1024 1024">
  <defs><clipPath id="tile"><rect width="1024" height="1024" rx="224"/></clipPath></defs>
  <image href="data:image/png;base64,${artB64}" x="${off}" y="${off}" width="${1024 * z}" height="${1024 * z}" clip-path="url(#tile)"/>
</svg>`;
}

// 菜单栏模板图：句号墨点，纯黑 + alpha（系统按外观自动反色）
function templateSvg(size) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 64 64">
  <circle cx="32" cy="32" r="14" fill="#000000"/>
</svg>`;
}

// 复用 make-mac-icons.mjs 的屏外渲染管线（详见其注释）
const MAX_CSS = 512;
let sharedWin = null;

async function renderPng(svg, cssSize, outPx) {
  if (!sharedWin) {
    sharedWin = new BrowserWindow({
      show: true, x: -32000, y: 0, frame: false, transparent: true, hasShadow: false, width: cssSize, height: cssSize,
      webPreferences: { backgroundThrottling: false },
    });
  } else {
    sharedWin.setSize(cssSize, cssSize);
    await new Promise((r) => setTimeout(r, 80));
  }
  const html = `<html><body style="margin:0;overflow:hidden;background:transparent"><div style="width:${cssSize}px;height:${cssSize}px">${svg}</div></body></html>`;
  await sharedWin.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent(html));
  await new Promise((r) => setTimeout(r, 120));
  const img = await sharedWin.webContents.capturePage({ x: 0, y: 0, width: cssSize, height: cssSize });
  if (img.isEmpty()) throw new Error(`capturePage 返回空图（cssSize=${cssSize}, outPx=${outPx}）`);
  return img.resize({ width: outPx, height: outPx });
}

async function main() {
  await app.whenReady();
  const maxCss = Math.min(MAX_CSS, screen.getPrimaryDisplay().workAreaSize.height);
  mkdirSync(buildDir, { recursive: true });
  mkdirSync(resourcesDir, { recursive: true });

  // 母版 1024
  const master = await renderPng(iconSvg(maxCss), maxCss, 1024);
  writeFileSync(join(buildDir, 'icon-1024.png'), master.toPNG());

  // iconset → icns
  mkdirSync(iconsetDir, { recursive: true });
  const cache = new Map();
  const imgFor = async (px) => {
    if (!cache.has(px)) cache.set(px, await renderPng(iconSvg(Math.min(px, maxCss)), Math.min(px, maxCss), px));
    return cache.get(px);
  };
  const iconset = [
    ['icon_16x16.png', 16], ['icon_16x16@2x.png', 32],
    ['icon_32x32.png', 32], ['icon_32x32@2x.png', 64],
    ['icon_128x128.png', 128], ['icon_128x128@2x.png', 256],
    ['icon_256x256.png', 256], ['icon_256x256@2x.png', 512],
    ['icon_512x512.png', 512], ['icon_512x512@2x.png', 1024],
  ];
  for (const [name, px] of iconset) {
    writeFileSync(join(iconsetDir, name), (await imgFor(px)).toPNG());
  }
  const r = spawnSync('iconutil', ['-c', 'icns', iconsetDir, '-o', join(buildDir, 'icon.icns')], { stdio: 'inherit' });
  if (r.status !== 0) throw new Error('iconutil 生成 icns 失败');

  // 模板托盘图标（macOS 菜单栏）
  for (const [name, px] of [['trayTemplate.png', 16], ['trayTemplate@2x.png', 32]]) {
    const big = await renderPng(templateSvg(px * 2), px * 2, px);
    writeFileSync(join(resourcesDir, name), big.toPNG());
  }

  // Windows/通知用 256 母图 → build/icon.png + icon.ico
  const win256 = await imgFor(256);
  writeFileSync(join(resourcesDir, 'icon.png'), win256.toPNG());
  writeFileSync(join(buildDir, 'icon.png'), win256.toPNG());
  const ico = await pngToIco([join(resourcesDir, 'icon.png')]);
  writeFileSync(join(buildDir, 'icon.ico'), ico);

  console.log('build/icon.{png,ico,icns,-1024.png}、resources/icon.png、resources/trayTemplate{,@2x}.png 生成完成');
  if (sharedWin) sharedWin.destroy();
  app.quit();
}

main().catch((err) => {
  console.error('[make-icons-from-bitmap] failed:', err);
  app.exit(1);
});
