<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "#lib/api.js";
  import { errorMessage } from "#lib/appErrors.js";
  import { m } from "#lib/paraglide/messages.js";
  import { announceLyricsSettings } from "#lib/lyricsRevision.js";
  import { player } from "#lib/state/player.svelte.js";
  import type { LyricsProvider, LyricsSettings } from "#lib/types.js";

  const NAMES: Record<LyricsProvider, string> = { lrclib: "LRCLIB", netease: "NetEase" };

  let settings = $state<LyricsSettings | null>(null);

  // Enabled ones first, in the order they are asked; the rest below.
  const rows = $derived.by(() => {
    const on = settings?.providers ?? [];
    return [...on, ...(Object.keys(NAMES) as LyricsProvider[]).filter((p) => !on.includes(p))];
  });

  onMount(() => {
    api
      .getLyricsSettings()
      .then((stored) => (settings = stored))
      .catch((e) => (player.error = errorMessage(e)));
  });

  async function save(change: Partial<LyricsSettings>) {
    if (!settings) return;
    settings = { ...settings, ...change };
    try {
      await api.setLyricsSettings($state.snapshot(settings));
      announceLyricsSettings();
    } catch (e) {
      player.error = errorMessage(e);
    }
  }

  function toggle(provider: LyricsProvider, on: boolean) {
    const others = (settings?.providers ?? []).filter((p) => p !== provider);
    void save({ providers: on ? [...others, provider] : others });
  }

  function moveUp(index: number) {
    const providers = [...(settings?.providers ?? [])];
    [providers[index - 1], providers[index]] = [providers[index], providers[index - 1]];
    void save({ providers });
  }
</script>

{#if settings}
  <section class="mb-8 rounded-lg bg-card p-5">
    <h2 class="mb-4 text-sm font-semibold text-ink-muted">{m.lyrics_title()}</h2>

    <label class="flex items-center justify-between gap-4">
      <div>
        <p class="text-sm font-medium">{m.settings_lyrics_online()}</p>
        <p class="mt-0.5 max-w-md text-xs text-ink-muted">{m.settings_lyrics_online_hint()}</p>
      </div>
      <input
        type="checkbox"
        role="switch"
        checked={settings.online}
        onchange={(e) => void save({ online: e.currentTarget.checked })}
      />
    </label>

    {#if settings.online}
      <label class="mt-5 flex items-center justify-between gap-4">
        <div>
          <p class="text-sm font-medium">{m.settings_lyrics_prefer_local()}</p>
          <p class="mt-0.5 max-w-md text-xs text-ink-muted">{m.settings_lyrics_prefer_local_hint()}</p>
        </div>
        <input
          type="checkbox"
          role="switch"
          checked={settings.preferLocal}
          onchange={(e) => void save({ preferLocal: e.currentTarget.checked })}
        />
      </label>

      <div class="mt-5">
        <p class="text-sm font-medium">{m.settings_lyrics_providers()}</p>
        <p class="mt-0.5 max-w-md text-xs text-ink-muted">{m.settings_lyrics_providers_hint()}</p>
        <ul class="mt-2 flex flex-col gap-1">
          {#each rows as provider, index (provider)}
            {const enabled = $derived(settings.providers.includes(provider))}
            <li class="flex min-h-10 items-center gap-3 rounded-md border border-edge px-3">
              <span class="mr-auto text-sm">{NAMES[provider]}</span>
              {#if enabled && index > 0}
                <button
                  class="rounded px-2 py-1 text-xs font-semibold text-ink-muted hover:bg-ink/10 hover:text-ink"
                  onclick={() => moveUp(index)}
                >
                  {m.settings_lyrics_move_up()}
                </button>
              {/if}
              <input
                type="checkbox"
                role="switch"
                aria-label={NAMES[provider]}
                checked={enabled}
                onchange={(e) => toggle(provider, e.currentTarget.checked)}
              />
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  </section>
{/if}
