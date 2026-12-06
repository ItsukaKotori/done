// scripts/make-mac-icons.mjs
// 必须在 Electron 主进程中运行：npx electron scripts/make-mac-icons.mjs
// 产出：build/icon-1024.png（母版）、build/icon.icns、build/icon.ico、build/icon.png、
//       resources/icon.png、resources/trayTemplate{,@2x}.png
import pngToIco from 'png-to-ico';
import { app, BrowserWindow, screen } from 'electron';
import { mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const buildDir = join(root, 'build');
const iconsetDir = join(buildDir, 'icon.iconset');
const resourcesDir = join(root, 'resources');

const PAPER = '#fbfaf7';
const INK = '#1a2029';
const BLUE = '#2452c4';

// 标记：几何 D（偶奇填充的内白）+ 基线上的句点，整组左移抵消句点带来的右偏
function markSvg() {
  const off = 34, r = 52;
  const X = (v) => v - off;
  const stemL = 240, top = 292, bot = 730, bowlX = 486, R = 218;
  const outer = `M${X(stemL + r)} ${top} H${X(bowlX)} A${R} ${R} 0 0 1 ${X(bowlX)} ${bot} H${X(stemL + r)} Q${X(stemL)} ${bot} ${X(stemL)} ${bot - r} V${top + r} Q${X(stemL)} ${top} ${X(stemL + r)} ${top} Z`;
  const cx0 = X(stemL + 126), cxt = X(bowlX - 66), cr = 84;
  const counter = `M${cx0} ${top + 128} H${cxt - 42} A${cr} ${cr} 0 0 1 ${cxt - 42} ${bot - 128} H${cx0} Z`;
  const dot = 60;
  const dotX = X(bowlX + R) + dot + 28;
  return `<path d="${outer} ${counter}" fill-rule="evenodd" fill="${INK}"/>
  <circle cx="${dotX}" cy="${bot - dot}" r="${dot}" fill="${BLUE}"/>`;
}

function iconSvg(size) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 1024 1024">
  <defs><clipPath id="tile"><rect width="1024" height="1024" rx="224"/></clipPath></defs>
  <g clip-path="url(#tile)"><rect width="1024" height="1024" fill="${PAPER}"/>${markSvg()}</g>
</svg>`;
}

// 菜单栏模板图：句号墨点，纯黑 + alpha（系统按外观自动反色）
function templateSvg(size) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 64 64">
  <circle cx="32" cy="32" r="14" fill="#000000"/>
</svg>`;
}

// 本会话环境中首个窗口之后新建的 BrowserWindow 渲染进程无法启动（loadURL 报 ERR_FAILED(-2)），
// show:false 隐藏窗口同样复现；故复用唯一一个屏外可见窗口，setSize 切换尺寸逐张渲染（实测稳定）。
// 注意 macOS 会把超过屏幕可视高度的可见窗口钳制到可视区（1024pt 视口被钳成 ~809pt 导致截图缺高），
// 而 SVG 是矢量的，用 ≤512pt 的视口渲染再放大，几何完全一致、无精度损失。
const MAX_CSS = 512;
let sharedWin = null;

// cssSize：浏览器视口边长（实际渲染尺寸）；outPx：输出 PNG 边长（Retina 下 capturePage 返回 2x 设备像素，
// 统一 resize 到精确像素，iconutil 要求 iconset 内图片尺寸与文件名严格一致）
async function renderPng(svg, cssSize, outPx) {
  if (!sharedWin) {
    sharedWin = new BrowserWindow({
      show: true, x: -32000, y: 0, frame: false, transparent: true, hasShadow: false, width: cssSize, height: cssSize,
      webPreferences: { backgroundThrottling: false },
    });
  } else {
    sharedWin.setSize(cssSize, cssSize);
    await new Promise((r) => setTimeout(r, 80)); // 等 resize 生效
  }
  // transparent 窗口 + 透明页面底色：capturePage 才会保留 alpha（圆角外透明、模板图透明底必需）
  const html = `<html><body style="margin:0;overflow:hidden;background:transparent"><div style="width:${cssSize}px;height:${cssSize}px">${svg}</div></body></html>`;
  await sharedWin.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent(html));
  await new Promise((r) => setTimeout(r, 120)); // 等一帧渲染
  const img = await sharedWin.webContents.capturePage({ x: 0, y: 0, width: cssSize, height: cssSize });
  if (img.isEmpty()) throw new Error(`capturePage 返回空图（cssSize=${cssSize}, outPx=${outPx}）`);
  return img.resize({ width: outPx, height: outPx });
}

async function main() {
  await app.whenReady();
  // 视口上限取「512」与屏幕可视高度中较小者，避免窗口被钳制后截图缺高
  const maxCss = Math.min(MAX_CSS, screen.getPrimaryDisplay().workAreaSize.height);
  mkdirSync(buildDir, { recursive: true });
  mkdirSync(resourcesDir, { recursive: true });

  // 母版 1024：512pt 视口渲染，Retina 下 capturePage 直接得到 1024 设备像素
  const master = await renderPng(iconSvg(maxCss), maxCss, 1024);
  writeFileSync(join(buildDir, 'icon-1024.png'), master.toPNG());

  // iconset（同尺寸去重渲染）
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

  // 模板托盘图标：2 倍尺寸渲染再缩小，边缘更平滑
  for (const [name, px] of [['trayTemplate.png', 16], ['trayTemplate@2x.png', 32]]) {
    const big = await renderPng(templateSvg(px * 2), px * 2, px);
    writeFileSync(join(resourcesDir, name), big.toPNG());
  }

  // Windows/通知用 256 母图（make-icon.mjs 从 resources/icon.png 取）→ build/icon.png + icon.ico
  const win256 = await imgFor(256);
  writeFileSync(join(resourcesDir, 'icon.png'), win256.toPNG());
  writeFileSync(join(buildDir, 'icon.png'), win256.toPNG());

  // ICO 多尺寸条目：Windows 任务栏/资源管理器按 16~256 取不同条目，单条目会缩放发糊
  const icoSrcDir = join(tmpdir(), 'done-ico-src');
  mkdirSync(icoSrcDir, { recursive: true });
  const icoSizes = [16, 24, 32, 48, 64, 128, 256];
  const icoFiles = [];
  for (const px of icoSizes) {
    const f = join(icoSrcDir, `${px}.png`);
    writeFileSync(f, (await imgFor(px)).toPNG());
    icoFiles.push(f);
  }
  writeFileSync(join(buildDir, 'icon.ico'), await pngToIco(icoFiles));
  rmSync(icoSrcDir, { recursive: true, force: true });

  console.log('build/icon.{png,ico,icns,-1024.png}、resources/icon.png、resources/trayTemplate{,@2x}.png 生成完成');
  if (sharedWin) sharedWin.destroy();
  app.quit();
}

main().catch((err) => {
  console.error('[make-mac-icons] failed:', err);
  app.exit(1);
});
