<script lang="ts">
  // The star beside a download window's folder: favourite folders and the ones used last, one
  // click to save there; the folder shown can be kept as a favourite.
  import Icon from "$lib/Icon.svelte";
  import { api, inTauri, type Settings } from "$lib/api";

  let { current, onpick }: { current: string; onpick: (dir: string) => void } = $props();

  let open = $state(false);
  let s = $state<Settings | null>(null);
  let at = $state({ top: 0, right: 0, maxH: 300 });
  let btn = $state<HTMLButtonElement | null>(null);
  let box = $state<HTMLElement | null>(null);

  const same = (a: string, b: string) => a.replace(/[\\/]+$/, "").toLowerCase() === b.replace(/[\\/]+$/, "").toLowerCase();
  const favs = $derived(s?.fav_dirs ?? []);
  const recent = $derived((s?.recent_dirs ?? []).filter((d) => !favs.some((f) => same(f, d))));
  const isFav = $derived(!!current.trim() && favs.some((f) => same(f, current)));

  async function toggle() {
    open = !open;
    if (!open) return;
    const r = btn!.getBoundingClientRect();
    at = { top: r.bottom + 6, right: window.innerWidth - r.right, maxH: Math.max(140, window.innerHeight - r.bottom - 16) };
    s = inTauri
      ? await api.settings().catch(() => null)
      : ({ fav_dirs: ["D:\\Downloads\\Movies", "E:\\Games"], recent_dirs: ["D:\\Downloads\\Video", "D:\\Downloads", "C:\\Users\\me\\Desktop"] } as Settings);
  }

  async function save(next: string[]) {
    if (!s) return;
    s = { ...s, fav_dirs: next };
    if (inTauri) s = await api.saveSettings(s).catch(() => s);
  }

  function pick(d: string) {
    onpick(d);
    open = false;
  }

  const name = (d: string) => d.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || d;
</script>

<svelte:window onpointerdown={(e) => open && box && !box.contains(e.target as Node) && !btn?.contains(e.target as Node) && (open = false)}
  onkeydown={(e) => e.key === "Escape" && open && (open = false, e.stopPropagation())} />

<button class="ib" class:on={isFav} bind:this={btn} onclick={toggle} title="Favourite and recent folders" aria-label="Favourite and recent folders" aria-expanded={open}>
  <Icon name="star" size={14} />
</button>

{#if open}
  <div class="fm" bind:this={box} role="menu" style="top:{at.top}px; right:{at.right}px; max-height:{at.maxH}px">
    {#if current.trim()}
      <button class="add" role="menuitem" onclick={() => save(isFav ? favs.filter((f) => !same(f, current)) : [...favs, current.trim()])}>
        <Icon name="star" size={13} />{isFav ? "Remove this folder from favourites" : "Add this folder to favourites"}
      </button>
    {/if}
    {#if favs.length}
      <div class="hd">Favourites</div>
      {#each favs as d (d)}
        <div class="row">
          <button class="go" role="menuitem" onclick={() => pick(d)} title={d}><b>{name(d)}</b><span>{d}</span></button>
          <button class="x" onclick={() => save(favs.filter((f) => f !== d))} aria-label="Remove {d} from favourites" title="Remove from favourites"><Icon name="close" size={11} /></button>
        </div>
      {/each}
    {/if}
    {#if recent.length}
      <div class="hd">Recent</div>
      {#each recent as d (d)}
        <div class="row"><button class="go" role="menuitem" onclick={() => pick(d)} title={d}><b>{name(d)}</b><span>{d}</span></button></div>
      {/each}
    {/if}
    {#if !favs.length && !recent.length}
      <p class="none">Folders you save in show up here.</p>
    {/if}
  </div>
{/if}

<style>
  .ib { width: 28px; height: 26px; border: 0; border-radius: 6px; background: transparent; color: var(--text-2); display: grid; place-items: center; flex: none; }
  .ib:hover { background: var(--card-hover); color: var(--text); }
  .ib.on { color: var(--lamp); }
  .fm { position: fixed; z-index: 50; width: min(360px, calc(100vw - 24px)); overflow: auto; padding: 6px; border-radius: 12px; background: var(--card); border: 1px solid var(--line2); box-shadow: 0 16px 44px rgba(0, 0, 0, 0.45); animation: udm-rise-in var(--t-enter) var(--ease-enter) both; }
  .add { width: 100%; display: flex; align-items: center; gap: 8px; padding: 8px 10px; border: 0; border-radius: 8px; background: transparent; color: var(--lamp); font-size: 12.5px; text-align: left; }
  .add:hover { background: var(--card-hover); }
  .hd { padding: 8px 10px 4px; color: var(--muted); font-size: 11px; letter-spacing: 0.03em; }
  .row { display: flex; align-items: center; border-radius: 8px; }
  .row:hover { background: var(--card-hover); }
  .go { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 6px 10px; border: 0; background: transparent; text-align: left; }
  .go b { font-size: 12.5px; font-weight: 500; color: var(--text); }
  .go span { max-width: 100%; font: 11px var(--mono); color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .x { width: 24px; height: 24px; margin-right: 4px; border: 0; border-radius: 6px; background: transparent; color: var(--muted); display: grid; place-items: center; }
  .x:hover { color: var(--text); background: var(--line); }
  .none { margin: 12px; color: var(--muted); font-size: 12px; }
</style>
