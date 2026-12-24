<script module lang="ts">
  import type { Row as R } from "$lib/api";

  /// The shelf's three groups, in the order they are shown (the arrow keys and Shift follow it).
  export const groups = (rows: R[]) => ({
    big: rows.filter((r) => r.state === "downloading"),
    wait: rows.filter((r) => r.state !== "downloading" && r.state !== "done"),
    done: rows.filter((r) => r.state === "done"),
  });
</script>

<script lang="ts">
  // The main window's shelf: a cover for each download, large while it arrives.
  import Cover from "$lib/Cover.svelte";
  import Icon from "$lib/Icon.svelte";
  import { friendly } from "$lib/errors";
  import type { Row } from "$lib/api";
  import * as fmt from "$lib/format";
  import { fresh } from "$lib/fresh";

  let { rows, selected, onselect, oncontext, onopen, ondragout, onclear, needsCheck, needsYou }: {
    rows: Row[];
    selected: Set<number>;
    onselect: (r: Row, e: MouseEvent) => void;
    oncontext: (r: Row, e: MouseEvent) => void;
    onopen: (r: Row) => void;
    ondragout: (r: Row, e: DragEvent) => void;
    onclear: () => void;
    needsCheck: (r: Row) => boolean;
    needsYou: (r: Row) => boolean;
  } = $props();

  const g = $derived(groups(rows));

  function line(r: Row): string {
    const pct = fmt.percent(r.done, r.size);
    const at = pct != null ? `${Math.floor(pct)}%` : fmt.bytes(r.done);
    switch (r.state) {
      case "downloading":
        return `${at}, ${r.eta != null ? `${fmt.eta(r.eta)} left` : fmt.speed(r.speed)}`;
      case "queued":
        return r.done ? `Queued at ${at}` : r.size ? `Queued, ${fmt.bytes(r.size)}` : "Queued";
      case "paused":
        return r.done ? `Paused at ${at}` : "Paused";
      case "failed":
        return needsYou(r) ? "Needs you" : needsCheck(r) ? "Site check needed" : friendly(r.error).title;
      default:
        return r.missing ? "File missing" : `${fmt.bytes(r.size)}, ${fmt.when(r.finished_at)}`;
    }
  }
</script>

{#snippet card(r: Row, height: number)}
  <div
    id="row-{r.id}"
    class="card"
    class:fresh={fresh(r.id)}
    style="contain-intrinsic-size: auto {height + 60}px"
    role="option"
    aria-selected={selected.has(r.id)}
    tabindex="-1"
    onclick={(e) => onselect(r, e)}
    oncontextmenu={(e) => oncontext(r, e)}
    onkeydown={() => {}}
    ondblclick={() => onopen(r)}
    draggable={r.state === "done" && !r.missing}
    ondragstart={(e) => ondragout(r, e)}
    title={r.state === "done" && !r.missing ? "Drag the file anywhere: a folder, a chat, an email" : undefined}>
    <Cover row={r} {height} />
    <b title={r.display}>{r.display}</b>
    <span class="ln" class:bad={r.state === "failed"} title={line(r)}>{line(r)}</span>
    {#if r.tags}<span class="ln">{r.tags.split(" ").map((t) => `#${t}`).join(" ")}</span>{/if}
  </div>
{/snippet}

<div class="shelf" role="listbox" aria-label="Downloads" aria-multiselectable="true">
  {#if g.big.length}
    <div class="grid big" role="group" aria-label="Downloading">{#each g.big as r (r.id)}{@render card(r, 180)}{/each}</div>
  {/if}
  {#if g.wait.length}
    <h2>Not moving</h2>
    <div class="grid" role="group" aria-label="Not moving">{#each g.wait as r (r.id)}{@render card(r, 108)}{/each}</div>
  {/if}
  {#if g.done.length}
    <h2>Finished <button onclick={onclear}><Icon name="trash" size={16} />Clear list</button></h2>
    <div class="grid" role="group" aria-label="Finished">{#each g.done as r (r.id)}{@render card(r, 108)}{/each}</div>
  {/if}
</div>

<style>
  .shelf { padding: 0 27px 32px; }
  h2 { display: flex; align-items: center; justify-content: space-between; min-height: 40px; margin: 16px 5px 4px; font: 600 16px/24px var(--head); }
  h2 button { display: inline-flex; align-items: center; gap: 8px; height: 40px; padding: 0 14px; border: 0; border-radius: 8px; background: transparent; color: var(--muted); font: 500 14px var(--font); }
  h2 button:hover { background: var(--card-hover); color: var(--text); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(226px, 100%), 1fr)); gap: 14px; }
  .grid.big { grid-template-columns: repeat(auto-fill, minmax(min(310px, 100%), 1fr)); }
  /* Off-screen cards aren't drawn (thousands stay smooth); the padding is room for the selection's outline. */
  .card { min-width: 0; padding: 5px; content-visibility: auto; cursor: default; outline: none; }
  .card.fresh { animation: udm-row-in var(--t-enter) var(--ease-enter) both; }
  .card[draggable="true"] { cursor: grab; }
  .card[aria-selected="true"] :global(.cover) { outline: 3px solid var(--accent); outline-offset: 2px; }
  b, .ln { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; line-height: 20px; }
  b { margin-top: 10px; font-weight: 500; }
  .card:hover b { text-decoration: underline; text-underline-offset: 3px; }
  .ln { color: var(--muted); }
  .ln.bad { color: var(--down); }
</style>
