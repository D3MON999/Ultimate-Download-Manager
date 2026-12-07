// Which of a tab's streams is the video the person asked for (the download button over a
// video, the right-click menu). Pure functions, shared by background.js (Chromium loads this
// with importScripts, Firefox lists it before background.js) and its tests.
//
// A page loads many streams: an ad before the video, previews in a feed, a trailer, the video
// watched before this one in the same player, background loops. Taking the first one the frame
// loaded sent the wrong video on such pages. A stream is now scored against the player the
// person pointed at: when that player last (re)started loading (its `loadstart`/`emptied`, kept
// by page.js), whether its pieces are arriving now (segments in the stream's folder), whether
// its length matches the player's, and whether it looks like an ad.
(() => {
  // Ad servers and ad paths: never the video the person came for.
  const AD = /(^|[./-])(doubleclick|googlesyndication|googleadservices|imasdk|2mdn|adservice|adsystem|adserver|adnxs|springserve|spotx(change)?|innovid|teads|vidazoo|aniview|freewheel|fwmrm|adition|smartadserver|moatads|serving-sys|pubmatic|rubiconproject|openx|criteo|taboola|outbrain|vast|vpaid)([./-]|$)|\/(ads?|adv|advert(s|ising)?|preroll|pre-roll|midroll|commercials?|vast|vmap)\//i;
  const isAd = (url) => {
    try {
      const u = new URL(url);
      return AD.test(u.hostname) || AD.test(u.pathname);
    } catch {
      return false;
    }
  };

  const pathOf = (url) => String(url).split(/[?#]/)[0];
  const folderOf = (url) => {
    const p = pathOf(url);
    const dir = p.slice(0, p.lastIndexOf("/") + 1);
    return /^https?:\/\/[^/]+\/.+/i.test(dir) ? dir : null;
  };
  const isStream = (it) => it.kind === "hls" || it.kind === "dash";

  // The tab's streams as players use them: a master playlist with the variants it names (or,
  // unread, those of its frame in its folder that came after it), each group with when it was
  // first loaded, last touched (the variants reloaded, its pieces arriving), and its length.
  function groups(items) {
    const out = [];
    for (const it of items.filter(isStream)) {
      const p = pathOf(it.url);
      const owner = out.find((g) => {
        const m = g.master;
        if (m.info && !m.info.failed && m.info.children && m.info.children.length) return m.info.children.includes(p);
        return m.kind === "hls" && it.kind === "hls" && m.frameId === it.frameId && folderOf(m.url) && p.startsWith(folderOf(m.url)) && (it.at || 0) >= (m.at || 0);
      });
      if (owner) owner.members.push(it);
      else out.push({ master: it, members: [it] });
    }
    return out.map((g) => {
      const all = g.members;
      const duration = all.map((x) => (x.info && !x.info.failed && x.info.duration) || 0).find((d) => d > 0) || 0;
      return {
        url: g.master.url,
        frameId: g.master.frameId || 0,
        at: g.master.at || 0,
        last: Math.max(...all.map((x) => Math.max(x.last || 0, x.active || 0, x.at || 0))),
        active: Math.max(...all.map((x) => x.active || 0)),
        duration,
        ad: all.some((x) => isAd(x.url)),
        order: items.indexOf(g.master),
      };
    });
  }

  // How well a group fits what the person pointed at. `hint` (all optional): `loadedAt`, when
  // the player last began loading what it plays; `playing`, it plays now; `duration`, its length
  // in seconds; `now`, the time asked.
  function score(g, hint, now) {
    let s = 0;
    if (g.ad) s -= 1000;
    const loadedAt = Number(hint.loadedAt) || 0;
    if (loadedAt) {
      // Loaded for this player's current video: from a moment before it began loading.
      const after = g.at - loadedAt;
      if (after >= -2500) s += 300 - Math.min(200, Math.max(0, after) / 100);
      // Loaded before the player last began again: an earlier video's (an ad, the last one).
      else s -= 200 + Math.min(200, -after / 1000);
    }
    // Its pieces arrive now: what is playing.
    if (g.active && now - g.active < 8000) s += hint.playing === false ? 60 : 150;
    else if (now - g.last < 8000) s += 40;
    const d = Number(hint.duration) || 0;
    if (d > 0 && g.duration > 0) {
      const off = Math.abs(g.duration - d);
      if (off <= Math.max(2, d * 0.02)) s += 400;
      else if (off > Math.max(10, d * 0.1)) s -= 300;
    }
    // Otherwise the later one wins the tie (pickStream): a page's video comes after its ad, a
    // feed's next after the last.
    return s;
  }

  // The best stream for the player (or "" when the tab has none). Frame first: the player's
  // own frame's streams, else the tab's.
  function pickStream(items, frameId, hint = {}, now = Date.now()) {
    const all = groups(items || []);
    const own = all.filter((g) => g.frameId === (frameId || 0));
    const pool = own.length ? own : all;
    if (!pool.length) return "";
    let best = null;
    for (const g of pool) {
      const s = score(g, hint, now);
      // Ties: the later loaded (not the first: the first is the ad, the last video).
      if (!best || s > best.s || (s === best.s && g.at >= best.g.at)) best = { g, s };
    }
    return best.g.url;
  }

  // Whether a stream has arrived for the player's current video yet: one of its frame's loaded
  // after it began loading. Until then the button waits a moment (the player is still starting).
  function freshFor(items, frameId, loadedAt) {
    if (!loadedAt) return true;
    return groups(items || []).some((g) => g.frameId === (frameId || 0) && !g.ad && g.at >= loadedAt - 2500);
  }

  const api = { isAd, groups, score, pickStream, freshFor, folderOf };
  if (typeof module === "object" && module.exports) module.exports = api;
  else globalThis.udmPick = api;
})();
