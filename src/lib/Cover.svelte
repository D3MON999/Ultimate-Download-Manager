<script module lang="ts">
  import { api, inTauri } from "$lib/api";

  // Pictures already asked for (null: it has none), and a short line so a long list scrolled fast
  // doesn't ask Windows for hundreds at once.
  // shortcut: every picture seen stays in memory while the window is open, drop the oldest if lists of thousands of videos get heavy.
  const pictures = new Map<string, string | null>();
  const waiting: (() => Promise<void>)[] = [];
  let running = 0;
  function next() {
    while (running < 3 && waiting.length) {
      running++;
      waiting.pop()!().finally(() => {
        running--;
        next();
      });
    }
  }
</script>

<script lang="ts">
  // A download's cover: its own picture when it has one, else a drawing for its kind of file. The
  // part that hasn't arrived is veiled and grey; what has arrived is in colour.
  import type { Row } from "$lib/api";
  import * as fmt from "$lib/format";
  import { drawn } from "$lib/covers";

  let { row, height }: { row: Row; height: number } = $props();

  let picture = $state<string | null>(null);
  // Another look once it has finished (the file's own picture), or lost its file.
  const key = $derived(`${row.id} ${row.state === "done"} ${!!row.missing}`);
  const has = $derived(row.kind === "video" || (row.state === "done" && !row.missing));
  const left = $derived(row.state === "done" && !row.missing ? null : row.missing ? 0 : (fmt.percent(row.done, row.size) ?? 0));

  function look(el: HTMLElement, k: string) {
    let seen: IntersectionObserver | undefined;
    const start = (k: string) => {
      seen?.disconnect();
      if (!inTauri || !has) return void (picture = null);
      if (pictures.has(k)) return void (picture = pictures.get(k)!);
      const id = row.id;
      seen = new IntersectionObserver(([e]) => {
        if (!e.isIntersecting) return;
        seen?.disconnect();
        waiting.push(async () => {
          const got = await api.cover(id).catch(() => null);
          pictures.set(k, got);
          // The same row still: keep what's there while the new one has none.
          if (k === key) picture = got;
        });
        next();
      });
      seen.observe(el);
    };
    start(k);
    return { update: start, destroy: () => seen?.disconnect() };
  }
</script>

<span class="cover" style="height:{height}px" use:look={key}>
  <img src={picture ?? drawn(row)} alt="" draggable="false" onerror={() => (picture = null)} />
  {#if left != null}<span class="veil" class:zero={left === 0} style="left:{left}%"></span>{/if}
</span>

<style>
  .cover { display: block; position: relative; overflow: hidden; border-radius: var(--r-card); outline: 1px solid rgba(255, 255, 255, 0.1); outline-offset: -1px; background: var(--card); }
  img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .veil { position: absolute; top: 0; bottom: 0; right: 0; background: var(--veil); backdrop-filter: grayscale(1); border-left: 2px solid var(--text); transition: left 1s linear; }
  .veil.zero { border-left: 0; }
</style>
