<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { modalFocus } from "#lib/modal.js";
  import { help } from "#lib/state/help.svelte.js";
  import {
    formatShortcutBinding,
    shortcutSettings,
    SHORTCUT_ACTIONS,
  } from "#lib/state/shortcuts.svelte.js";
  import { shortcutActionLabel } from "#lib/shortcutLabels.js";

  const rows = $derived(
    SHORTCUT_ACTIONS.map((action) => ({
      action,
      label: shortcutActionLabel(action),
      bindings: shortcutSettings.bindings[action],
    })),
  );

  function onKeydown(event: KeyboardEvent) {
    // defaultPrevented: an overlay on top (a confirmation) already handled it.
    if (event.key === "Escape" && !event.defaultPrevented) {
      event.preventDefault();
      help.close();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<!-- Opened with "?" from wherever focus was: the dialog takes focus itself
     (it is a list to read), so Space or Enter cannot press the button behind
     the backdrop, and gives it back on close. -->
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  {@attach modalFocus}
  class="fixed inset-0 z-40 flex justify-center bg-black/75 p-4 pt-[10vh]"
  onclick={(event) => {
    if (event.target === event.currentTarget) help.close();
  }}
>
  <div
    class="overlay flex max-h-[80vh] w-full max-w-lg flex-col overflow-hidden rounded-overlay outline-none"
    role="dialog"
    aria-modal="true"
    aria-label={m.shortcuts_title()}
    tabindex="-1"
    data-autofocus
  >
    <div class="flex items-center justify-between border-b border-edge px-5 py-3.5">
      <h2 class="text-sm font-semibold tracking-tight">{m.shortcuts_title()}</h2>
      <button
        class="flex h-7 w-7 items-center justify-center rounded-full text-ink-muted transition-colors hover:bg-panel-2 hover:text-ink"
        onclick={() => help.close()}
        aria-label={m.dismiss()}
        title={m.dismiss()}
      >
        <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
          <path d="m4.4 4.55.07-.08a.75.75 0 0 1 .98-.07l.08.07L12 10.94l6.47-6.47a.75.75 0 1 1 1.06 1.06L13.06 12l6.47 6.47c.27.27.3.68.07.98l-.07.08a.75.75 0 0 1-.98.07l-.08-.07L12 13.06l-6.47 6.47a.75.75 0 0 1-1.06-1.06L10.94 12 4.47 5.53a.75.75 0 0 1-.07-.98l.07-.08z" />
        </svg>
      </button>
    </div>
    <ul class="min-h-0 overflow-y-auto p-2">
      {#each rows as row (row.action)}
        <li class="flex items-center justify-between gap-4 rounded-md px-3 py-2 text-sm">
          <span class="min-w-0 truncate">{row.label}</span>
          <span class="flex max-w-[55%] shrink-0 flex-wrap justify-end gap-1">
            {#if row.bindings.length === 0}
              <span class="text-xs text-ink-muted">{m.shortcut_unassigned()}</span>
            {:else}
              {#each row.bindings as binding (binding)}
                <kbd
                  class="rounded border border-edge bg-panel-2 px-1.5 py-0.5 text-center text-xs font-semibold tabular-nums"
                >
                  {formatShortcutBinding(binding)}
                </kbd>
              {/each}
            {/if}
          </span>
        </li>
      {/each}
    </ul>
  </div>
</div>
