// Which stream the download button sends (extension/pick.js): node --test tests/pick.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

// The extension's own file, as the browser loads it (it sets globalThis.udmPick).
await import("../extension/pick.js");
const pick = globalThis.udmPick;

const T = 1_700_000_000_000;
const hls = (url, at, extra = {}) => ({ url, kind: "hls", frameId: 0, at, last: at, ...extra });

test("an ad loaded before the video loses to the video", () => {
  const items = [
    hls("https://pubads.g.doubleclick.net/ondemand/hls/content/1/vid/ad/master.m3u8", T),
    hls("https://cdn.site.com/videos/123/master.m3u8", T + 15_000),
  ];
  assert.equal(pick.pickStream(items, 0, {}, T + 20_000), "https://cdn.site.com/videos/123/master.m3u8");
  assert.ok(pick.isAd(items[0].url));
  assert.ok(!pick.isAd(items[1].url));
});

test("the stream loaded for the player's current start wins over the one watched before (the old bug: first loaded)", () => {
  const items = [hls("https://cdn.site.com/v/old/master.m3u8", T), hls("https://cdn.site.com/v/new/master.m3u8", T + 60_000)];
  // The player began again (the next video) just before the new stream came.
  assert.equal(pick.pickStream(items, 0, { loadedAt: T + 59_000 }, T + 61_000), "https://cdn.site.com/v/new/master.m3u8");
  // …and a player that began with the first one keeps it, though a preview loaded later.
  const withPreview = [hls("https://cdn.site.com/v/main/master.m3u8", T + 500), hls("https://cdn.site.com/v/preview/master.m3u8", T + 30_000)];
  assert.equal(pick.pickStream(withPreview, 0, { loadedAt: T }, T + 31_000), "https://cdn.site.com/v/main/master.m3u8");
  // With the main one's pieces arriving and the player playing, it wins.
  withPreview[0].active = T + 30_500;
  assert.equal(pick.pickStream(withPreview, 0, { loadedAt: T, playing: true }, T + 31_000), "https://cdn.site.com/v/main/master.m3u8");
});

test("the player's length tells its stream from a trailer's", () => {
  const items = [
    hls("https://cdn.site.com/a/master.m3u8", T, { info: { duration: 0, children: ["https://cdn.site.com/a/720.m3u8"] } }),
    hls("https://cdn.site.com/a/720.m3u8", T + 100, { info: { duration: 2400, children: [] } }),
    hls("https://cdn.site.com/trailer/master.m3u8", T + 5000, { info: { duration: 95, children: [] } }),
  ];
  assert.equal(pick.pickStream(items, 0, { duration: 2401 }, T + 6000), "https://cdn.site.com/a/master.m3u8");
  assert.equal(pick.pickStream(items, 0, { duration: 95 }, T + 6000), "https://cdn.site.com/trailer/master.m3u8");
});

test("a master's variants count as the master, never sent instead of it", () => {
  const items = [hls("https://cdn.site.com/s/master.m3u8", T), hls("https://cdn.site.com/s/1080/index.m3u8", T + 300)];
  assert.equal(pick.groups(items).length, 1);
  assert.equal(pick.pickStream(items, 0, {}, T + 1000), "https://cdn.site.com/s/master.m3u8");
});

test("the player's own frame first, the tab's otherwise", () => {
  const items = [hls("https://top.com/x/master.m3u8", T + 9000), { ...hls("https://embed.com/y/master.m3u8", T), frameId: 7 }];
  assert.equal(pick.pickStream(items, 7, {}, T + 10_000), "https://embed.com/y/master.m3u8");
  assert.equal(pick.pickStream(items, 3, {}, T + 10_000), "https://top.com/x/master.m3u8");
  assert.equal(pick.pickStream([], 0, {}), "");
});

test("a player that began loading again waits for its new stream", () => {
  const items = [hls("https://cdn.site.com/v/old/master.m3u8", T)];
  assert.equal(pick.freshFor(items, 0, T + 30_000), false);
  items.push(hls("https://cdn.site.com/v/new/master.m3u8", T + 30_400));
  assert.equal(pick.freshFor(items, 0, T + 30_000), true);
  assert.equal(pick.freshFor([], 0, 0), true);
});
