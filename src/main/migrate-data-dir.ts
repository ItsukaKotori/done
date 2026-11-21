import { cpSync, existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';

/**
 * 品牌迁移：旧 whchem-todo 数据目录 → 新 done 目录。
 * 仅当旧库（todo.db）存在且新库缺失时整目录复制一次；其余情形一律不动。
 * 返回是否发生了迁移（仅供日志）。
 */
export function migrateLegacyDataDir(
  appDataPath: string,
  legacyDirName: string,
  newDirName: string,
): boolean {
  const legacy = join(appDataPath, legacyDirName);
  const next = join(appDataPath, newDirName);
  const legacyDb = join(legacy, 'todo.db');
  const nextDb = join(next, 'todo.db');
  if (!existsSync(legacyDb) || existsSync(nextDb)) return false;
  mkdirSync(next, { recursive: true });
  cpSync(legacy, next, { recursive: true });
  return true;
}
