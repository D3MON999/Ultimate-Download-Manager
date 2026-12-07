<script lang="ts">
  // The status bar's speed: how fast everything comes in now, a lock when a speed limit is on,
  // a clock while the slower hours are in force. A click opens the limit, to change at once.
  import Icon from "$lib/Icon.svelte";
  import * as fmt from "$lib/format";
  import type { Settings } from "$lib/api";

  let { speed, prefs, onsave }: { speed: number; prefs: Settings | null; onsave: (next: Settings) => Promise<void> } = $props();

  let open = $state(false);
  let custom = $state("");
  let box = $state<HTMLElement | null>(null);

  const PRESETS: [string, number][] = [["No limit", 0], ["512 KB/s", 512], ["1 MB/s", 1024], ["2 MB/s", 2048], ["5 MB/s", 5120], ["10 MB/s", 10240]];
  const limit = $derived(prefs?.global_limit_kib ?? 0);

  /// "HH:MM" as minutes, or null.
  const minutes = (t: string) => {
    const m = /^(\d{1,2}):(\d{2})$/.exec(t || "");
    return m ? Number(m[1]) * 60 + Number(m[2]) : null;
  };
  // Inside the slower hours now (they may run past midnight).
  let now = $state(new Date());
  $effect(() => {
    const t = setInterval(() => (now = new Date()), 30_000);
    return () => clearInterval(t);
  });
  const slowNow = $derived.by(() => {
    if (!prefs?.slow_enabled) return false;
    const a = minutes(prefs.slow_from), b = minutes(prefs.slow_to);
    if (a == null || b == null || a === b) return false;
    const m = now.getHours() * 60 + now.getMinutes();
    return a < b ? m >= a && m < b : m >= a || m < b;
  });

  const kib = (k: number) => (k >= 1024 ? `${+(k / 1024).toFixed(1)} MB/s` : `${k} KB/s`);

  async function set(next: Partial<Settings>) {
    if (!prefs) return;
    await onsave({ ...prefs, ...next });
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && open) open = false;
  }
  function onDoc(e: PointerEvent) {
    if (open && box && !box.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onkeydown={onKey} onpointerdown={onDoc} />

<div class="sp" bind:this={box}>
  <button class="pill" class:limited={limit > 0 || slowNow} class:idle={speed === 0} onclick={() => (open = !open)} aria-expanded={open}
    title={limit > 0 ? `Speed limit ${kib(limit)}` : slowNow ? `Slower hours: ${kib(prefs?.slow_limit_kib ?? 0)}` : "Speed limit: none (click to set)"}>
    <span class="arrow" aria-hidden="true">↓</span>
    <span class="mono">{fmt.speed(speed)}</span>
    <span class="lim" aria-hidden="true">
      {#if slowNow}<Icon name="clock" size={11} />{kib(prefs?.slow_limit_kib ?? 0)}
      {:else if limit > 0}<Icon name="lock" size={10} />{kib(limit)}
      {:else}∞{/if}
    </span>
  </button>
  {#if open && prefs}
    <div class="pop" role="dialog" aria-label="Speed limit">
      <b>Speed limit for all downloads</b>
      <div class="opts">
        {#each PRESETS as [label, k] (k)}
          <button class="opt" class:on={limit === k} onclick={() => set({ global_limit_kib: k })}>{label}</button>
        {/each}
      </div>
      <div class="custom">
        <input type="number" min="1" placeholder="Other, KB/s" bind:value={custom} aria-label="Another limit in KB/s"
          onkeydown={(e) => { if (e.key === "Enter" && Number(custom) > 0) set({ global_limit_kib: Math.round(Number(custom)) }); }} />
        <button class="opt" disabled={!(Number(custom) > 0)} onclick={() => set({ global_limit_kib: Math.round(Number(custom)) })}>Set</button>
      </div>
      <label class="check">
        <input type="checkbox" checked={prefs.slow_enabled} onchange={(e) => set({ slow_enabled: e.currentTarget.checked })} />
        Slower from {prefs.slow_from} to {prefs.slow_to} ({kib(prefs.slow_limit_kib)})
      </label>
      {#if slowNow}<p class="now">The slower hours are on now.</p>{/if}
    </div>
  {/if}
</div>

<style>
  .sp { position: relative; display: inline-flex; }
  .pill { display: inline-flex; align-items: center; gap: 8px; height: 22px; padding: 0 4px 0 10px; border-radius: 999px; border: 1px solid var(--line2); background: var(--surface-high, var(--card)); color: var(--text); font-size: 11.5px; transition: border-color var(--t-fast) var(--ease), background var(--t-fast) var(--ease); }
  .pill:hover { border-color: var(--line3); }
  .pill.idle { color: var(--text-2); }
  .arrow { color: var(--lamp); font-weight: 600; }
  .mono { font-family: var(--mono); font-variant-numeric: tabular-nums; }
  .lim { display: inline-flex; align-items: center; gap: 4px; height: 16px; padding: 0 7px; border-radius: 999px; background: var(--line); color: var(--muted); font: 11px var(--mono); }
  .pill.limited .lim { background: var(--bar-soft); color: var(--lamp); }
  .pop { position: absolute; bottom: calc(100% + 8px); right: 0; width: 290px; padding: 14px; border-radius: 14px; background: var(--card); border: 1px solid var(--line2); box-shadow: 0 18px 50px rgba(0, 0, 0, 0.45); display: flex; flex-direction: column; gap: 10px; z-index: 30; white-space: normal; animation: udm-rise-in var(--t-enter) var(--ease-enter) both; transform-origin: bottom right; }
  .pop b { font-size: 13px; font-weight: 500; color: var(--text); }
  .opts { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .opt { height: 30px; border-radius: 8px; border: 1px solid var(--line2); background: transparent; color: var(--text-2); font-size: 12px; }
  .opt:hover:not(:disabled) { border-color: var(--line3); color: var(--text); }
  .opt.on { border-color: var(--lamp); color: var(--text); background: var(--bar-soft); }
  .opt:disabled { opacity: 0.45; }
  .custom { display: flex; gap: 6px; }
  .custom input { flex: 1; min-width: 0; height: 30px; padding: 0 10px; border-radius: 8px; border: 1px solid var(--line2); background: var(--field); color: var(--text); font: 12px var(--mono); outline: none; }
  .custom input:focus { border-color: var(--text-2); }
  .custom .opt { padding: 0 14px; }
  .check { display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--text-2); }
  .check input { accent-color: var(--lamp); margin: 0; }
  .now { margin: 0; font-size: 11.5px; color: var(--lamp); }
</style>
