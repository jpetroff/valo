// Tests of prettier-plugin-valo: `npm install && npm test` in
// tooling/prettier-plugin-valo, after `cargo build` (they run
// target/debug/valo unless VALO_BIN names another `valo`).

import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import * as prettier from 'prettier';
import plugin, { fmtArgs } from '../index.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const built = join(here, '..', '..', '..', 'target', 'debug', 'valo');
if (!process.env.VALO_BIN && existsSync(built)) {
  process.env.VALO_BIN = built;
}

/** @param {string} text @param {object} [extra] */
const format = (text, extra = {}) =>
  prettier.format(text, { filepath: 'demo.vl', plugins: [plugin], ...extra });

test('.vl files use the valo parser', async () => {
  const info = await prettier.getFileInfo('x/demo.vl', { plugins: [plugin] });
  assert.equal(info.inferredParser, 'valo');
});

test('formats like valo fmt', async () => {
  const messy = 'fn f(x: int) -> int\n    x  +  1   \n\n\n\nprint(f(1))';
  assert.equal(await format(messy), 'fn f(x: int) -> int\n  x  +  1\n\nprint(f(1))\n');
  assert.equal(
    await format(messy, { endOfLine: 'crlf' }),
    'fn f(x: int) -> int\r\n  x  +  1\r\n\r\nprint(f(1))\r\n',
  );
});

test('a text with errors is refused, with its place', async () => {
  await assert.rejects(format('let x = (1 +\n'), (e) => {
    assert.match(e.message, /E0101/);
    assert.deepEqual(e.loc, { start: { line: 1, column: 14 } });
    return true;
  });
});

test('a missing valo is explained', async () => {
  await assert.rejects(format('1\n', { valoPath: '/nonexistent/valo' }), /cannot run/);
});

test('indentation options map to --indent, the default to nothing', () => {
  const base = ['fmt', '--stdin', '--color', 'never'];
  assert.deepEqual(fmtArgs({ tabWidth: 2, useTabs: false }), base);
  assert.deepEqual(fmtArgs({}), base);
  assert.deepEqual(fmtArgs({ tabWidth: 4 }), [...base, '--indent', '4']);
  assert.deepEqual(fmtArgs({ tabWidth: 4, useTabs: true }), [...base, '--indent', 'tab']);
  assert.deepEqual(fmtArgs({ tabWidth: 8, useTabs: true }), [...base, '--indent', 'tab']);
  for (const tabWidth of [3, 8]) {
    assert.throws(() => fmtArgs({ tabWidth }), /2 or 4 spaces or with tabs, not with tabWidth/);
  }
});

test('formats with 4 spaces or tabs, and back', async () => {
  const src = 'fn f(x: int) -> int\n  g(x,\n     1)\n';
  const four = 'fn f(x: int) -> int\n    g(x,\n       1)\n';
  const tabs = 'fn f(x: int) -> int\n\tg(x,\n\t   1)\n';
  assert.equal(await format(src, { tabWidth: 4 }), four);
  assert.equal(await format(src, { useTabs: true }), tabs);
  assert.equal(await format(tabs), src);
  assert.equal(await format(tabs, { tabWidth: 4 }), four);
  assert.equal(await prettier.check(tabs, { filepath: 'demo.vl', plugins: [plugin], useTabs: true }), true);
  await assert.rejects(format(src, { tabWidth: 8 }), /not with tabWidth 8/);
});

test('special-method and generic def headers stay as they are (S36)', async () => {
  const src = [
    'def tree<T> as',
    '  value: T',
    '  kids: list<tree<T>> = []',
    '  fn [](i: int) -> tree<T>',
    '    self.kids[i]',
    '  fn -() -> tree<T> = self',
    '',
    'def pair<A, B> as (A, B)',
    '',
    'def box<T> as',
    '  v: T',
    '  fn [](i: int) -> T = self.v',
    '  fn -() -> box<T> = self',
    '  fn -(o: box<T>) -> box<T> = o',
    '',
  ].join('\n');
  assert.equal(await format(src), src);
  const four = await format(src, { tabWidth: 4 });
  assert.match(four, /^ {4}fn \[\]\(i: int\) -> tree<T>$/m);
  assert.match(four, /^ {4}fn -\(\) -> box<T> = self$/m);
  assert.equal(await format(four), src);
});
