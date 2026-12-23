<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { api } from "#lib/api.js";
  import { apiLibrary } from "#lib/api/library.js";
  import { errorMessage } from "#lib/appErrors.js";
  import { m } from "#lib/paraglide/messages.js";
  import BrandMark from "#lib/components/BrandMark.svelte";
  import { brand } from "#lib/state/brand.svelte.js";
  import SyncStatus from "#lib/components/SyncStatus.svelte";
  import { layoutPreferences } from "#lib/state/layout.svelte.js";
  import { playlists } from "#lib/state/playlists.svelte.js";
  import { player } from "#lib/state/player.svelte.js";
  import { toast } from "#lib/state/toast.svelte.js";
  import { isOurDrag, readDrag } from "#lib/dragToPlaylist.js";
  import { playlistAddedToast } from "#lib/playlistAdd.js";
  import type { PlaylistDto } from "#lib/types.js";

  // Icons are Fluent System Icons (lib/ICONS.md): outline at rest, filled for
  // the current page.
  const search = [
    {
      href: "/search",
      label: m.nav_search,
      icon: "M16.1 17.16a8 8 0 1 1 1.06-1.06l4.62 4.62a.75.75 0 1 1-1.06 1.06zM17.5 11a6.5 6.5 0 1 0-13 0 6.5 6.5 0 0 0 13 0",
      activeIcon: "M15.84 17.37a8 8 0 1 1 1.43-1.4l4.43 4.31a1 1 0 1 1-1.4 1.44zM17 11a6 6 0 1 0-12 0 6 6 0 0 0 12 0",
    },
  ];
  const groups = [
    { id: "library", links: [
    {
      href: "/home",
      label: m.nav_home,
      icon: "M10.55 2.53c.84-.7 2.06-.7 2.9 0l6.75 5.7c.5.42.8 1.05.8 1.71v9.31c0 .97-.78 1.75-1.75 1.75h-3.5c-.97 0-1.75-.78-1.75-1.75v-5a.25.25 0 0 0-.25-.25h-3.5a.25.25 0 0 0-.25.25v5c0 .97-.78 1.75-1.75 1.75h-3.5C3.78 21 3 20.22 3 19.25v-9.3c0-.67.3-1.3.8-1.73zm1.93 1.15a.75.75 0 0 0-.96 0l-6.75 5.7a.8.8 0 0 0-.27.56v9.31c0 .14.11.25.25.25h3.5q.23-.01.25-.25v-5c0-.97.78-1.75 1.75-1.75h3.5c.97 0 1.75.78 1.75 1.75v5q.02.23.25.25h3.5q.23-.01.25-.25v-9.3q0-.36-.27-.58z",
      activeIcon: "M13.45 2.53c-.84-.7-2.06-.7-2.9 0L3.8 8.23c-.5.43-.8 1.05-.8 1.72v9.3c0 .97.78 1.75 1.75 1.75h3c.97 0 1.75-.78 1.75-1.75v-4c0-.68.54-1.23 1.22-1.25h2.56c.68.02 1.22.57 1.22 1.25v4c0 .97.78 1.75 1.75 1.75h3c.97 0 1.75-.78 1.75-1.75v-9.3c0-.67-.3-1.3-.8-1.72z",
    },
    {
      href: "/",
      label: m.nav_albums,
      icon: "M8.75 13C9.99 13 11 14 11 15.25v3.5C11 19.99 10 21 8.75 21h-3.5C4.01 21 3 20 3 18.75v-3.5C3 14.01 4 13 5.25 13zm10 0c1.24 0 2.25 1 2.25 2.25v3.5c0 1.24-1 2.25-2.25 2.25h-3.5C14.01 21 13 20 13 18.75v-3.5c0-1.24 1-2.25 2.25-2.25zm-10 1.5h-3.5a.75.75 0 0 0-.75.75v3.5c0 .41.34.75.75.75h3.5c.41 0 .75-.34.75-.75v-3.5a.75.75 0 0 0-.75-.75m10 0h-3.5a.75.75 0 0 0-.75.75v3.5c0 .41.34.75.75.75h3.5c.41 0 .75-.34.75-.75v-3.5a.75.75 0 0 0-.75-.75M8.75 3C9.99 3 11 4 11 5.25v3.5C11 9.99 10 11 8.75 11h-3.5C4.01 11 3 10 3 8.75v-3.5C3 4.01 4 3 5.25 3zm10 0C19.99 3 21 4 21 5.25v3.5C21 9.99 20 11 18.75 11h-3.5C14.01 11 13 10 13 8.75v-3.5C13 4.01 14 3 15.25 3zm-10 1.5h-3.5a.75.75 0 0 0-.75.75v3.5c0 .41.34.75.75.75h3.5c.41 0 .75-.34.75-.75v-3.5a.75.75 0 0 0-.75-.75m10 0h-3.5a.75.75 0 0 0-.75.75v3.5c0 .41.34.75.75.75h3.5c.41 0 .75-.34.75-.75v-3.5a.75.75 0 0 0-.75-.75",
      activeIcon: "M8.75 13C9.99 13 11 14 11 15.25v3.5C11 19.99 10 21 8.75 21h-3.5C4.01 21 3 20 3 18.75v-3.5C3 14.01 4 13 5.25 13zm10 0c1.24 0 2.25 1 2.25 2.25v3.5c0 1.24-1 2.25-2.25 2.25h-3.5C14.01 21 13 20 13 18.75v-3.5c0-1.24 1-2.25 2.25-2.25zm-10-10C9.99 3 11 4 11 5.25v3.5C11 9.99 10 11 8.75 11h-3.5C4.01 11 3 10 3 8.75v-3.5C3 4.01 4 3 5.25 3zm10 0C19.99 3 21 4 21 5.25v3.5C21 9.99 20 11 18.75 11h-3.5C14.01 11 13 10 13 8.75v-3.5C13 4.01 14 3 15.25 3z",
    },
    {
      href: "/recently-added",
      label: m.nav_recently_added,
      icon: "M3.5 12a8.5 8.5 0 1 1 17 0 8.5 8.5 0 0 1-17 0M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20m0 4.65a.75.75 0 0 0-1.5.1v6.1c.06.37.37.65.75.65h4.1a.75.75 0 0 0-.1-1.5H12V6.65",
      activeIcon: "M15.25 13.5h-4a.75.75 0 0 1-.75-.75v-6a.75.75 0 0 1 1.5 0V12h3.25a.75.75 0 0 1 0 1.5M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20",
    },
    {
      href: "/artists",
      label: m.nav_artists,
      icon: "M17.75 14C19 14 20 15 20 16.25v.57c0 .9-.32 1.76-.9 2.44Q16.74 22.01 12 22q-4.74.01-7.1-2.74a3.8 3.8 0 0 1-.9-2.43v-.58C4 15 5.01 14 6.25 14zm0 1.5H6.25a.75.75 0 0 0-.75.75v.58c0 .53.2 1.05.54 1.46C7.3 19.76 9.26 20.5 12 20.5q4.09 0 5.96-2.21c.35-.41.54-.93.54-1.47v-.57a.75.75 0 0 0-.75-.75M12 2a5 5 0 1 1 0 10 5 5 0 0 1 0-10m0 1.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7",
      activeIcon: "M17.75 14C19 14 20 15 20 16.25v.92q-.01.88-.5 1.6Q17.13 22 12 22q-5.15 0-7.49-3.24a2.8 2.8 0 0 1-.5-1.6v-.91C4 15 5 14 6.24 14zM12 2a5 5 0 1 1 0 10 5 5 0 0 1 0-10",
    },
    {
      href: "/songs",
      label: m.nav_songs,
      icon: "M19.7 2.15q.3.23.3.6V16.5a3.5 3.5 0 1 1-1.5-2.87V7.76L10 10.3v8.19a3.5 3.5 0 1 1-1.5-2.87V5.75c0-.33.22-.62.53-.72l10-3a.8.8 0 0 1 .67.12M10 8.75l8.5-2.56V3.76L10 6.3zM6.5 16.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4m8 0a2 2 0 1 0 4 0 2 2 0 0 0-4 0",
      activeIcon: "M20 2.75a.75.75 0 0 0-.97-.72l-10 3a.75.75 0 0 0-.53.72v9.88a3.5 3.5 0 1 0 1.5 2.62v-7.94l8.5-2.55v5.87a3.5 3.5 0 1 0 1.5 2.62z",
    },
    {
      href: "/playlists",
      label: m.nav_playlists,
      icon: "M3.25 17.5a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5zm-3.5-7a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5zm-3.5-7a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5z",
      activeIcon: "M3.5 16.5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3m4 .5H21a1 1 0 0 1 .12 2H7.5a1 1 0 0 1-.12-2zH21zm-4-6.5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3m4 .5H21a1 1 0 0 1 .12 2H7.5a1 1 0 0 1-.12-2zH21zm-4-6.5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3m4 .5H21a1 1 0 0 1 .12 2H7.5a1 1 0 0 1-.12-2zH21z",
    },
    {
      href: "/collections",
      label: m.nav_collections,
      icon: "M11.07 8h7.68a3.25 3.25 0 0 1 3.24 3.06l.01.19v7.5a3.25 3.25 0 0 1-3.07 3.24h-7.68a3.25 3.25 0 0 1-3.24-3.06L8 18.75v-7.5A3.25 3.25 0 0 1 11.07 8m7.68 1.5h-7.5c-.92 0-1.67.7-1.74 1.6l-.01.15v7.5c0 .92.7 1.67 1.6 1.74h7.65c.92 0 1.67-.7 1.74-1.6l.01-.14v-7.5c0-.97-.78-1.75-1.75-1.75M15 11c.41 0 .75.34.75.75v2.5h2.5a.75.75 0 0 1 0 1.5h-2.5v2.5a.75.75 0 0 1-1.5 0v-2.5h-2.5a.75.75 0 1 1 0-1.5h2.5v-2.5c0-.41.34-.75.75-.75m.58-6.77.05.18.7 2.59h-1.56l-.58-2.2a1.75 1.75 0 0 0-2.15-1.24L4.8 5.5a1.75 1.75 0 0 0-1.27 2l.03.14L5.5 14.9c.2.72.8 1.21 1.5 1.29v1.5a3.25 3.25 0 0 1-2.9-2.23l-.05-.17-1.94-7.25c-.45-1.67.5-3.39 2.12-3.92l.18-.06 7.24-1.94c1.68-.45 3.4.5 3.93 2.12",
      activeIcon: "M9.11 8.8q.52-.46 1.2-.66l.24-.07.16-.03.18-.02.18-.02h7.68a3.25 3.25 0 0 1 3.24 3.06l.01.19v7.5a3.25 3.25 0 0 1-3.07 3.24h-7.68a3.25 3.25 0 0 1-3.24-3.06L8 18.75V11.1l.02-.19.02-.2.04-.18.06-.22.08-.24.08-.2.09-.16.1-.16.14-.22.1-.12.13-.16.1-.11zM15 11c-.38 0-.7.28-.74.65l-.01.1v2.5h-2.5c-.38 0-.7.28-.74.65L11 15c0 .38.28.7.65.74h2.6v2.51c0 .38.28.7.65.74l.1.01c.38 0 .7-.28.74-.65l.01-.1v-2.5h2.5c.38 0 .7-.28.74-.65L19 15c0-.38-.28-.7-.65-.74l-.1-.01h-2.5v-2.5c0-.38-.28-.7-.65-.74zm.58-6.77.05.18.7 2.59h-5.08A4.25 4.25 0 0 0 7 11.25v6.43a3.25 3.25 0 0 1-2.9-2.23l-.05-.17-1.94-7.25c-.45-1.67.5-3.39 2.12-3.92l.18-.06 7.24-1.94c1.68-.45 3.4.5 3.93 2.12",
    },
    {
      href: "/favorites",
      label: m.nav_favorites,
      icon: "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6",
      activeIcon: "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6",
    },
    {
      href: "/genres",
      label: m.nav_genres,
      icon: "M19.75 2C20.99 2 22 3 22 4.25v5.46c0 .86-.34 1.69-.95 2.3l-8.5 8.5a3.25 3.25 0 0 1-4.6 0L3.5 16.06a3.25 3.25 0 0 1 0-4.6l8.5-8.5a3.3 3.3 0 0 1 2.3-.96zm0 1.5h-5.47c-.46 0-.9.18-1.23.51l-8.52 8.53c-.67.68-.66 1.78.02 2.46L9 19.45c.68.68 1.8.68 2.48 0l8.5-8.5c.33-.33.51-.77.51-1.24V4.25a.75.75 0 0 0-.75-.75M17 5.5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3",
      activeIcon: "M19.75 2C20.99 2 22 3 22 4.25v5.46c0 .86-.34 1.69-.95 2.3l-8.5 8.5a3.25 3.25 0 0 1-4.6 0L3.5 16.06a3.25 3.25 0 0 1 0-4.6l8.5-8.5a3.3 3.3 0 0 1 2.3-.96zM17 5.5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3",
    },
    ] },
    { id: "discover", links: [
    {
      href: "/discover",
      label: m.nav_discover,
      icon: "M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20m0 1.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M7.08 8.7c-.4-1.01.6-2.02 1.63-1.62l.2.09 3.75 1.42a4.8 4.8 0 0 1 2.75 2.75l.16.43 1.63 3.79a1.25 1.25 0 0 1-1.64 1.64l-3.76-1.61-.46-.18a4.8 4.8 0 0 1-2.75-2.75L7.21 9.03zm3 3.48c.32.8.95 1.44 1.74 1.78l.52.23 2.98 1.13-1.14-3-.22-.5a3.3 3.3 0 0 0-1.78-1.74L8.7 8.7z",
      activeIcon: "M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20M8.56 7.43a.88.88 0 0 0-1.13 1.13l1.5 3.97a4.4 4.4 0 0 0 2.54 2.53l3.97 1.5a.88.88 0 0 0 1.13-1.12l-1.51-3.96a4.4 4.4 0 0 0-2.53-2.54z",
    },
    {
      href: "/smart",
      label: m.nav_smart_views,
      icon: "M13.5 16a.75.75 0 0 1 0 1.5h-3a.75.75 0 0 1 0-1.5zm3-5a.75.75 0 0 1 0 1.5h-9a.75.75 0 0 1 0-1.5zm3-5a.75.75 0 0 1 0 1.5h-15a.75.75 0 0 1 0-1.5z",
      activeIcon: "M10 16h4a1 1 0 0 1 .12 2H10a1 1 0 0 1-.12-2zh4zm-2-5h8a1 1 0 0 1 .12 2H8a1 1 0 0 1-.12-2zh8zM5 6h14a1 1 0 0 1 .12 2H5a1 1 0 0 1-.12-2zh14z",
    },
    ] },
    { id: "activity", links: [
    {
      href: "/stats",
      label: m.nav_stats,
      icon: "M13.25 3c1.24 0 2.25 1 2.25 2.25V7h3.25C19.99 7 21 8 21 9.25v11c0 .41-.34.75-.75.75H3.75a.75.75 0 0 1-.75-.75v-8C3 11.01 4 10 5.25 10H8.5V5.25C8.5 4.01 9.5 3 10.75 3zm-8 8.5a.75.75 0 0 0-.75.75v7.25h4v-8zm5.5-7a.75.75 0 0 0-.75.75V19.5h4V5.25a.75.75 0 0 0-.75-.75zm4.75 15h4V9.25a.75.75 0 0 0-.75-.75H15.5z",
      activeIcon: "M7.5 10v11H3.75a.75.75 0 0 1-.75-.75v-8C3 11.01 4 10 5.25 10zm5.25-7C13.99 3 15 4 15 5.25V21H9V5.25C9 4.01 10 3 11.25 3zm6 4C19.99 7 21 8 21 9.25v11c0 .41-.34.75-.75.75H16.5V7z",
    },
    {
      href: "/history",
      label: m.nav_history,
      icon: "M12 4.5a7.5 7.5 0 1 1-7.42 6.4c.07-.46-.26-.9-.72-.9-.37 0-.7.26-.76.62Q3 11.3 3 12a9 9 0 1 0 3-6.7V4.24a.75.75 0 0 0-1.5 0v3c0 .41.34.75.75.75h3a.75.75 0 0 0 0-1.5H6.9a7.5 7.5 0 0 1 5.1-2m.5 3.25a.75.75 0 0 0-1.5 0v4.5c0 .41.34.75.75.75h3a.75.75 0 0 0 0-1.5H12.5z",
      activeIcon: "M12 5a7 7 0 1 1-6.95 6.12 1 1 0 1 0-1.98-.24Q3 11.42 3 12a9 9 0 1 0 4-7.48V4a1 1 0 0 0-2 0v3a1 1 0 0 0 1 1h3a1 1 0 0 0 0-2h-.6c1.05-.64 2.28-1 3.6-1m1 3a1 1 0 1 0-2 0v4a1 1 0 0 0 1 1h2.5a1 1 0 1 0 0-2H13z",
    },
    ] },
  ];
  const settings = [
    {
      href: "/settings",
      label: m.nav_settings,
      icon: "M12.01 2.25q1.11.01 2.18.25c.32.07.55.33.59.65l.17 1.53a1.38 1.38 0 0 0 1.92 1.11l1.4-.61c.3-.13.64-.06.85.17a10 10 0 0 1 2.2 3.8c.1.3 0 .63-.26.82l-1.25.92a1.38 1.38 0 0 0 0 2.22l1.25.92c.26.19.36.52.27.82a10 10 0 0 1-2.2 3.8.75.75 0 0 1-.85.17l-1.4-.62a1.38 1.38 0 0 0-1.93 1.12l-.17 1.52a.75.75 0 0 1-.58.65 9.5 9.5 0 0 1-4.4 0 .75.75 0 0 1-.57-.65l-.17-1.52a1.38 1.38 0 0 0-1.93-1.11l-1.4.62a.75.75 0 0 1-.85-.18 10 10 0 0 1-2.2-3.8c-.1-.3 0-.63.26-.82l1.25-.92a1.38 1.38 0 0 0 0-2.22l-1.24-.92a.75.75 0 0 1-.28-.82 10 10 0 0 1 2.2-3.8c.23-.23.57-.3.86-.17l1.4.62c.4.17.86.15 1.25-.08.38-.22.63-.6.68-1.04l.17-1.53a.75.75 0 0 1 .58-.65q1.08-.24 2.2-.25m0 1.5q-.67 0-1.35.12l-.11.97a2.9 2.9 0 0 1-4.03 2.33l-.9-.4A8 8 0 0 0 4.29 9.1l.8.59a2.88 2.88 0 0 1 0 4.64l-.8.59a8 8 0 0 0 1.35 2.32l.9-.4a2.88 2.88 0 0 1 4.02 2.32l.1.99q1.35.22 2.7 0l.1-.99a2.88 2.88 0 0 1 4.02-2.32l.9.4a8 8 0 0 0 1.35-2.32l-.8-.59a2.88 2.88 0 0 1 0-4.64l.8-.59a8 8 0 0 0-1.35-2.32l-.9.4q-.55.24-1.15.24c-1.47 0-2.7-1.1-2.86-2.57l-.11-.97q-.68-.11-1.34-.12M12 8.25a3.75 3.75 0 1 1 0 7.5 3.75 3.75 0 0 1 0-7.5m0 1.5a2.25 2.25 0 1 0 0 4.5 2.25 2.25 0 0 0 0-4.5",
      activeIcon: "M12.01 2.25q1.11.01 2.18.25c.32.07.55.33.59.65l.17 1.53a1.38 1.38 0 0 0 1.92 1.11l1.4-.61c.3-.13.64-.06.85.17a10 10 0 0 1 2.2 3.8c.1.3 0 .63-.26.82l-1.25.92a1.38 1.38 0 0 0 0 2.22l1.25.92c.26.19.36.52.27.82a10 10 0 0 1-2.2 3.8.75.75 0 0 1-.85.17l-1.4-.62a1.38 1.38 0 0 0-1.93 1.12l-.17 1.52a.75.75 0 0 1-.58.65 9.5 9.5 0 0 1-4.4 0 .75.75 0 0 1-.57-.65l-.17-1.52a1.38 1.38 0 0 0-1.93-1.11l-1.4.62a.75.75 0 0 1-.85-.18 10 10 0 0 1-2.2-3.8c-.1-.3 0-.63.26-.82l1.25-.92a1.38 1.38 0 0 0 0-2.22l-1.24-.92a.75.75 0 0 1-.28-.82 10 10 0 0 1 2.2-3.8c.23-.23.57-.3.86-.17l1.4.62c.4.17.86.15 1.25-.08.38-.22.63-.6.68-1.04l.17-1.53a.75.75 0 0 1 .58-.65q1.08-.24 2.2-.25M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6",
    },
  ];

  onMount(() => playlists.refresh());

  /** The playlist a drag is hovering, so it can light up. */
  let dropTarget = $state<string | null>(null);

  async function onDrop(event: DragEvent, playlist: PlaylistDto) {
    const payload = readDrag(event);
    dropTarget = null;
    if (!payload) return;
    event.preventDefault();
    try {
      // An album arrives as an id: the card that was dragged does not know its
      // tracks, and asking now costs one request instead of one per album
      // dragged past.
      const trackIds =
        payload.trackIds ?? (await api.getAlbum(payload.albumId!)).tracks.map((track) => track.id);
      if (trackIds.length === 0) return;
      const added = await apiLibrary.playlistAdd(playlist.id, trackIds);
      playlists.refresh();
      const { message, kind } = playlistAddedToast(playlist.name, trackIds, added);
      toast.show(message, { kind });
    } catch (e) {
      player.error = errorMessage(e);
    }
  }
</script>

{#snippet navLink(link: (typeof search)[number])}
  {const current = $derived(page.url.pathname === link.href)}
  <a
    href={link.href}
    class="relative flex min-h-9 shrink-0 items-center gap-3 rounded-md px-3 text-sm transition-colors max-[1007px]:justify-center max-[1007px]:px-0
      {current ? 'bg-ink/10 font-semibold text-ink' : 'text-ink-muted hover:bg-ink/5 hover:text-ink'}"
    aria-current={current ? "page" : undefined}
    title={link.label()}
  >
    {#if current}
      <span class="nav-pill absolute left-0 h-4 w-[3px] rounded-full bg-accent" aria-hidden="true"></span>
    {/if}
    <svg viewBox="0 0 24 24" class="h-5 w-5 shrink-0" fill="currentColor" aria-hidden="true">
      <path d={current ? link.activeIcon : link.icon} />
    </svg>
    <span class="truncate max-[1007px]:sr-only">{link.label()}</span>
  </a>
{/snippet}

<!-- Below 1008px the pane shows icons only, as a WinUI NavigationView does.
     Search stays on top and Settings at the bottom; the rest scrolls. -->
<aside
  class="surface flex min-h-0 w-(--sidebar-width) shrink-0 flex-col gap-1 rounded-panel bg-panel p-2 max-[1007px]:w-14"
  style="--sidebar-width: {layoutPreferences.active.sidebarWidth}px;"
>
  {#if !brand.inTitleBar}
    <div class="flex shrink-0 items-center gap-2 px-3 py-2 max-[1007px]:justify-center max-[1007px]:px-0">
      <div class="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-accent">
        <BrandMark class="h-3.5 w-3.5 text-(--color-on-accent)" />
      </div>
      <span class="text-sm font-semibold max-[1007px]:sr-only">{m.app_name()}</span>
    </div>
  {/if}

  {@render navLink(search[0])}

  <nav class="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto max-[1007px]:[scrollbar-width:none] max-[1007px]:[&::-webkit-scrollbar]:hidden">
    {#each groups as group (group.id)}
      <div class="flex flex-col gap-0.5 {group.id === 'library' ? '' : 'border-t border-edge pt-1'}">
        {#each group.links as link (link.href)}
          {@render navLink(link)}
        {/each}
      </div>
    {/each}

    {#if playlists.items.length > 0}
      <div class="mt-3 border-t border-edge pt-3 max-[1007px]:hidden">
        <a
          href="/playlists"
          class="flex items-center justify-between px-3 pb-1 text-xs font-semibold text-ink-muted transition-colors hover:text-ink"
        >
          {m.nav_playlists()}
          <span class="tabular-nums">{playlists.items.length}</span>
        </a>
        {#each playlists.items as playlist (playlist.id)}
          <a
            href="/playlist/{playlist.id}"
            class="block truncate rounded-md px-3 py-1.5 text-sm transition-colors
              {page.url.pathname === `/playlist/${playlist.id}`
              ? 'text-ink'
              : 'text-ink-muted hover:text-ink'}
              {dropTarget === playlist.id ? 'bg-accent text-(--color-on-accent)' : ''}"
            ondragenter={(event) => {
              // Taken like `dragover`, or a drop while the list scrolls under
              // the pointer is lost (see PlaylistTrackList.svelte).
              if (isOurDrag(event)) event.preventDefault();
            }}
            ondragover={(event) => {
              // Only ours: a file or a link dragged in must not look droppable.
              if (!isOurDrag(event)) return;
              event.preventDefault();
              if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
              dropTarget = playlist.id;
            }}
            ondragleave={() => {
              if (dropTarget === playlist.id) dropTarget = null;
            }}
            ondrop={(event) => void onDrop(event, playlist)}
          >
            {playlist.name}
          </a>
        {/each}
      </div>
    {/if}
  </nav>

  <div class="shrink-0 border-t border-edge pt-1">
    <SyncStatus />
    {@render navLink(settings[0])}
  </div>
</aside>
