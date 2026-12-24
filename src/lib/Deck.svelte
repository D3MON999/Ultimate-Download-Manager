<script lang="ts">
  // The bar along the bottom of the main window: the chosen download and what to do with it, or
  // several, or (nothing chosen) the speed of the last two minutes; the total speed at its end.
  import Icon from "$lib/Icon.svelte";
  import SpeedPill from "$lib/SpeedPill.svelte";
  import { api, type Row, type Settings } from "$lib/api";
  import type { IconName } from "$lib/icons";
  import * as fmt from "$lib/format";

  let { all, picked, open, prefs, pausable, run, ontoggledetails, onremove, onsave }: {
    all: Row[];
    picked: Row[];
    /// Its details are shown.
    open: boolean;
    prefs: Settings | null;
    pausable: (r: Row) => boolean;
    run: (p: Promise<unknown>) => void;
    ontoggledetails: () => void;
    onremove: (ids: number[]) => void;
    onsave: (next: Settings) => Promise<void>;
  } = $props();

  const r = $derived(picked.length === 1 ? picked[0] : null);
  const ids = $derived(picked.map((x) => x.id));
  const coming = $derived(all.filter((x) => x.state === "downloading"));
  const queued = $derived(all.filter((x) => x.state === "queued").length);
  const total = $derived(coming.reduce((a, x) => a + x.speed, 0));
  const pct = $derived(r ? (r.state === "done" ? 100 : fmt.percent(r.done, r.size)) : null);

  const main = $derived.by((): { icon: IconName; label: string; go: (id: number) => Promise<unknown> } => {
    if (!r) return { icon: "play", label: "", go: async () => {} };
    if (r.state === "done") return r.missing ? { icon: "retry", label: "Download again", go: (id) => api.redownload([id]) } : { icon: "open", label: "Open", go: api.open };
    if (r.state === "downloading" || r.state === "queued") return { icon: "pause", label: "Pause", go: (id) => api.pause([id]) };
    return r.state === "failed" ? { icon: "retry", label: "Retry", go: (id) => api.resume([id]) } : { icon: "play", label: "Resume", go: (id) => api.resume([id]) };
  });
  const amount = $derived(!r ? "" : r.state === "done" || !r.done ? (r.size ? fmt.bytes(r.size) : "") : r.size ? `${fmt.bytes(r.done)} of ${fmt.bytes(r.size)}` : fmt.bytes(r.done));
  const peers = $derived(!r ? "" : `${r.conns} ${r.kind === "torrent" ? (r.conns === 1 ? "peer" : "peers") : r.conns === 1 ? "connection" : "connections"}`);
  const standing = $derived.by(() => {
    if (!r) return "";
    switch (r.state) {
      case "downloading": return `${r.eta != null ? `${fmt.eta(r.eta)} left` : "Working out the time left"}, ${peers}`;
      case "queued": return "Queued";
      case "paused": return "Paused";
      case "failed": return "Stopped by a problem";
      default: return r.missing ? "The file was moved or deleted" : `Finished ${fmt.when(r.finished_at)}`;
    }
  });

  // The last two minutes of total speed, one sample a second.
  let samples = $state<number[]>([]);
  $effect(() => {
    const timer = setInterval(() => (samples = [...samples.slice(-119), total]), 1000);
    return () => clearInterval(timer);
  });
  const peak = $derived(Math.max(1, ...samples));
  const graph = $derived(samples.map((v, i) => `${((i / 119) * 100).toFixed(2)},${(39 - (v / peak) * 37).toFixed(2)}`).join(" "));
</script>

<footer class="deck" aria-label="The chosen download">
  {#if r}
    <button class="round" onclick={() => run(main.go(r.id))} title={main.label} aria-label={main.label}><Icon name={main.icon} size={20} /></button>
    <div class="now">
      <div class="top"><b title={r.display}>{r.display}</b><span>{amount}</span>{#if r.state === "downloading"}<span>{fmt.speed(r.speed)}</span>{/if}</div>
      <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct ?? undefined} aria-label="Progress">
        <i class:bad={r.state === "failed"} class:indet={pct == null && r.state === "downloading"} style="width:{pct ?? (r.state === 'downloading' ? 100 : 0)}%"></i>
      </div>
      <div class="sub" title={r.dir}>{standing}, saves to {r.dir}</div>
    </div>
    <div class="acts">
      {#if r.state === "failed" && pausable(r)}<button onclick={() => run(api.pause([r.id]))} title="Stop trying again by itself"><Icon name="pause" size={18} /><span>Stop retrying</span></button>{/if}
      {#if r.state !== "done" && r.done > 0 && (r.category === "video" || r.category === "music" || r.kind === "torrent")}
        <button onclick={() => run(api.preview(r.id))} title="Watch what has arrived so far" aria-label="Watch what has arrived so far"><Icon name="eye" size={18} /></button>
      {/if}
      <button class:on={open} aria-pressed={open} onclick={ontoggledetails} title="Details" aria-label="Details"><Icon name="layers" size={18} /><span>Details</span></button>
      <button onclick={() => run(api.reveal(r.id))} title="Show in folder" aria-label="Show in folder"><Icon name="folder" size={18} /><span>Show in folder</span></button>
      <button onclick={() => onremove([r.id])} title="Remove" aria-label="Remove"><Icon name="trash" size={18} /><span>Remove</span></button>
    </div>
  {:else if picked.length > 1}
    <div class="now"><div class="top"><b>{picked.length} downloads selected</b></div><div class="sub">{fmt.bytes(picked.reduce((a, x) => a + (x.size ?? 0), 0))} in all</div></div>
    <div class="acts keep">
      <button onclick={() => run(api.resume(picked.filter((x) => x.state === "paused" || x.state === "failed").map((x) => x.id)))}><Icon name="play" size={18} /><span>Resume</span></button>
      <button onclick={() => run(api.pause(picked.filter(pausable).map((x) => x.id)))}><Icon name="pause" size={18} /><span>Pause</span></button>
      <button onclick={() => run(api.moveInQueue(ids, true))}><Icon name="queue" size={18} /><span>To the top</span></button>
      <button onclick={() => onremove(ids)}><Icon name="trash" size={18} /><span>Remove</span></button>
    </div>
  {:else}
    <div class="now idle">
      <span class="sub">{all.length ? "Choose a download to pause it, find its file or see its details" : "Nothing downloading yet"}</span>
      {#if peak > 1 && samples.length > 1}
        <svg viewBox="0 0 100 40" preserveAspectRatio="none" role="img" aria-label="Speed over the last 2 minutes, at most {fmt.speed(peak)}"><polyline points={graph} /></svg>
        <span class="sub">Last 2 minutes, at most {fmt.speed(peak)}</span>
      {/if}
    </div>
  {/if}
  <div class="total">
    <SpeedPill speed={total} {prefs} {onsave} />
    <span class="sub">{coming.length} downloading{queued ? `, ${queued} queued` : ""}</span>
  </div>
</footer>

<style>
  .deck { grid-column: 1 / -1; display: flex; align-items: center; gap: 20px; min-height: 92px; padding: 12px 24px; background: var(--deck); }
  .round { width: 48px; height: 48px; flex: none; display: grid; place-items: center; padding: 0; border: 0; border-radius: 50%; background: var(--hero); color: var(--hero-text); }
  .round:hover { filter: brightness(0.92); }
  .round:active { transform: scale(0.97); }
  .now { flex: 1; min-width: 0; }
  .top { display: flex; gap: 16px; margin-bottom: 8px; white-space: nowrap; }
  .top b { flex: 1; min-width: 0; font-weight: 500; overflow: hidden; text-overflow: ellipsis; }
  .bar { height: 6px; margin-bottom: 6px; border-radius: 3px; background: var(--track); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: 3px; background: var(--bar); transition: width 1s linear; }
  .bar i.bad { background: var(--down); }
  .bar i.indet { opacity: 0.45; animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.15; } }
  .sub { color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; line-height: 20px; }
  .idle { display: flex; align-items: center; gap: 20px; }
  .idle .sub:first-child { flex: 1; min-width: 0; }
  svg { flex: 0 1 280px; min-width: 80px; height: 40px; }
  polyline { fill: none; stroke: var(--bar); stroke-width: 2; vector-effect: non-scaling-stroke; }
  .acts { display: flex; gap: 4px; flex: none; }
  .acts button { height: 40px; min-width: 40px; padding: 0 12px; border: 0; border-radius: 8px; background: transparent; display: inline-flex; align-items: center; justify-content: center; gap: 8px; font-weight: 500; white-space: nowrap; }
  .acts button:hover, .acts button.on { background: var(--sel); }
  .total { flex: none; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; padding-left: 20px; border-left: 1px solid var(--line2); }
  @media (max-width: 1240px) { .acts:not(.keep) button span, .idle .sub:last-child { display: none; } }
</style>
