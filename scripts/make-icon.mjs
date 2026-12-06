import pngToIco from 'png-to-ico';
import { copyFileSync, existsSync, writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';

if (!existsSync('resources/icon.png')) {
  console.error('缺少 resources/icon.png（256x256 PNG）');
  process.exit(1);
}
// 各尺寸由 icons:mac 渲染并入库；Windows 上没有 iconutil，只能从这里取
const icoDir = 'resources/ico';
const sizes = [16, 24, 32, 48, 64, 128, 256];
const icoFiles = sizes.map((px) => join(icoDir, `${px}.png`));
const missing = icoFiles.filter((f) => !existsSync(f));
if (missing.length) {
  console.error(`缺少 ${icoDir}/ 下的尺寸图：${missing.join('、')}`);
  process.exit(1);
}
mkdirSync('build', { recursive: true });
copyFileSync('resources/icon.png', 'build/icon.png'); // 托盘与通知引用的 png
writeFileSync('build/icon.ico', await pngToIco(icoFiles)); // 多尺寸条目，系统按需取用
console.log('build/icon.{png,ico} 生成完成');
