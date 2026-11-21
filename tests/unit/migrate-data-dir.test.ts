import { mkdtempSync, mkdirSync, rmSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { migrateLegacyDataDir } from '@main/migrate-data-dir';

describe('migrateLegacyDataDir', () => {
  let root: string;

  beforeEach(() => {
    root = mkdtempSync(join(tmpdir(), 'done-migrate-'));
  });

  afterEach(() => {
    rmSync(root, { recursive: true, force: true });
  });

  it('旧库存在且新库缺失 → 整目录复制并返回 true', () => {
    const legacy = join(root, 'whchem-todo');
    mkdirSync(legacy, { recursive: true });
    writeFileSync(join(legacy, 'todo.db'), 'db');
    writeFileSync(join(legacy, 'todo.db-wal'), 'wal');

    expect(migrateLegacyDataDir(root, 'whchem-todo', 'done')).toBe(true);
    expect(existsSync(join(root, 'done', 'todo.db'))).toBe(true);
    expect(existsSync(join(root, 'done', 'todo.db-wal'))).toBe(true);
  });

  it('新库已存在 → 不动（保护新数据）', () => {
    mkdirSync(join(root, 'whchem-todo'), { recursive: true });
    mkdirSync(join(root, 'done'), { recursive: true });
    writeFileSync(join(root, 'whchem-todo', 'todo.db'), 'old');
    writeFileSync(join(root, 'done', 'todo.db'), 'new');

    expect(migrateLegacyDataDir(root, 'whchem-todo', 'done')).toBe(false);
  });

  it('无旧目录 → 不动', () => {
    expect(migrateLegacyDataDir(root, 'whchem-todo', 'done')).toBe(false);
    expect(existsSync(join(root, 'done'))).toBe(false);
  });

  it('旧目录存在但无 todo.db → 不动', () => {
    mkdirSync(join(root, 'whchem-todo'), { recursive: true });
    writeFileSync(join(root, 'whchem-todo', 'notes.txt'), 'x');

    expect(migrateLegacyDataDir(root, 'whchem-todo', 'done')).toBe(false);
  });
});
