<script lang="ts" module>
  // 24x24 symbol per empty view.
  const ICONS = {
    albums:
      "M12 18a6 6 0 1 0 0-12 6 6 0 0 0 0 12m0-16a10 10 0 1 0 0 20 10 10 0 0 0 0-20M3.5 12a8.5 8.5 0 1 1 17 0 8.5 8.5 0 0 1-17 0",
    heart:
      "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6m6.55 6.54L12 19.48l-7.36-7.36a3.87 3.87 0 1 1 5.48-5.48L11.47 8c.3.3.79.29 1.08-.02l1.33-1.34a3.88 3.88 0 0 1 5.49 5.48",
    playlist:
      "M3.25 17.5a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5zm-3.5-7a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5zm-3.5-7a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5z",
    search:
      "M16.1 17.16a8 8 0 1 1 1.06-1.06l4.62 4.62a.75.75 0 1 1-1.06 1.06zM17.5 11a6.5 6.5 0 1 0-13 0 6.5 6.5 0 0 0 13 0",
    stats: "M13.25 3c1.24 0 2.25 1 2.25 2.25V7h3.25C19.99 7 21 8 21 9.25v11c0 .41-.34.75-.75.75H3.75a.75.75 0 0 1-.75-.75v-8C3 11.01 4 10 5.25 10H8.5V5.25C8.5 4.01 9.5 3 10.75 3zm-8 8.5a.75.75 0 0 0-.75.75v7.25h4v-8zm5.5-7a.75.75 0 0 0-.75.75V19.5h4V5.25a.75.75 0 0 0-.75-.75zm4.75 15h4V9.25a.75.75 0 0 0-.75-.75H15.5z",
    discover:
      "M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20m0 1.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M7.08 8.7c-.4-1.01.6-2.02 1.63-1.62l.2.09 3.75 1.42a4.8 4.8 0 0 1 2.75 2.75l.16.43 1.63 3.79a1.25 1.25 0 0 1-1.64 1.64l-3.76-1.61-.46-.18a4.8 4.8 0 0 1-2.75-2.75L7.21 9.03zm3 3.48c.32.8.95 1.44 1.74 1.78l.52.23 2.98 1.13-1.14-3-.22-.5a3.3 3.3 0 0 0-1.78-1.74L8.7 8.7z",
    collection:
      "M2 6.25C2 4.45 3.46 3 5.25 3h13.5C20.55 3 22 4.46 22 6.25v11.5c0 1.8-1.46 3.25-3.25 3.25H5.25A3.25 3.25 0 0 1 2 17.75zM5.25 4.5c-.97 0-1.75.78-1.75 1.75v11.5c0 .97.78 1.75 1.75 1.75h13.5c.97 0 1.75-.78 1.75-1.75V6.25c0-.97-.78-1.75-1.75-1.75zM9 9.25v5.5a1 1 0 0 0 1.48.88l5-2.75a1 1 0 0 0 0-1.76l-5-2.75A1 1 0 0 0 9 9.25",
    genre:
      "M19.75 2C20.99 2 22 3 22 4.25v5.46c0 .86-.34 1.69-.95 2.3l-8.5 8.5a3.25 3.25 0 0 1-4.6 0L3.5 16.06a3.25 3.25 0 0 1 0-4.6l8.5-8.5a3.3 3.3 0 0 1 2.3-.96zm0 1.5h-5.47c-.46 0-.9.18-1.23.51l-8.52 8.53c-.67.68-.66 1.78.02 2.46L9 19.45c.68.68 1.8.68 2.48 0l8.5-8.5c.33-.33.51-.77.51-1.24V4.25a.75.75 0 0 0-.75-.75M17 5.5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3",
    filter: "M13.5 16a.75.75 0 0 1 0 1.5h-3a.75.75 0 0 1 0-1.5zm3-5a.75.75 0 0 1 0 1.5h-9a.75.75 0 0 1 0-1.5zm3-5a.75.75 0 0 1 0 1.5h-15a.75.75 0 0 1 0-1.5z",
    home: "M10.55 2.53c.84-.7 2.06-.7 2.9 0l6.75 5.7c.5.42.8 1.05.8 1.71v9.31c0 .97-.78 1.75-1.75 1.75h-3.5c-.97 0-1.75-.78-1.75-1.75v-5a.25.25 0 0 0-.25-.25h-3.5a.25.25 0 0 0-.25.25v5c0 .97-.78 1.75-1.75 1.75h-3.5C3.78 21 3 20.22 3 19.25v-9.3c0-.67.3-1.3.8-1.73zm1.93 1.15a.75.75 0 0 0-.96 0l-6.75 5.7a.8.8 0 0 0-.27.56v9.31c0 .14.11.25.25.25h3.5q.23-.01.25-.25v-5c0-.97.78-1.75 1.75-1.75h3.5c.97 0 1.75.78 1.75 1.75v5q.02.23.25.25h3.5q.23-.01.25-.25v-9.3q0-.36-.27-.58z",
    lyrics:
      "M18.25 11c.38 0 .7.28.74.65l.01.1v.5a6.75 6.75 0 0 1-6.25 6.73v2.27a.75.75 0 0 1-1.5.1v-2.37A6.75 6.75 0 0 1 5 12.48v-.73a.75.75 0 0 1 1.5-.1v.6a5.25 5.25 0 0 0 5.03 5.25h.72a5.25 5.25 0 0 0 5.25-5.03v-.72c0-.41.34-.75.75-.75M12 2a4 4 0 0 1 4 4v6a4 4 0 0 1-8 0V6a4 4 0 0 1 4-4m0 1.5A2.5 2.5 0 0 0 9.5 6v6a2.5 2.5 0 0 0 5 0V6A2.5 2.5 0 0 0 12 3.5",
  } as const;

  type EmptyIcon = keyof typeof ICONS;

  /** Call to action: a link (`href`) or a button (`onclick`). */
  interface EmptyAction {
    label: string;
    href?: string;
    onclick?: () => void;
  }
</script>

<script lang="ts">
  interface Props {
    icon: EmptyIcon;
    title: string;
    hint?: string;
    action?: EmptyAction;
    /** Smaller, for panels and page sections. */
    compact?: boolean;
  }

  let { icon, title, hint, action, compact = false }: Props = $props();

  const actionClass =
    "mt-1 rounded-md bg-accent px-4 py-1.5 text-sm font-semibold text-(--color-on-accent) transition-colors hover:bg-accent-hover";
</script>

<div class="flex flex-col items-center text-center {compact ? 'gap-2 px-4 py-6' : 'gap-3 px-6 py-14'}">
  <!-- A small still life in theme tokens: two tilted glass cards behind a
       tinted disc carrying the view's symbol. -->
  <div class="relative {compact ? 'mb-1 h-14 w-14' : 'mb-2 h-24 w-24'}" aria-hidden="true">
    <div class="absolute inset-0 -rotate-12 rounded-xl bg-ink/5 ring-1 ring-edge"></div>
    <div class="absolute inset-0 rotate-6 rounded-xl bg-ink/5 ring-1 ring-edge"></div>
    <div
      class="absolute inset-[18%] flex items-center justify-center rounded-full bg-accent/15 text-accent ring-1 ring-accent/25"
    >
      <svg viewBox="0 0 24 24" class={compact ? "h-5 w-5" : "h-8 w-8"} fill="currentColor">
        <path d={ICONS[icon]} />
      </svg>
    </div>
  </div>
  <p class="max-w-sm font-semibold {compact ? 'text-sm' : 'text-md'}">{title}</p>
  {#if hint}
    <p class="max-w-sm text-sm text-ink-muted">{hint}</p>
  {/if}
  {#if action}
    {#if action.href}
      <a href={action.href} class={actionClass}>{action.label}</a>
    {:else}
      <button class={actionClass} onclick={action.onclick}>{action.label}</button>
    {/if}
  {/if}
</div>
