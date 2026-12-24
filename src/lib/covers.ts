// The drawn covers: one picture per kind of file, in a few colourings so a row of the same kind
// doesn't repeat. Shown until (or unless) a download has a picture of its own.
import type { Row } from "$lib/api";

const R = (x: number, y: number, w: number, h: number, f: string, e = "") => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${f}" ${e}/>`;
const C = (x: number, y: number, r: number, f: string, e = "") => `<circle cx="${x}" cy="${y}" r="${r}" fill="${f}" ${e}/>`;
const P = (d: string, f: string) => `<path d="${d}" fill="${f}"/>`;
const bg = (f: string) => R(0, 0, 320, 200, f);

type Art = { draw: (...c: string[]) => string; colours: string[][] };

const ART: Record<string, Art> = {
  disc: {
    draw: (b, ring) =>
      bg(b) + C(163, 108, 84, "#000", 'opacity=".18"') + C(160, 102, 84, ring) + P("M160 102L236 66A84 84 0 0 1 243 112z", "#fff") + P("M160 102L84 138A84 84 0 0 1 77 92z", "#fff") +
      C(160, 102, 30, b) + C(160, 102, 30, "none", 'stroke="#fff" stroke-opacity=".5" stroke-width="2"') + C(160, 102, 9, "#fff", 'opacity=".9"'),
    colours: [["#b8472a", "#f0d9cf"], ["#7d1f45", "#e3cdd8"], ["#3f6b3a", "#dbe8d3"], ["#8a6414", "#f0e2bf"]],
  },
  hills: {
    draw: (sky, sun, a, b, c) =>
      bg(sky) + C(98, 82, 26, sun) + P("M0 122l56-38 46 30 62-56 70 54 40-22 46 32v78H0z", a) + P("M0 152l70-34 60 26 78-40 112 50v46H0z", b) + P("M0 176l96-26 84 22 140-30v58H0z", c),
    colours: [["#f3c9a5", "#fbeedd", "#c98a83", "#8a5571", "#4a3654"], ["#cfe0b8", "#fdf6dc", "#8fb27a", "#4f8359", "#274b3c"], ["#e9a07e", "#ffe3c2", "#b85c4b", "#7a3542", "#3c1d2c"]],
  },
  page: {
    draw: (b, head, bar, hot) =>
      bg(b) + R(99, 30, 130, 190, "#000", 'opacity=".12"') + R(95, 24, 130, 190, "#fff") + R(110, 42, 66, 9, head) + [62, 71, 80].map((y) => R(110, y, y === 80 ? 70 : 98, 3, "#c4c2bb")).join("") +
      [[112, 30], [132, 46], [152, 38], [172, 62], [192, 78]].map(([x, h], i) => R(x, 178 - h, 14, h, i === 4 ? hot : bar)).join(""),
    colours: [["#d8cdbb", "#5b3a22", "#a98a63", "#c9552d"], ["#bfd0c0", "#1f4a35", "#6f9a80", "#e0823d"], ["#dcc3c0", "#6d2330", "#b0808a", "#7a8f3a"]],
  },
  prints: {
    draw: (b) =>
      bg(b) +
      ([[-14, 96, "#d9b36c", "#8a5a34"], [9, 190, "#a9cba0", "#2f6a4c"], [-3, 142, "#eca07c", "#a14a48"]] as [number, number, string, string][])
        .map(([a, x, s, g]) => `<g transform="rotate(${a} ${x} 104)">${R(x - 50, 46, 100, 114, "#fbfaf7") + R(x - 42, 54, 84, 78, s) + P(`M${x - 42} 116l26-26 20 18 16-12 22 22v14h-84z`, g)}</g>`)
        .join(""),
    colours: [["#4a5a3c"], ["#5c4636"], ["#573a4d"]],
  },
  setup: {
    draw: (b, bar, go) =>
      bg(b) + R(78, 46, 164, 116, "#efece6", 'rx="8"') + R(78, 46, 164, 24, bar, 'rx="8"') + R(78, 60, 164, 10, bar) + R(100, 92, 120, 8, "#b9b4aa") + R(100, 110, 84, 8, "#d3cec4") + R(172, 134, 54, 16, go, 'rx="3"'),
    colours: [["#59635c", "#b6c2b9", "#2f7f5b"], ["#6b5a4c", "#cbbfb3", "#b5532c"], ["#5f4a5e", "#c7b8c6", "#8a3f6d"]],
  },
  box: {
    draw: (b, top, left, right, tape) =>
      bg(b) + P("M80 172L160 200L252 166L240 156L160 186L92 160z", "#0002") + P("M82 74L160 106V184L82 152z", left) + P("M160 106L238 74V152L160 184z", right) + P("M82 74L160 44L238 74L160 106z", top) +
      P("M112 62.500L130 55.500L208 86.300L190 93.700z", tape) + P("M190 93.700L208 86.300V112L190 119.400z", tape),
    colours: [["#5a4632", "#e3c393", "#c79c62", "#a87c45", "#f3e6cb"], ["#33493c", "#d9c79a", "#b79c62", "#947a46", "#e9785a"], ["#5b3340", "#e8bfa0", "#c98f6e", "#a56c50", "#f6e3cf"]],
  },
  wave: {
    draw: (b, hot, cold) =>
      bg(b) +
      Array.from({ length: 27 }, (_, k) => {
        const h = 18 + Math.abs(Math.sin(k * 0.9) * Math.cos(k * 0.37)) * 120;
        return R(26 + k * 10, 100 - h / 2, 5, h, k < 17 ? hot : cold, 'rx="2.5"');
      }).join(""),
    colours: [["#4a2f52", "#f0b95b", "#8c6b93"], ["#5a2a24", "#f2a07a", "#97655c"], ["#23443a", "#e8cf7a", "#6b9382"]],
  },
  lines: {
    draw: (b, a, c, hot) =>
      bg(b) + [150, 210, 96, 240, 180, 60, 222, 130, 250, 170, 110, 200].map((w, k) => R(28, 24 + k * 14, w, 5, k === 5 ? hot : k % 3 ? a : c)).join(""),
    colours: [["#22332d", "#5f8272", "#9dc0af", "#e98a63"], ["#3a2c26", "#8a6f5f", "#cfae98", "#d9b24a"]],
  },
};

const OF: Record<string, string> = { video: "hills", music: "wave", docs: "page", archives: "box", programs: "setup", images: "prints", torrents: "disc" };
const made = new Map<string, string>();

/// The drawn cover for a download, as an image address.
export function drawn(r: Pick<Row, "category" | "display">): string {
  const kind = /\.(iso|img|bin)$/i.test(r.display) ? "disc" : (OF[r.category] ?? "lines");
  const { draw, colours } = ART[kind];
  let h = 0;
  for (let i = 0; i < r.display.length; i++) h = (h * 31 + r.display.charCodeAt(i)) >>> 0;
  const n = h % colours.length;
  const key = kind + n;
  let src = made.get(key);
  if (!src) {
    src = "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 200" width="320" height="200" preserveAspectRatio="xMidYMid slice">${draw(...colours[n])}</svg>`);
    made.set(key, src);
  }
  return src;
}
