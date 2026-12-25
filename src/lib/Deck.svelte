<script lang="ts">
  // The bar along the bottom of the main window: the chosen download and what to do with it, or
  // several, or (nothing chosen) the speed of the last two minutes; the total speed at its end.
  import Icon from "$lib/Icon.svelte";
  import SpeedPill from "$lib/SpeedPill.svelte";
  import { api, inTauri, type AllDone, type Row, type Settings } from "$lib/api";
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

  // What happens, this one time, when everything has finished, with a countdown to call it off.
  const ENDS: [AllDone["what"], string, string][] = [["", "Nothing", ""], ["exit", "Close the app", "The app closes"], ["sleep", "Sleep", "The computer goes to sleep"], ["hibernate", "Hibernate", "The computer hibernates"], ["shutdown", "Shut down", "The computer shuts down"]];
  let end = $state<AllDone>({ what: "", left: null });
  let endOpen = $state(false);
  let endBox = $state<HTMLElement | null>(null);
  async function choose(what: AllDone["what"]) {
    end = { what, left: null };
    if (inTauri) run(api.whenAllDone(what).then((v) => (end = v)));
  }
  $effect(() => {
    if (!inTauri) return;
    const look = () => api.whenAllDone().then((v) => (end = v)).catch(() => {});
    look();
    const timer = setInterval(() => { if (end.what) look(); }, 1000);
    return () => clearInterval(timer);
  });
  const ending = $derived(ENDS.find((e) => e[0] === end.what)!);

  const peak = $derived(Math.max(1, ...samples));
  const graph = $derived(samples.map((v, i) => `${((i / 119) * 100).toFixed(2)},${(39 - (v / peak) * 37).toFixed(2)}`).join(" "));
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") endOpen = false; }} onpointerdown={(e) => { if (endOpen && endBox && !endBox.contains(e.target as Node)) endOpen = false; }} />

<footer class="deck" aria-label="The chosen download">
  {#if end.left != null}
    <div class="now" role="alert"><div class="top"><b>Everything has finished</b></div><div class="sub">{ending[2]} in {end.left} s</div></div>
    <div class="acts keep"><button class="stop" onclick={() => choose("")}>Don't</button></div>
  {:else if r}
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
    <div class="end" bind:this={endBox}>
      <button class="sub" class:set={end.what} aria-expanded={endOpen} onclick={() => (endOpen = !endOpen)} title="Downloads at once, and what happens when everything has finished">{end.what ? `Then: ${ending[1].toLowerCase()}` : coming.length || queued ? `${coming.length} downloading${queued ? `, ${queued} queued` : ""}` : "When finished"}<Icon name="chevron" size={13} /></button>
      {#if endOpen}
        <div class="pop" role="dialog" aria-label="When everything has finished">
          <b>When everything has finished</b>
          <div class="ends" role="radiogroup" aria-label="When everything has finished">
            {#each ENDS as [what, name] (what)}<button class="opt" role="radio" aria-checked={end.what === what} class:on={end.what === what} onclick={() => choose(what)}>{name}</button>{/each}
          </div>
          <p>Just this once. You get 30 seconds to stop it</p>
          {#if prefs}
            <div class="many"><span>Downloads at once</span>
              <button class="opt" aria-label="Fewer" disabled={prefs.max_parallel <= 1} onclick={() => onsave({ ...prefs!, max_parallel: prefs!.max_parallel - 1 })}>−</button>
              <b>{prefs.max_parallel}</b>
              <button class="opt" aria-label="More" disabled={prefs.max_parallel >= 16} onclick={() => onsave({ ...prefs!, max_parallel: prefs!.max_parallel + 1 })}>+</button>
            </div>
          {/if}
        </div>
      {/if}
    </div>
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
  .end { position: relative; }
  .end > button { display: inline-flex; align-items: center; gap: 4px; min-height: 28px; padding: 0 0 0 8px; border: 0; background: transparent; font: inherit; }
  .end > button:hover, .end > button.set { color: var(--text); }
  .pop { position: absolute; bottom: calc(100% + 12px); right: 0; width: 300px; padding: 16px; border-radius: 14px; background: var(--card); border: 1px solid var(--line2); box-shadow: 0 18px 50px rgba(0, 0, 0, 0.45); display: flex; flex-direction: column; gap: 12px; z-index: 30; }
  .pop b { font-size: 13px; font-weight: 500; }
  .pop p { margin: 0; font-size: 12px; color: var(--muted); }
  .ends { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .opt { min-width: 36px; height: 34px; border-radius: 8px; border: 1px solid var(--line2); background: transparent; color: var(--text-2); font-size: 13px; }
  .opt:hover:not(:disabled) { border-color: var(--line3); color: var(--text); }
  .opt.on { border-color: var(--lamp); color: var(--text); background: var(--bar-soft); }
  .opt:disabled { opacity: 0.45; }
  .many { display: flex; align-items: center; gap: 8px; padding-top: 12px; border-top: 1px solid var(--line); font-size: 13px; }
  .many span { flex: 1; }
  .many b { min-width: 20px; text-align: center; font-variant-numeric: tabular-nums; }
  .acts .stop { background: var(--hero); color: var(--hero-text); padding: 0 20px; }
  .acts .stop:hover { background: var(--hero); filter: brightness(0.92); }
  @media (max-width: 1240px) { .acts:not(.keep) button span, .idle .sub:last-child { display: none; } }
</style>
