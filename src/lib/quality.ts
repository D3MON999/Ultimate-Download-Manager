// Which quality the Download video window has selected, while the video's exact formats are
// still being read and after.
//
// The window offers the usual qualities at once (presets: Best, 1080p, 720p, 480p, MP3) and
// replaces them with the video's own formats when the look-up ends. The selection is the
// person's choice itself, never a position in the list: the list changes under it. Until the
// person picks one, the top of the list is selected (the best). Once they pick, their pick
// stays: the same choice in the video's formats when it's there (the same selector, or the
// same height), else their preset stays in the list, selected, with a note on what it will do.
import type { Choice } from "$lib/api";

/// The picture height a choice names (`bv*[height<=1080]…`, `b[height=720]`, a "1080p…" label),
/// or null (audio, or no height: "best").
export function heightOf(c: Choice): number | null {
  if (c.audio) return null;
  const m = /height(?:<=|=)(\d+)/.exec(c.selector) ?? /^(\d{3,4})p/.exec(c.label);
  return m ? Number(m[1]) : null;
}

/// The preset that means "the best there is".
const BEST = "bv*+ba/b";

export type Shown = {
  /// The list the window shows.
  list: Choice[];
  /// The selected one (always one of `list`).
  choice: Choice;
  /// Said under the list when the person's pick isn't one of the video's own formats.
  note: string;
  /// Their pick can't download this video: Download waits for another.
  blocked: boolean;
};

/// The list and the selection now. `formats`: the video's own choices (null while reading);
/// `presets`: what is offered before; `picked`: the person's choice, `chose`: whether they made
/// one (before that the top of the list is selected).
export function reconcile(formats: Choice[] | null, presets: Choice[], picked: Choice, chose: boolean): Shown {
  const list = formats && formats.length ? formats : presets;
  if (!chose) return { list, choice: list[0], note: "", blocked: false };
  // Picked from this very list (before or after the look-up).
  const same = list.find((c) => c === picked) ?? list.find((c) => c.selector === picked.selector && c.audio === picked.audio);
  if (same) return { list, choice: same, note: "", blocked: false };
  if (!formats || !formats.length) return { list: [picked, ...presets.filter((c) => c !== picked)], choice: picked, note: "", blocked: false };

  if (picked.audio) {
    // The same kind of sound when the video lists it; else the preset converts what's there.
    const like = formats.find((c) => c.audio && c.ext === picked.ext);
    if (like) return { list, choice: like, note: "", blocked: false };
    return { list: [picked, ...formats], choice: picked, note: "", blocked: false };
  }
  const want = heightOf(picked);
  if (want == null || picked.selector === BEST) {
    // Best: the video's best.
    const top = formats.find((c) => !c.audio) ?? formats[0];
    return { list, choice: top, note: "", blocked: false };
  }
  const exact = formats.find((c) => !c.audio && heightOf(c) === want);
  if (exact) return { list, choice: exact, note: "", blocked: false };
  // Not among the video's formats: the preset stays selected, and says what it will do.
  const lower = formats.map(heightOf).filter((h): h is number => h != null && h < want).sort((a, b) => b - a);
  const kept = [picked, ...formats];
  if (lower.length) {
    return { list: kept, choice: picked, note: `This video has no ${want}p. Your choice stays: it downloads the closest quality below it, ${lower[0]}p.`, blocked: false };
  }
  const heights = formats.map(heightOf).filter((h): h is number => h != null);
  if (!heights.length) {
    // The site names no heights: yt-dlp picks by the limit itself.
    return { list: kept, choice: picked, note: "", blocked: false };
  }
  return { list: kept, choice: picked, note: `This video has no ${want}p or lower. Choose one of its qualities to download.`, blocked: true };
}
