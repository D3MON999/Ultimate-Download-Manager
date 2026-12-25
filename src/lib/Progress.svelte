<script lang="ts">
  import { applyTheme } from "$lib/theme/apply";
  // A download's progress window: the bar, what's in and how fast, its parts as the
  // engine splits them, and Pause, Hide, Cancel; when it's done, Open and Open folder.
  import Icon from "$lib/Icon.svelte";
  import { api, inTauri, type Details, type Row } from "$lib/api";
  import type { IconName } from "$lib/icons";
  import * as fmt from "$lib/format";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onDestroy, onMount } from "svelte";
  import ErrorBox from "$lib/ErrorBox.svelte";
  import ServerFlag from "$lib/ServerFlag.svelte";

  // `fresh`: this window started the download (Download video, Download file info), so its
  // finish counts even when the first look already finds it done (a small file).
  let { id, fresh = false }: { id: number; fresh?: boolean } = $props();

  let row = $state<Row | null>(null);
  let details = $state<Details | null>(null);
  let gone = $state("");
  let confirmCancel = $state(false);

  const ICONS: Record<string, IconName> = { video: "video", music: "music", docs: "doc", archives: "archive", programs: "app", images: "image", torrents: "magnet" };
  const pct = $derived(row ? (row.state === "done" ? 100 : fmt.percent(row.done, row.size)) : null);
  const file = $derived(details?.kind === "file" ? details.file : null);
  const parts = $derived(file?.segments ?? []);
  const statusText = $derived.by(() => {
    if (!row) return "";
    switch (row.state) {
      case "downloading": return row.size ? "Downloading" : "Downloading (size unknown)";
      case "queued": return "Waiting in the queue";
      case "paused": return "Paused";
      case "failed": return "Stopped";
      case "done": return "Download complete";
    }
  });

  // The last minute of speed, two samples a second, and its middle and top.
  let speeds = $state<number[]>([]);
  const now = $derived(row?.state === "downloading" ? row.speed : 0);
  const peak = $derived(Math.max(1, ...speeds));
  const average = $derived(speeds.length ? speeds.reduce((a, b) => a + b, 0) / speeds.length : 0);
  const line = $derived(speeds.map((v, i) => `${(((120 - speeds.length + i) / 119) * 100).toFixed(2)},${(38 - (v / peak) * 34).toFixed(2)}`).join(" "));
  const from = $derived(((120 - speeds.length) / 119) * 100);

  async function load() {
    await look();
    if (row?.state === "downloading") speeds = [...speeds.slice(-119), row.speed];
  }

  async function look() {
    if (!inTauri) {
      row = demoRow();
      details = demoDetails();
      return;
    }
    try {
      row = await invoke<Row>("download_row", { id });
      if (row.state === "downloading" || details == null) details = await api.details(id).catch(() => details);
      noteState(row.state);
    } catch (e) {
      gone = String(e);
    }
  }

  // Settings → "When a download finishes" → its window: the Download complete view (the
  // default), or the window closes by itself. Only for a finish this window saw happen: one
  // opened on a download already done (from the list) stays. Closing only closes the window:
  // the file is complete by then, and other downloads go on.
  // svelte-ignore state_referenced_locally
  let seen: Row["state"] | null = fresh ? "queued" : null;
  let closing = false;
  async function noteState(state: Row["state"]) {
    const was = seen;
    seen = state;
    if (state !== "done" || was == null || was === "done" || closing) return;
    closing = true;
    const s = await api.settings().catch(() => null);
    if (s?.window_after_done === "close") setTimeout(close, 600);
    else closing = false;
  }

  // The window's title shows how far it is (seen on the taskbar).
  $effect(() => {
    if (!inTauri || !row) return;
    const title = row.state === "done" ? `Complete · ${row.display}` : `${pct != null ? `${Math.floor(pct)}% ` : ""}${row.display}`;
    getCurrentWindow().setTitle(title).catch(() => {});
  });

  const close = () => (inTauri ? getCurrentWindow().close() : undefined);
  const act = async (p: Promise<unknown>) => {
    try {
      await p;
    } catch (e) {
      gone = String(e);
    }
    load();
  };

  let timer: ReturnType<typeof setInterval>;
  onMount(() => {
    if (inTauri) invoke("watch_progress", { id }).catch(() => {});
    load();
    timer = setInterval(load, 500);
    if (inTauri) {
      api.settings().then((s) => {
        applyTheme(s.theme, s.accent);
      });
    }
  });
  onDestroy(() => clearInterval(timer));

  // ---- sample data for the browser preview
  let demoDone = 812_000_000;
  function demoRow(): Row {
    demoDone = Math.min(2_097_152_000, demoDone + 9_000_000);
    return {
      id, url: "https://files.example.com/photos-backup.part1.rar", name: null, dir: "D:\\Downloads\\Compressed",
      file: "D:\\Downloads\\Compressed\\photos-backup.part1.rar", size: 2_097_152_000, done: demoDone,
      state: "downloading", error: null, category: "archives", referer: null, created_at: 0, finished_at: null, kind: "file",
      display: "photos-backup.part1.rar", speed: 18_400_000, eta: 70, conns: 8,
    } as Row;
  }
  function demoDetails(): Details {
    const size = 2_097_152_000;
    const n = 8;
    const fill = [1, 0.62, 0.55, 0.48, 0.41, 0.33, 0.27, 0.2];
    const segments: [number, number, number][] = Array.from({ length: n }, (_, i) => {
      const s = Math.floor((size / n) * i), e = Math.floor((size / n) * (i + 1));
      return [s, s + Math.floor((e - s) * fill[i]), e];
    });
    return { kind: "file", item: { limit_kib: 0, priority: 0, checksum: null, password: false }, file: { segments, connections: segments.map(() => [0, 2_300_000, true]), resumable: true, server: { ip: "88.198.54.17", country: "DE", flag: [256, 72], rtt_ms: 24, proxied: false, cdn: null } } };
  }
</script>

<div class="pw">
  {#if gone && !row}
    <div class="gone"><p>{gone}</p><button class="b" onclick={close}>Close</button></div>
  {:else if row}
    <div class="head">
      <span class="ficon" class:ok={row.state === "done"}><Icon name={row.state === "done" ? "done" : (ICONS[row.category] ?? "file")} size={20} /></span>
      <div class="what">
        <b title={row.display}>{row.display}</b>
        <span class="status" class:good={row.state === "downloading" || row.state === "done"} class:bad={row.state === "failed"}>{statusText}</span>
      </div>
    </div>

    <div class="big">
      <span class="pc">{pct != null ? pct.toFixed(1) : "—"}<i>%</i></span>
      <span class="of">{row.state === "done" ? fmt.bytes(row.size) : row.size ? `${fmt.bytes(row.done)} of ${fmt.bytes(row.size)}` : fmt.bytes(row.done)}</span>
      {#if row.state === "downloading"}
        <dl>
          <div><dt>Time left</dt><dd>{fmt.eta(row.eta) || "Working it out"}</dd></div>
          <div><dt>{row.kind === "torrent" ? "Peers" : "Connections"}</dt><dd>{row.conns}</dd></div>
          <div><dt>Can resume</dt><dd>{file?.resumable == null ? "—" : file.resumable ? "Yes" : "No"}</dd></div>
        </dl>
      {/if}
    </div>

    <!-- One bar: the whole file, each connection filling its part in its own colour. -->
    <div class="bar" class:split={parts.length > 1 && row.state !== "done"} role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct ?? undefined} aria-label="Progress">
      {#if parts.length > 1 && row.state !== "done"}
        {#each parts as [s, c, e], i (i)}
          <span style="flex:{Math.max(1, e - s)}" title="{fmt.bytes(s)} to {fmt.bytes(e)}"><i class="c{i % 6}" class:paused={row.state === "paused" || row.state === "queued"} class:failed={row.state === "failed"} style="width:{e > s ? ((c - s) / (e - s)) * 100 : 100}%"></i></span>
        {/each}
      {:else}
        <span style="flex:1"><i style="width:{pct ?? (row.state === 'downloading' ? 100 : 0)}%" class:indet={pct == null && row.state === "downloading"} class:paused={row.state === "paused" || row.state === "queued"} class:failed={row.state === "failed"}></i></span>
      {/if}
    </div>

    {#if speeds.length > 1 && row.state !== "failed"}
      <div class="rate">
        <svg viewBox="0 0 100 40" preserveAspectRatio="none" role="img" aria-label="Speed over the last minute, at most {fmt.speed(peak)}">
          <polygon points="{from.toFixed(2)},40 {line} 100,40" /><polyline points={line} />
        </svg>
        <dl>
          <div class="first"><dt>Now</dt><dd>{row.state === "downloading" ? fmt.speed(now) : "—"}</dd></div>
          <div><dt>Average</dt><dd>{fmt.speed(average)}</dd></div>
          <div><dt>Fastest</dt><dd>{fmt.speed(peak)}</dd></div>
        </dl>
      </div>
    {/if}
    {#if file?.server && row.state === "downloading"}
      <div class="from"><span>{file.server.proxied ? "Proxy" : "Server"}</span><ServerFlag server={file.server} /></div>
    {/if}

    {#if row.state === "failed" && row.error}<div class="ebw"><ErrorBox row={row} onsay={(t) => (gone = t)} /></div>{/if}

    <div class="addr mono" title={row.url}>{row.url}</div>

    <div class="foot">
      {#if row.state === "done"}
        <button class="b" onclick={close}>Close</button>
        <span class="grow"></span>
        <button class="b" onclick={() => act(api.reveal(row!.id))}><Icon name="folder" size={15} />Open folder</button>
        <button class="b primary" onclick={() => act(api.open(row!.id).then(close))}><Icon name="open" size={15} />Open</button>
      {:else if confirmCancel}
        <span class="ask">Remove this download and delete what's downloaded?</span>
        <span class="grow"></span>
        <button class="b" onclick={() => (confirmCancel = false)}>Keep it</button>
        <button class="b danger" onclick={() => act(api.remove([row!.id], true).then(close))}>Remove</button>
      {:else}
        <button class="b" onclick={() => (confirmCancel = true)}>Cancel</button>
        <span class="grow"></span>
        <button class="b" onclick={close} title="Close this window; the download goes on">Hide</button>
        {#if row.state === "downloading" || row.state === "queued"}
          <button class="b primary" onclick={() => act(api.pause([row!.id]))}><Icon name="pause" size={15} />Pause</button>
        {:else}
          <button class="b primary" onclick={() => act(api.resume([row!.id]))}><Icon name={row.state === "failed" ? "retry" : "play"} size={15} />{row.state === "failed" ? "Retry" : "Resume"}</button>
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  :global(html, body) { overflow: hidden; }
  .pw { height: 100vh; display: flex; flex-direction: column; padding: 16px 20px 16px; background: var(--bg); color: var(--text); }
  .head { display: flex; align-items: center; gap: 12px; }
  .ficon { width: 42px; height: 42px; border-radius: 10px; border: 1px solid var(--line2); display: grid; place-items: center; color: var(--text-2); flex: none; background: var(--card); }
  .ficon.ok { color: var(--up); border-color: color-mix(in srgb, var(--up) 40%, transparent); }
  .what { min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .what b { font-size: 14.5px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .status { font-size: 13px; color: var(--muted); }
  .good { color: var(--up); }
  .bad { color: var(--down); }
  .big { display: flex; align-items: baseline; gap: 12px; margin: 16px 0 12px; font-variant-numeric: tabular-nums; }
  .pc { font-size: 40px; line-height: 1; font-weight: 600; letter-spacing: -0.01em; }
  .pc i { font-style: normal; font-size: 20px; font-weight: 500; color: var(--muted); margin-left: 2px; }
  .of { color: var(--text-2); font-size: 13px; white-space: nowrap; }
  dl { display: flex; gap: 20px; margin: 0; font-variant-numeric: tabular-nums; }
  .big dl { margin-left: auto; text-align: right; }
  dt { font-size: 12px; color: var(--muted); white-space: nowrap; }
  dd { margin: 2px 0 0; font-size: 14px; font-weight: 500; white-space: nowrap; }
  .bar { flex: none; display: flex; gap: 3px; height: 14px; }
  .bar span { min-width: 2px; border-radius: 4px; background: var(--track, var(--line2)); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--bar); transition: width 450ms linear; }
  /* A colour for each connection, from the accent through warm ones. */
  .bar .c1 { background: #a3d14a; }
  .bar .c2 { background: #e8c547; }
  .bar .c3 { background: #f0a63c; }
  .bar .c4 { background: #f2774f; }
  .bar .c5 { background: #f06292; }
  .bar i.paused { background: var(--muted); }
  .bar i.failed { background: var(--down); }
  .bar i.indet { opacity: 0.45; animation: pulse 1.2s ease-in-out infinite; }
  .mono { font-family: var(--mono); font-variant-numeric: tabular-nums; }
  .rate { display: flex; align-items: stretch; gap: 20px; margin-top: 16px; padding: 12px 16px; border-radius: 12px; background: var(--card); }
  .rate svg { flex: 1; min-width: 0; height: 104px; }
  .rate dl { flex-direction: column; justify-content: space-between; gap: 4px; min-width: 88px; text-align: right; }
  .rate .first dd { color: var(--lamp); }
  polygon { fill: var(--bar-soft); }
  polyline { fill: none; stroke: var(--bar); stroke-width: 2; vector-effect: non-scaling-stroke; }
  .from { display: flex; align-items: center; gap: 12px; margin-top: 12px; font-size: 13px; }
  .from > span { color: var(--muted); }
  .ebw { margin-top: 10px; }
  .addr { margin-top: 10px; font-size: 12px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; user-select: text; }
  .foot { margin-top: auto; padding-top: 14px; display: flex; gap: 8px; align-items: center; border-top: 1px solid var(--line); }
  .grow { flex: 1; }
  .ask { font-size: 13px; color: var(--text-2); }
  .b { height: 36px; padding: 0 16px; border-radius: 8px; border: 1px solid var(--line2); background: transparent; color: var(--text-2); font-size: 13px; display: inline-flex; align-items: center; gap: 7px; }
  .b:hover { border-color: var(--line3); color: var(--text); }
  .b.primary { background: var(--hero); color: var(--hero-text); border-color: var(--hero); font-weight: 500; }
  .b.primary:hover { color: var(--hero-text); filter: brightness(0.92); }
  .b.danger { color: var(--down); border-color: color-mix(in srgb, var(--down) 40%, transparent); }
  .gone { margin: auto; display: flex; flex-direction: column; align-items: center; gap: 10px; color: var(--text-2); text-align: center; }
  @keyframes pulse { 50% { opacity: 0.15; } }
</style>
