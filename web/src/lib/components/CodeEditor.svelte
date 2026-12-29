<!--
  A light code editor: a transparent <textarea> on top of the same text
  highlighted by Shiki. Both sit in one grid cell with the same font and
  padding, so the caret lines up with the colored text; the wrapper scrolls,
  under a gutter of line numbers that stays in place.
  Keys: Tab / Shift+Tab indent, Enter keeps the indentation, Ctrl/Cmd+Enter runs.
-->
<script lang="ts">
  import { highlight, highlighterReady } from '$lib/highlight'
  import type { Diagnostic } from '$lib/valo/runtime'

  interface Props {
    value: string
    diagnostics?: Diagnostic[]
    onrun?: () => void
    /** Name read by screen readers. */
    label?: string
    class?: string
  }

  let { value = $bindable(), diagnostics = [], onrun, label = 'valo source', class: className = '' }: Props = $props()

  const INDENT = '  '
  let ready = $state(false)
  highlighterReady.then(() => (ready = true))

  // A trailing newline would otherwise collapse in the <pre>, and the caret
  // would sit below the highlighted text.
  const html = $derived.by(() => {
    void ready
    return highlight(value.endsWith('\n') || value === '' ? value + ' ' : value, 'valo')
  })

  const lineNumbers = $derived(Array.from({ length: value.split('\n').length }, (_, i) => i + 1).join('\n'))

  let textarea: HTMLTextAreaElement

  /** Replace the selection, keeping the browser's undo history where it can. */
  function insert(text: string) {
    textarea.focus()
    if (!document.execCommand?.('insertText', false, text)) {
      textarea.setRangeText(text, textarea.selectionStart, textarea.selectionEnd, 'end')
      value = textarea.value
    }
  }

  function lineStart(pos: number) {
    return value.lastIndexOf('\n', pos - 1) + 1
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault()
      onrun?.()
      return
    }
    if (e.key === 'Escape') {
      textarea.blur()
      return
    }
    const { selectionStart: start, selectionEnd: end } = textarea
    if (e.key === 'Tab') {
      e.preventDefault()
      const from = lineStart(start)
      if (!e.shiftKey && start === end) {
        insert(INDENT)
        return
      }
      // Indent or dedent every selected line.
      const block = value.slice(from, end)
      const lines = block.split('\n')
      const changed = lines
        .map((l) => (e.shiftKey ? l.replace(new RegExp(`^ {1,${INDENT.length}}`), '') : INDENT + l))
        .join('\n')
      textarea.setSelectionRange(from, end)
      insert(changed)
      textarea.setSelectionRange(from, from + changed.length)
      return
    }
    if (e.key === 'Enter' && !e.shiftKey && start === end) {
      e.preventDefault()
      const line = value.slice(lineStart(start), start)
      const indent = line.match(/^\s*/)![0]
      insert('\n' + indent)
    }
  }
</script>

<div class="editor {className}" data-spark-layer="1">
  <div class="gutter" aria-hidden="true">{lineNumbers}</div>
  <div class="cell">
    <div class="highlight" aria-hidden="true">{@html html}</div>
    {#each diagnostics.filter((d) => d.line > 0) as d, i (i)}
      <div
        class="marker"
        style:top="calc(var(--pad) + {d.line - 1} * var(--lh))"
        style:left="calc(var(--gap) + {Math.max(0, d.column - 1)}ch)"
        style:width="{Math.max(1, d.endLine === d.line ? d.endColumn - d.column : 1)}ch"
        title="{d.code}: {d.message}"
      ></div>
    {/each}
    <textarea
      bind:this={textarea}
      bind:value
      {onkeydown}
      aria-label={label}
      spellcheck="false"
      autocapitalize="off"
      autocomplete="off"
      wrap="off"
      rows="1"
      cols="1"
    ></textarea>
  </div>
</div>

<style>
  .editor {
    /* The layout inline step, so code lines up with the labels of the bars around it. */
    --pad: var(--space-layout-major);
    /* Between the line numbers and the code: once in the gutter, once in the code. */
    --gap: calc(var(--pad) / 2);
    --lh: 1.25rem;
    display: grid;
    grid-template-columns: max-content minmax(max-content, 1fr);
    align-content: start;
    position: relative;
    overflow: auto;
    font-family: var(--font-family-mono);
    font-size: 13px;
    line-height: var(--lh);
    tab-size: 2;
  }
  .gutter {
    position: sticky;
    left: 0;
    z-index: 1;
    box-sizing: content-box;
    min-width: 2ch;
    padding-block: var(--pad);
    padding-inline: var(--pad) var(--gap);
    background: inherit;
    color: var(--color-text-secondary);
    text-align: right;
    white-space: pre;
    user-select: none;
    pointer-events: none;
  }
  .cell {
    display: grid;
    position: relative;
  }
  .highlight,
  textarea {
    grid-area: 1 / 1;
    margin: 0;
    padding: var(--pad) var(--pad) var(--pad) var(--gap);
    font: inherit;
    line-height: inherit;
    letter-spacing: 0;
    white-space: pre;
    border: 0;
  }
  .highlight :global(pre) {
    margin: 0;
    padding: 0;
    background: transparent !important;
    font: inherit;
    white-space: pre;
    overflow: visible;
  }
  .highlight :global(code) {
    font: inherit;
  }
  textarea {
    resize: none;
    overflow: hidden;
    color: transparent;
    background: transparent;
    caret-color: var(--color-text-primary);
    outline: none;
    width: 100%;
    height: 100%;
    min-height: 0;
  }
  textarea::selection {
    background: color-mix(in srgb, var(--color-outline-focus) 35%, transparent);
  }
  .marker {
    position: absolute;
    height: var(--lh);
    border-bottom: 2px wavy var(--color-text-danger);
    background: color-mix(in srgb, var(--color-text-danger) 12%, transparent);
    pointer-events: none;
  }
</style>
