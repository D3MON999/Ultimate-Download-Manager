// The Download video window's selection while the video's formats load (src/lib/quality.ts,
// which Node runs as it is): node --test tests/quality.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { reconcile, heightOf } from "../src/lib/quality.ts";

const c = (label, selector, audio = false, ext = "mp4") => ({ label, selector, ext, size: null, audio, holds_subs: !audio });
const PRESETS = [
  c("Best quality (video + sound)", "bv*+ba/b"),
  c("1080p", "bv*[height<=1080]+ba/b[height<=1080]"),
  c("720p", "bv*[height<=720]+ba/b[height<=720]"),
  c("480p (smaller)", "bv*[height<=480]+ba/b[height<=480]"),
  c("Audio only (MP3)", "mp3:0", true, "mp3"),
];
const FORMATS = [
  c("2160p WEBM", "bv*[height=2160]+ba/b[height=2160]", false, "mkv"),
  c("1440p WEBM", "bv*[height=1440]+ba/b[height=1440]", false, "mkv"),
  c("1080p60 MP4", "bv*[height=1080]+ba/b[height=1080]"),
  c("720p MP4", "bv*[height=720]+ba/b[height=720]"),
  c("Audio only MP3 VBR", "mp3:0", true, "mp3"),
];

test("heights are read from selectors and labels", () => {
  assert.equal(heightOf(PRESETS[1]), 1080);
  assert.equal(heightOf(FORMATS[0]), 2160);
  assert.equal(heightOf(PRESETS[0]), null);
  assert.equal(heightOf(PRESETS[4]), null);
});

test("before the person picks, the top of the list is selected, before and after the look-up", () => {
  assert.equal(reconcile(null, PRESETS, PRESETS[0], false).choice, PRESETS[0]);
  assert.equal(reconcile(FORMATS, PRESETS, PRESETS[0], false).choice, FORMATS[0]);
});

test("1080p picked while loading stays 1080p when the formats arrive (the bug: it became 4K)", () => {
  const during = reconcile(null, PRESETS, PRESETS[1], true);
  assert.equal(during.choice, PRESETS[1]);
  const after = reconcile(FORMATS, PRESETS, PRESETS[1], true);
  assert.equal(after.choice.label, "1080p60 MP4");
  assert.equal(after.note, "");
  assert.ok(after.list.includes(after.choice));
});

test("the same formats arriving again (a refresh) keeps the pick", () => {
  const again = FORMATS.map((f) => ({ ...f }));
  const r = reconcile(again, PRESETS, FORMATS[3], true);
  assert.equal(r.choice.label, "720p MP4");
});

test("audio stays audio; best stays the video's best", () => {
  assert.equal(reconcile(FORMATS, PRESETS, PRESETS[4], true).choice.label, "Audio only MP3 VBR");
  assert.equal(reconcile(FORMATS, PRESETS, PRESETS[0], true).choice.label, "2160p WEBM");
  const noMp3 = FORMATS.filter((f) => !f.audio);
  const kept = reconcile(noMp3, PRESETS, PRESETS[4], true);
  assert.equal(kept.choice, PRESETS[4]);
  assert.ok(kept.list.includes(PRESETS[4]));
});

test("a height the video lacks is kept, selected, and explained, never swapped silently", () => {
  const no1080 = FORMATS.filter((f) => heightOf(f) !== 1080);
  const r = reconcile(no1080, PRESETS, PRESETS[1], true);
  assert.equal(r.choice, PRESETS[1]);
  assert.ok(r.list.includes(PRESETS[1]));
  assert.match(r.note, /no 1080p.*720p/);
  assert.equal(r.blocked, false);
  // Nothing at or below it: Download waits for another choice.
  const only4k = [FORMATS[0], FORMATS[4]];
  const b = reconcile(only4k, PRESETS, PRESETS[3], true);
  assert.equal(b.choice, PRESETS[3]);
  assert.equal(b.blocked, true);
});
