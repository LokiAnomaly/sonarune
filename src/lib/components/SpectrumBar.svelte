<script lang="ts">
  import { onMount } from "svelte";
  import { Channel, invoke } from "@tauri-apps/api/core";
  import { ACCENT_CHANGED } from "#lib/theme.js";
  import { player } from "#lib/state/player.svelte.js";
  import { decodeFrame, toMono } from "#lib/visualizer/pcm.js";
  import { SpectrumAnalyzer } from "#lib/visualizer/spectrum.js";

  // A lightweight spectrum analyzer. Subscribes to the same Rust PCM tap the
  // visualizer uses (multi-subscriber, so both can run) and draws a log-spaced
  // FFT of the post-EQ signal, folded from the stereo feed to its mid
  // channel. Zero cost server-side when nothing plays.
  let { class: cls = "h-16 w-full" }: { class?: string } = $props();

  const BARS = 56;
  // Every draw is a frame for the desktop compositor too: 30 a second look
  // lively enough, and none at all once the bars lie still.
  const FRAME_MS = 1000 / 30;
  const STILL = 0.002;

  let canvas = $state<HTMLCanvasElement | null>(null);

  const analyzer = new SpectrumAnalyzer(BARS);
  // Smoothed bar values and the levels they move toward.
  const targets = new Float32Array(BARS);
  const values = new Float32Array(BARS);

  onMount(() => {
    const channel = new Channel<ArrayBuffer>();
    // Every frame goes into the analyzer's window; the FFT runs once per
    // animation frame on the newest samples, so a backlog (the main thread
    // busy, e.g. Butterchurn also rendering) can't turn into latency.
    channel.onmessage = (frame) => {
      const pcm = decodeFrame(frame);
      if (!pcm) return;
      // The frame's rate is its pace on the clock, the track's rate times the
      // playback speed; with the pitch kept, the music still sounds at the
      // track's own rate.
      const { speed, preservePitch } = player.state;
      const pitchRate = preservePitch && speed > 0 ? pcm.sampleRate / speed : pcm.sampleRate;
      analyzer.push(toMono(pcm.samples, pcm.channels), pcm.sampleRate, performance.now(), pitchRate);
      wake();
    };
    let raf = 0;
    let drawnAt = 0;
    let disposed = false;
    // The canvas needs the color as a value; re-read it whenever the accent
    // changes (settings, or the cover accent following the track).
    const readAccent = () =>
      getComputedStyle(document.documentElement).getPropertyValue("--color-accent").trim() ||
      "#1db954";
    let accent = readAccent();
    const onAccentChanged = () => {
      accent = readAccent();
      wake();
    };
    window.addEventListener(ACCENT_CHANGED, onAccentChanged);

    // A spectrum, not a visualizer: it may sleep with its window, which then
    // simply sends it nothing (src-tauri/src/player/tap.rs, `TapConsumer`).
    invoke("visualizer_subscribe", { channel, consumer: "spectrum" }).catch(() => {});

    // `raf` is 0 while the loop sleeps.
    function wake() {
      if (!raf && !disposed) raf = requestAnimationFrame(draw);
    }

    function draw(now: number) {
      raf = 0;
      if (disposed) return;
      // The margin keeps a 60 Hz screen at every second refresh.
      if (now - drawnAt < FRAME_MS - 4) return wake();
      drawnAt = now;
      // The tap sends nothing while playback is paused or stopped: let the
      // bars fall instead of freezing on the last spectrum.
      const stale = !analyzer.analyze(targets) && analyzer.isStale(now);
      if (stale) targets.fill(0);
      const el = canvas;
      const ctx = el?.getContext("2d");
      if (!el || !ctx) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const w = Math.max(1, Math.round(el.clientWidth * dpr));
      const h = Math.max(1, Math.round(el.clientHeight * dpr));
      if (el.width !== w || el.height !== h) {
        el.width = w;
        el.height = h;
      }
      ctx.clearRect(0, 0, w, h);
      ctx.fillStyle = accent;
      let moving = !stale;
      const gap = Math.max(1, Math.round(w / BARS / 6));
      const barW = (w - gap * (BARS - 1)) / BARS;
      for (let b = 0; b < BARS; b++) {
        // Fast attack, slow release for a lively-but-smooth feel.
        const t = targets[b];
        values[b] += (t - values[b]) * (t > values[b] ? 0.8 : 0.23);
        if (values[b] < STILL && t === 0) values[b] = 0;
        else if (stale) moving = true;
        const bh = Math.max(dpr, values[b] * h);
        ctx.globalAlpha = 0.35 + 0.65 * values[b];
        ctx.fillRect(b * (barW + gap), h - bh, barW, bh);
      }
      ctx.globalAlpha = 1;
      // Fallen flat with nothing coming in: sleep until a frame arrives.
      if (moving) wake();
    }
    // Sizing the canvas clears it, so draw again.
    const resized = new ResizeObserver(wake);
    if (canvas) resized.observe(canvas);
    wake();

    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      resized.disconnect();
      window.removeEventListener(ACCENT_CHANGED, onAccentChanged);
      invoke("visualizer_unsubscribe", { channelId: channel.id }).catch(() => {});
    };
  });
</script>

<canvas bind:this={canvas} class={cls} aria-hidden="true"></canvas>
