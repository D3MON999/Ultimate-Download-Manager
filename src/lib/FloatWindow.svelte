<script lang="ts">
  // The floating window: a bubble on top of other windows with how fast downloads come in and how
  // many. Drag it anywhere (it stays where it was left); the arrow opens what is downloading, to
  // pause or resume; links dropped on it are added.
  import Icon from "$lib/Icon.svelte";
  import Logo from "$lib/Logo.svelte";
  import { api, inTauri, onChanged, onProgress, type Row, type Tick } from "$lib/api";
  import * as fmt from "$lib/format";
  import { applyTheme } from "$lib/theme/apply";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { LogicalPosition, LogicalSize, PhysicalPosition } from "@tauri-apps/api/dpi";
  import { onMount } from "svelte";

  const W = 236, H = 52, OPEN_W = 320, OPEN_H = 380;
  const KEY = "udm.float.position";

  let rows = $state<Row[]>([]);
  let open = $state(false);
  let dropping = $state(false);
  let note = $state("");
  /// Where the bubble was before its list opened upwards (put back when it closes).
  let shifted: { x: number; y: number } | null = null;

  const live = $derived(rows.filter((r) => r.state === "downloading" || r.state === "queued" || r.state === "paused"));
  const speed = $derived(rows.reduce((a, r) => a + (r.state === "downloading" ? r.speed : 0), 0));
  const busy = $derived(rows.filter((r) => r.state === "downloading").length);
  const total = $derived.by(() => {
    const with_size = rows.filter((r) => r.state === "downloading" && r.size);
    const size = with_size.reduce((a, r) => a + (r.size ?? 0), 0);
    return size ? (with_size.reduce((a, r) => a + r.done, 0) / size) * 100 : null;
  });

  async function load() {
    if (!inTauri) {
      rows = demo();
      return;
    }
    rows = await api.list().catch(() => rows);
  }

  function ticks(ts: Tick[]) {
    const by = new Map(ts.map((t) => [t.id, t]));
    rows = rows.map((r) => {
      const t = by.get(r.id);
      return t ? { ...r, done: t.done, size: t.size ?? r.size, speed: t.speed, eta: t.eta } : r;
    });
  }

  async function toggle() {
    open = !open;
    if (!inTauri) return;
    const w = getCurrentWindow();
    if (open) {
      // Room for the list: opened upwards when the bubble sits low on the screen.
      const x = window.screenX, y = window.screenY;
      if (y + OPEN_H > screen.availHeight) {
        shifted = { x, y };
        await w.setPosition(new LogicalPosition(Math.min(x, screen.availWidth - OPEN_W), Math.max(0, y + H - OPEN_H)));
      }
      await w.setSize(new LogicalSize(OPEN_W, OPEN_H));
    } else {
      await w.setSize(new LogicalSize(W, H));
      if (shifted) await w.setPosition(new LogicalPosition(shifted.x, shifted.y));
      shifted = null;
    }
  }

  async function act(r: Row) {
    try {
      await (r.state === "paused" ? api.resume([r.id]) : api.pause([r.id]));
    } finally {
      load();
    }
  }

  async function onDrop(e: DragEvent) {
    e.preventDefault();
    dropping = false;
    const text = e.dataTransfer?.getData("text/uri-list") || e.dataTransfer?.getData("text/plain") || "";
    const links = text.split(/\s+/).filter((l) => /^(https?|ftps?|magnet):/i.test(l));
    if (!links.length) return flash("Drop a link here");
    if (!inTauri) return flash(`${links.length} added`);
    let added = 0;
    for (const l of links) {
      if (l.toLowerCase().startsWith("magnet:")) await api.openMain(l);
      else if (await api.add(l, null, null, true).then(() => true, () => false)) added += 1;
    }
    if (added) flash(added === 1 ? "Added" : `${added} added`);
  }

  function flash(text: string) {
    note = text;
    setTimeout(() => (note = ""), 1800);
  }

  onMount(() => {
    document.documentElement.classList.add("float");
    load();
    if (!inTauri) return;
    api.settings().then((s) => applyTheme(s.theme, s.accent));
    const w = getCurrentWindow();
    // Back where the person left it, when that is still on a screen.
    try {
      const at = JSON.parse(localStorage.getItem(KEY) || "null");
      if (at && at.x > -50 && at.y > -50 && at.x < screen.width * 4 && at.y < screen.height * 4) w.setPosition(new PhysicalPosition(at.x, at.y));
    } catch {
      // A first start: the corner the app chose.
    }
    const offs = [onChanged(load), onProgress(ticks), w.onMoved(({ payload }) => {
      if (!open) {
        try {
          localStorage.setItem(KEY, JSON.stringify({ x: payload.x, y: payload.y }));
        } catch {
          // Not kept: the corner next time.
        }
      }
    })];
    const timer = setInterval(load, 5000);
    return () => {
      clearInterval(timer);
      offs.forEach((p) => p.then((f) => f()));
    };
  });

  function demo(): Row[] {
    const base = { url: "", name: null, dir: "", file: null, error: null, referer: null, created_at: 0, finished_at: null, kind: "file", eta: 60, conns: 8 };
    return [
      { ...base, id: 1, display: "ubuntu-24.04.1-desktop-amd64.iso", size: 6_000_000_000, done: 2_340_000_000, state: "downloading", category: "programs", speed: 17_500_000 },
      { ...base, id: 2, display: "Big Buck Bunny (1080p).mp4", size: 700_000_000, done: 497_000_000, state: "downloading", category: "video", speed: 5_900_000 },
      { ...base, id: 3, display: "Annual report 2025.pdf", size: 13_600_000, done: 0, state: "queued", category: "docs", speed: 0 },
      { ...base, id: 4, display: "photos-backup.part1.rar", size: 2_000_000_000, done: 765_000_000, state: "paused", category: "archives", speed: 0 },
    ] as Row[];
  }
</script>

<div class="fw" class:open class:dropping role="application" aria-label="Ultimate Download Manager"
  ondragover={(e) => { e.preventDefault(); dropping = true; }}
  ondragleave={() => (dropping = false)}
  ondrop={onDrop}>
  <div class="bubble">
    <div class="grip" data-tauri-drag-region title="Drag to move">
      <span class="logo" data-tauri-drag-region><Logo size={22} /></span>
      <div class="nums" data-tauri-drag-region>
        <b class="mono" data-tauri-drag-region>{note || `↓ ${fmt.speed(speed)}`}</b>
        <span data-tauri-drag-region>{busy ? `${busy} downloading` : live.length ? `${live.length} waiting` : "Nothing downloading"}</span>
      </div>
    </div>
    <button class="ib" onclick={toggle} title={open ? "Hide the list" : "Show what is downloading"} aria-label={open ? "Hide the list" : "Show what is downloading"} aria-expanded={open}>
      <svg viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={open ? "M3 7.5 6 4.5l3 3" : "M3 4.5 6 7.5l3-3"} /></svg>
    </button>
    {#if total != null}<i class="total" style="width:{total}%"></i>{/if}
  </div>

  {#if open}
    <div class="panel">
      <div class="phead">
        <span>{live.length ? `${live.length} in progress` : "Nothing in progress"}</span>
        <button class="link" onclick={() => inTauri && api.openMain()}>Open the app</button>
      </div>
      <div class="items">
        {#each live.slice(0, 20) as r (r.id)}
          {@const pct = fmt.percent(r.done, r.size)}
          <div class="it {r.state}">
            <div class="line">
              <span class="nm" title={r.display}>{r.display}</span>
              <button class="mini" onclick={() => act(r)} title={r.state === "paused" ? "Resume" : "Pause"} aria-label="{r.state === 'paused' ? 'Resume' : 'Pause'} {r.display}">
                <Icon name={r.state === "paused" ? "play" : "pause"} size={12} />
              </button>
            </div>
            <span class="bar"><i style="width:{pct ?? 0}%"></i></span>
            <span class="meta mono">{pct != null ? `${Math.floor(pct)}%` : ""}{r.state === "downloading" ? ` · ${fmt.speed(r.speed)}` : r.state === "queued" ? " · waiting" : " · paused"}</span>
          </div>
        {:else}
          <p class="empty">Drop a link here to download it.</p>
        {/each}
      </div>
      <div class="pfoot">Drop links here to add them</div>
    </div>
  {/if}
</div>

<style>
  :global(html.float), :global(html.float body) { background: transparent !important; overflow: hidden; }
  .fw { height: 100vh; display: flex; flex-direction: column; gap: 6px; padding: 2px; color: var(--text); font-size: 12px; }
  .bubble { position: relative; flex: none; height: 48px; display: flex; align-items: center; gap: 6px; padding: 0 6px 0 8px; border-radius: 14px; background: var(--card); border: 1px solid var(--line2); overflow: hidden; animation: udm-rise-in var(--t-enter) var(--ease-enter) both; }
  .fw.dropping .bubble { border-color: var(--lamp); box-shadow: inset 0 0 0 1px var(--lamp); }
  .grip { flex: 1; min-width: 0; height: 100%; display: flex; align-items: center; gap: 10px; cursor: grab; }
  .logo { display: grid; place-items: center; flex: none; }
  .nums { min-width: 0; display: flex; flex-direction: column; line-height: 1.25; }
  .nums b { font-size: 13px; font-weight: 600; color: var(--text); white-space: nowrap; }
  .nums span { color: var(--muted); font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .mono { font-family: var(--mono); font-variant-numeric: tabular-nums; }
  .ib { width: 28px; height: 28px; flex: none; border: 0; border-radius: 8px; background: transparent; color: var(--text-2); display: grid; place-items: center; }
  .ib:hover { background: var(--card-hover); color: var(--text); }
  .total { position: absolute; left: 0; bottom: 0; height: 2px; background: var(--bar); transition: width 450ms linear; }
  .panel { flex: 1; min-height: 0; display: flex; flex-direction: column; border-radius: 14px; background: var(--card); border: 1px solid var(--line2); overflow: hidden; animation: udm-rise-in var(--t-enter) var(--ease-enter) both; }
  .phead { display: flex; align-items: center; justify-content: space-between; padding: 10px 12px; border-bottom: 1px solid var(--line); color: var(--text-2); }
  .link { border: 0; background: none; color: var(--lamp); font-size: 12px; padding: 0; }
  .items { flex: 1; overflow: auto; padding: 6px; display: flex; flex-direction: column; gap: 2px; }
  .it { padding: 8px; border-radius: 10px; display: flex; flex-direction: column; gap: 5px; }
  .it:hover { background: var(--card-hover); }
  .line { display: flex; align-items: center; gap: 8px; }
  .nm { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text); font-size: 12.5px; }
  .mini { width: 22px; height: 22px; border-radius: 6px; border: 1px solid var(--line2); background: transparent; color: var(--text-2); display: grid; place-items: center; flex: none; }
  .mini:hover { color: var(--text); border-color: var(--line3); }
  .bar { height: 4px; border-radius: 2px; background: var(--line2); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--st-active); border-radius: 2px; transition: width 450ms linear; }
  .it.queued .bar i { background: var(--st-wait); }
  .it.paused .bar i { background: var(--st-paused); }
  .meta { color: var(--muted); font-size: 11px; }
  .empty { margin: 30px 12px; text-align: center; color: var(--muted); }
  .pfoot { padding: 8px 12px; border-top: 1px dashed var(--line2); color: var(--muted); text-align: center; font-size: 11px; }
</style>
