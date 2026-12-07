// Which downloads just arrived in a list, so their row slides in. Only those added while the
// window is open: not the ones there when it opened, nor every row when the list is redrawn
// (a category or layout switch).
const born = new Map<number, number>();
let primed = false;
// The first list the window shows counts as "already there".
setTimeout(() => (primed = true), 1500);

/// Download `id` appeared in the last moment.
export function fresh(id: number): boolean {
  const now = Date.now();
  if (!born.has(id)) born.set(id, primed ? now : 0);
  return now - (born.get(id) ?? 0) < 1200;
}
