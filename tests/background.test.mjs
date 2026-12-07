// The extension's background script, run in Node against a stand-in for the browser's API:
// the responses a tab gets (webRequest), its navigations, and the download button's message,
// down to what goes to the app (sendNativeMessage). node --test tests/background.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

function browser() {
  const listeners = {};
  const sent = [];
  const on = (name) => ({ addListener: (f) => ((listeners[name] ||= []).push(f)), removeListener() {}, hasListener: () => false });
  const store = (data) => ({
    get: async (d) => (typeof d === "object" && d ? { ...d, ...Object.fromEntries(Object.keys(d).filter((k) => k in data).map((k) => [k, data[k]])) } : { ...data }),
    set: async (v) => Object.assign(data, v),
    remove: async () => {},
  });
  // Anything not modelled: callable, awaitable, with listeners.
  const loose = () =>
    new Proxy(function () {}, {
      get: (_, k) => (k === "then" ? undefined : k.startsWith?.("on") ? on(k) : loose()),
      apply: () => Promise.resolve(undefined),
    });
  const tabs = new Map();
  const chrome = new Proxy(
    {
      runtime: {
        id: "udm-test",
        getManifest: () => ({ version: "0.1.0" }),
        getURL: (p) => `chrome-extension://udm-test/${p}`,
        onMessage: on("runtime.onMessage"),
        onInstalled: on("runtime.onInstalled"),
        onStartup: on("runtime.onStartup"),
        sendNativeMessage: async (_host, m) => {
          sent.push(m);
          return { ok: true };
        },
      },
      i18n: { getMessage: () => "" },
      storage: { local: store({}), session: store({}), onChanged: on("storage.onChanged") },
      webRequest: new Proxy({}, { get: (_, k) => on(`webRequest.${k}`) }),
      tabs: {
        onUpdated: on("tabs.onUpdated"),
        onRemoved: on("tabs.onRemoved"),
        onCreated: on("tabs.onCreated"),
        get: async (id) => tabs.get(id),
        sendMessage: async () => null,
        query: async () => [],
        create: async () => ({}),
      },
      cookies: { getAll: async () => [] },
      scripting: { executeScript: async () => [] },
    },
    { get: (o, k) => (k in o ? o[k] : loose()) },
  );
  return { chrome, listeners, sent, tabs };
}

function load() {
  const b = browser();
  const src = readFileSync(new URL("../extension/pick.js", import.meta.url), "utf8") + "\n" + readFileSync(new URL("../extension/background.js", import.meta.url), "utf8");
  const ctx = vm.createContext({
    chrome: b.chrome, console, setTimeout, clearTimeout, setInterval, clearInterval, URL, URLSearchParams, TextDecoder, Promise,
    navigator: { userAgent: "test" }, fetch: async () => ({ ok: false }), structuredClone,
  });
  ctx.globalThis = ctx;
  vm.runInContext(src, ctx);
  const fire = (name, ...args) => (b.listeners[name] || []).forEach((f) => f(...args));
  const settle = () => new Promise((r) => setTimeout(r, 30));
  // A response the tab got.
  const response = (tabId, url, type, mime, at, frameId = 0) =>
    fire("webRequest.onResponseStarted", { tabId, frameId, url, type, statusCode: 200, timeStamp: at, responseHeaders: [{ name: "content-type", value: mime }] });
  // The download button's message from the tab's page.
  const button = async (tabId, url, hint) => {
    const tab = { id: tabId, url, incognito: false };
    b.tabs.set(tabId, tab);
    const before = b.sent.length;
    await new Promise((resolve) => fire("runtime.onMessage", { type: "video", src: "", title: "t", url, at: { x: 1, y: 1 }, hint }, { id: "udm-test", tab, frameId: 0, url }, resolve));
    return b.sent.slice(before).find((m) => m.video);
  };
  return { b, fire, response, button, settle };
}

const PAGE = "https://videos.example.com/watch/42";
const now = () => Date.now();

test("the video after an ad is sent, not the ad (the first stream the page loaded)", async () => {
  const x = load();
  await x.settle();
  const t = now();
  x.response(1, PAGE, "main_frame", "text/html", t - 20_000);
  x.response(1, "https://pubads.g.doubleclick.net/ondemand/hls/ad/master.m3u8", "xmlhttprequest", "application/vnd.apple.mpegurl", t - 18_000);
  x.response(1, "https://cdn.example.com/v/42/master.m3u8", "xmlhttprequest", "application/vnd.apple.mpegurl", t - 3_000);
  await x.settle();
  const m = await x.button(1, PAGE, { blob: true, playing: true, loadedAt: t - 3_200 });
  assert.equal(m.src, "https://cdn.example.com/v/42/master.m3u8");
});

test("a reload forgets the last page's streams (they were kept: the old one was sent)", async () => {
  const x = load();
  await x.settle();
  const t = now();
  x.response(2, PAGE, "main_frame", "text/html", t - 60_000);
  x.response(2, "https://cdn.example.com/v/42/master.m3u8?token=expired", "xmlhttprequest", "application/x-mpegurl", t - 59_000);
  await x.settle();
  // The same address again: a reload, its player gets a fresh signed address.
  x.response(2, PAGE, "main_frame", "text/html", t - 5_000);
  await x.settle();
  x.response(2, "https://cdn.example.com/v/42/master.m3u8?token=fresh", "xmlhttprequest", "application/x-mpegurl", t - 4_000);
  await x.settle();
  const m = await x.button(2, PAGE, { blob: true, playing: true });
  assert.equal(m.src, "https://cdn.example.com/v/42/master.m3u8?token=fresh");
});

test("a page that moves in place sends the new video's stream, even when it came before the address changed", async () => {
  const x = load();
  await x.settle();
  const t = now();
  x.response(3, PAGE, "main_frame", "text/html", t - 120_000);
  x.response(3, "https://cdn.example.com/v/42/master.m3u8", "xmlhttprequest", "application/x-mpegurl", t - 119_000);
  await x.settle();
  // The player loads the next video's stream, then history.pushState.
  x.response(3, "https://cdn.example.com/v/43/master.m3u8", "xmlhttprequest", "application/x-mpegurl", now() - 200);
  await x.settle();
  x.fire("tabs.onUpdated", 3, { url: "https://videos.example.com/watch/43" });
  await x.settle();
  const m = await x.button(3, "https://videos.example.com/watch/43", { blob: true, playing: true, loadedAt: now() - 400 });
  assert.equal(m.src, "https://cdn.example.com/v/43/master.m3u8");
});

test("of two streams on a page, the one whose pieces are arriving is the one playing", async () => {
  const x = load();
  await x.settle();
  const t = now();
  x.response(4, PAGE, "main_frame", "text/html", t - 30_000);
  x.response(4, "https://cdn.example.com/main/master.m3u8", "xmlhttprequest", "application/x-mpegurl", t - 25_000);
  x.response(4, "https://cdn.example.com/preview/master.m3u8", "xmlhttprequest", "application/x-mpegurl", t - 10_000);
  await x.settle();
  x.response(4, "https://cdn.example.com/main/seg-120.ts", "xmlhttprequest", "video/mp2t", now() - 500);
  await x.settle();
  const m = await x.button(4, PAGE, { blob: true, playing: true });
  assert.equal(m.src, "https://cdn.example.com/main/master.m3u8");
});

test("a player still starting gets its stream when it arrives a moment after the click", async () => {
  const x = load();
  await x.settle();
  const t = now();
  x.response(5, PAGE, "main_frame", "text/html", t - 30_000);
  x.response(5, "https://cdn.example.com/teaser/master.m3u8", "xmlhttprequest", "application/x-mpegurl", t - 20_000);
  await x.settle();
  const loadedAt = now();
  const pending = x.button(5, PAGE, { blob: true, playing: false, loadedAt });
  setTimeout(() => x.response(5, "https://cdn.example.com/feature/master.m3u8", "xmlhttprequest", "application/x-mpegurl", now()), 900);
  const m = await pending;
  assert.equal(m.src, "https://cdn.example.com/feature/master.m3u8");
});
