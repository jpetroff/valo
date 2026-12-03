// # prettier-plugin-valo — Prettier formats `.vl` files with `valo fmt` (`index.mjs`)
//
// What this file is: a Prettier 3 plugin. Prettier knows no valo, so the
// plugin teaches it three things (https://prettier.io/docs/plugins):
//
//   languages  `.vl` files (VS Code language id `valo`) use the parser `valo`;
//   parsers    `valo`: `parse(text, options)` runs `valo fmt --stdin` and
//              returns one node holding the formatted text;
//   printers   `valo-text`: prints that node's text as it is.
//
// The formatting itself happens in Rust (compiler/src/format.rs), the same
// code as `valo fmt` and the language server's Format Document, so all three
// always agree. Prettier only provides the editor/CLI plumbing: `.prettierrc`,
// `--check`, format on save through the Prettier VS Code extension, and
// line-ending conversion (`endOfLine`). Prettier's `printWidth` does not
// apply: `valo fmt` never re-wraps lines.
//
// Why a child process and not WASM or a JavaScript port: one formatter to
// maintain, no build step, and `valo` is installed anyway to run the
// programs. Prettier 3 allows an async `parse`, so the process does not
// block the editor. Cost: one process start per format (milliseconds).
//
// Docs: README.md here; docs/12-editor-tooling.md (§12.6) in the repository.
//
// Where to change things:
//   which `valo` is run            → `valoCommand`
//   Prettier options → valo flags  → `fmtArgs` (and `INDENTS`, the units valo fmt offers)
//   how errors look in Prettier    → `fmtError`

import { spawn } from 'node:child_process';

/** @type {import('prettier').SupportLanguage[]} */
export const languages = [
  {
    name: 'Valo',
    parsers: ['valo'],
    extensions: ['.vl'],
    interpreters: ['valo'],
    vscodeLanguageIds: ['valo'],
  },
];

/** @type {import('prettier').SupportOptions} */
export const options = {
  valoPath: {
    type: 'string',
    category: 'Valo',
    default: '',
    description:
      'Path to the `valo` executable. Empty: $VALO_BIN, else `valo` from PATH (cargo install --path compiler).',
  },
};

/**
 * The `valo` executable: the `valoPath` option, else `$VALO_BIN`, else
 * `valo` from PATH.
 * @param {{ valoPath?: string }} opts
 * @returns {string}
 */
export function valoCommand(opts) {
  return opts.valoPath || process.env.VALO_BIN || 'valo';
}

/** The values of `valo fmt --indent` (`IndentUnit::is_supported` in compiler/src/format.rs). */
export const INDENTS = ['2', '4', 'tab'];

/**
 * Arguments of `valo fmt` for these Prettier options.
 *
 * Indentation: Prettier's `useTabs` / `tabWidth` become `--indent tab|4`,
 * passed only when they differ from valo's default, two spaces (Prettier's
 * default too). With `useTabs` the tab width does not matter. Any other
 * `tabWidth` throws (Prettier shows the message) instead of silently
 * formatting with another width.
 * @param {{ useTabs?: boolean, tabWidth?: number }} opts
 * @returns {string[]}
 */
export function fmtArgs(opts) {
  const args = ['fmt', '--stdin', '--color', 'never'];
  const indent = opts.useTabs ? 'tab' : String(opts.tabWidth ?? 2);
  if (!INDENTS.includes(indent)) {
    throw new Error(
      `valo fmt indents with 2 or 4 spaces or with tabs, not with tabWidth ${indent}: ` +
        'set "tabWidth": 2 (or 4, or "useTabs": true) for *.vl in .prettierrc "overrides"',
    );
  }
  if (indent !== '2') {
    args.push('--indent', indent);
  }
  return args;
}

/**
 * The error Prettier shows when `valo fmt` refuses: a valo error (exit 2)
 * carries `loc`, so Prettier prints its code frame under the message.
 * @param {string} command
 * @param {number | null} code
 * @param {string} stderr
 * @returns {Error}
 */
function fmtError(command, code, stderr) {
  const first = stderr.split('\n').find((l) => l.trim() !== '') ?? '';
  if (code === 2) {
    // ╭─[ <stdin>:3:14 ]
    const at = /<stdin>:(\d+):(\d+)/.exec(stderr);
    const err = new SyntaxError(first.replace(/^error/, 'valo'));
    if (at) {
      Object.assign(err, { loc: { start: { line: Number(at[1]), column: Number(at[2]) } } });
    }
    return err;
  }
  return new Error(`${command} fmt failed (exit ${code}): ${first}`);
}

/**
 * Run `valo fmt --stdin` on `text`; resolves to the formatted text.
 * @param {string} text
 * @param {{ valoPath?: string, useTabs?: boolean, tabWidth?: number }} opts
 * @returns {Promise<string>}
 */
export function runFmt(text, opts) {
  const command = valoCommand(opts);
  return new Promise((resolve, reject) => {
    const child = spawn(command, fmtArgs(opts), {
      stdio: ['pipe', 'pipe', 'pipe'],
      timeout: 30_000,
      env: { ...process.env, NO_COLOR: '1' },
    });
    /** @type {Buffer[]} */
    const out = [];
    /** @type {Buffer[]} */
    const err = [];
    child.stdout.on('data', (b) => out.push(b));
    child.stderr.on('data', (b) => err.push(b));
    child.on('error', (e) => {
      reject(
        new Error(
          `cannot run \`${command}\` (${e.message}). Install it with \`cargo install --path compiler\`, ` +
            'or set the Prettier option `valoPath` or the environment variable VALO_BIN.',
        ),
      );
    });
    child.on('close', (code) => {
      if (code === 0) {
        resolve(Buffer.concat(out).toString('utf8'));
      } else {
        reject(fmtError(command, code, Buffer.concat(err).toString('utf8')));
      }
    });
    child.stdin.on('error', () => {}); // a refused text may close stdin early
    child.stdin.end(text, 'utf8');
  });
}

/**
 * The whole file is one node; its `text` is already formatted.
 * @typedef {{ type: 'valo-text', text: string, start: number, end: number }} ValoText
 */

/** @type {Record<string, import('prettier').Parser<ValoText>>} */
export const parsers = {
  valo: {
    astFormat: 'valo-text',
    async parse(text, opts) {
      return { type: 'valo-text', text: await runFmt(text, opts), start: 0, end: text.length };
    },
    locStart: (node) => node.start,
    locEnd: (node) => node.end,
  },
};

/** @type {Record<string, import('prettier').Printer<ValoText>>} */
export const printers = {
  'valo-text': {
    // A plain string: Prettier keeps its line breaks and converts them to
    // `endOfLine`.
    print: (path) => path.node.text,
  },
};

export default { languages, options, parsers, printers };
