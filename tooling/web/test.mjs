// Runs valo programs through the browser build under Node (11.6):
//   node tooling/web/test.mjs tooling/web/pkg-node
// where the folder holds `wasm-bindgen --target nodejs` output. Node has the
// JavaScript built-ins (`Math`, `JSON`) but no `document`.
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import assert from 'node:assert/strict';

const pkg = resolve(process.argv[2] ?? 'tooling/web/pkg-node');
const valo = createRequire(import.meta.url)(`${pkg}/valo_web.js`);
let failed = 0;

function test(name, f) {
  try {
    f();
    console.log(`ok   ${name}`);
  } catch (e) {
    failed += 1;
    console.log(`FAIL ${name}\n${e.message}`);
  }
}

test('hello world, with the output callback', () => {
  const seen = [];
  const r = valo.run("print('hello from the browser')\n", { stdout: (s) => seen.push(s) });
  assert.equal(r.code, 0);
  assert.equal(r.stdout, 'hello from the browser\n');
  assert.equal(seen.join(''), r.stdout);
  assert.deepEqual(r.diagnostics, []);
});

test('js::call, get, set and eval', () => {
  const src = [
    'import js',
    "print(js::available())",
    "print(js::call('Math.max', [1, 3]))",
    "print(js::set('valoNote', {'a': [1, 2.5, none]}))",
    "print(js::get('valoNote'))",
    "print(js::eval('[1, 2].map((x) => x * 10)'))",
    "print(js::call('Math.nope', []))",
    "print(js::eval('throw new Error(\"boom\")'))",
    "print(js::get('a.b.c'))",
  ].join('\n') + '\n';
  const r = valo.run(src, {});
  assert.equal(r.stderr, '');
  assert.equal(r.stdout, [
    'true',
    'ok(3)',
    'ok(())',
    "ok({'a': [1, 2.5, none]})",
    'ok([10, 20])',
    "err('cannot call `Math.nope`: `Math.nope` is not a function')",
    "err('the code failed: boom')",
    "err('cannot read `a.b.c`: `a.b.c` leads nowhere')",
  ].join('\n') + '\n');
  assert.deepEqual(globalThis.valoNote, { a: [1, 2.5, null] });
});

test('dom without a document is an err', () => {
  const r = valo.run("import dom\nprint(dom::text('#out', 'x'))\n", {});
  assert.match(r.stdout, /^err\('the code failed: document is not defined'\)/);
});

test('dom on a stand-in document', () => {
  const out = { textContent: 'old', innerHTML: '', attrs: {}, setAttribute(k, v) { this.attrs[k] = v; } };
  const input = { value: 'typed' };
  globalThis.document = { querySelector: (s) => ({ '#out': out, 'input': input })[s] ?? null };
  try {
    const src = [
      'import dom',
      "print(dom::get_text('#out'))",
      "print(dom::text('#out', 'new \\'quoted\\' text'))",
      "print(dom::html('#out', '<b>hi</b>'))",
      "print(dom::attr('#out', 'class', 'big'))",
      "print(dom::value('input'))",
      "print(dom::text('#missing', 'x'))",
    ].join('\n') + '\n';
    const r = valo.run(src, {});
    assert.equal(r.stderr, '');
    assert.equal(r.stdout, [
      "ok('old')", 'ok(())', 'ok(())', 'ok(())', "ok('typed')",
      "err('the code failed: #missing matches no element')",
    ].join('\n') + '\n');
    assert.equal(out.textContent, "new 'quoted' text");
    assert.equal(out.innerHTML, '<b>hi</b>');
    assert.deepEqual(out.attrs, { class: 'big' });
  } finally {
    delete globalThis.document;
  }
});

test('files in memory, env, args, platform, exit code', () => {
  const src = [
    'import env',
    'import fs',
    "print(fs::read('in.txt')?)",
    "fs::write('out/new.txt', 'made by valo')?",
    "print('{env::args()} {env::get('USER')} {env::platform()}')",
    'env::exit(3)',
  ].join('\n') + '\n';
  const r = valo.run(src, { args: ['a', 'b'], env: { USER: 'ann' }, files: { 'in.txt': 'hi' } });
  assert.equal(r.code, 3);
  assert.equal(r.stdout, "hi\n['a', 'b'] ann browser\n");
  assert.deepEqual(r.files, { 'in.txt': 'hi', 'out/new.txt': 'made by valo' });
});

test('standard input and imports from files', () => {
  const r = valo.run("import io\nimport ./lib/greet\nprint(greet::hi(or_else(io::read_line(), 'nobody')))\n", {
    stdin: 'ann\n',
    files: { 'lib/greet.vl': "pub fn hi(n: str) -> str = 'hi, {n}'\n" },
  });
  assert.equal(r.stderr, '');
  assert.equal(r.stdout, 'hi, ann\n');
});

test('libraries: built in, and from libs/ in files', () => {
  // layout imports ./term: both are built in.
  const r = valo.run("import layout\nprint(layout::box('hi', title='T'))\n", { env: { LANG: 'C.UTF-8' } });
  assert.equal(r.stderr, '');
  assert.equal(r.stdout, '╭─ T ─╮\n│ hi  │\n╰─────╯\n');
  // A program's own libs/ comes first, as on disk.
  const own = valo.run('import term\nprint(term::mine())\n', {
    files: { 'libs/term.vl': "pub fn mine() -> str = 'own term'\n" },
  });
  assert.equal(own.stdout, 'own term\n');
  const missing = valo.run('import nope\n', {});
  assert.equal(missing.code, 2);
  assert.match(missing.stderr, /built-in libraries term, layout, prompt/);
});

test('compile errors: code 2 and diagnostics', () => {
  const r = valo.run('let x = \nprint(y)\n', {});
  assert.equal(r.code, 2);
  assert.ok(r.diagnostics.length > 0);
  const d = r.diagnostics[0];
  assert.match(d.code, /^E\d{4}$/);
  assert.equal(d.file, 'main.vl');
  assert.equal(typeof d.line, 'number');
  assert.match(r.stderr, /error\[E/);
  assert.deepEqual(valo.check('print(y)\n', {}).map((d) => d.code), ['E0201']);
  assert.deepEqual(valo.check("print('fine')\n", {}), []);
});

test('what a page does not have is a compile error', () => {
  const r = valo.run("print('starts')\nprint($(ls))\n", {});
  assert.equal(r.code, 2);
  assert.equal(r.stdout, '');
  assert.deepEqual(r.diagnostics.map((d) => d.code), ['E0508']);
});

test('runtime errors: code 1 and the message on stderr', () => {
  const r = valo.run('print(1 // 0)\n', {});
  assert.equal(r.code, 1);
  assert.match(r.stderr, /error\[R0102\]/);
});

test('time passes, and a loop with ticks runs to its end', () => {
  const src = [
    'import time',
    'let t0 = time::now()',
    'with time::every(0.05) as t while t.current.count < 3:',
    "    on t.count:",
    "        print('tick {t.current.count}')",
    "print(time::now() - t0 >= 0.14)",
  ].join('\n') + '\n';
  const r = valo.run(src, {});
  assert.equal(r.stderr, '');
  assert.equal(r.stdout, 'tick 0\ntick 1\ntick 2\ntrue\n');
});

test('random, ISO times and codecs', () => {
  const src = [
    'import random',
    'import time',
    'let n = random::int(1, 6)',
    'print(n >= 1 and n <= 6)',
    "print(time::iso(time::parse_iso('2026-12-07T10:20:30+01:00')?))",
    "print('héllo'->to_base64()->from_base64())",
  ].join('\n') + '\n';
  const r = valo.run(src, {});
  assert.equal(r.stderr, '');
  assert.equal(r.stdout, "true\n2026-12-07T09:20:30Z\nok('héllo')\n");
});

console.log(failed ? `${failed} failed` : 'all passed');
process.exitCode = failed ? 1 : 0;
