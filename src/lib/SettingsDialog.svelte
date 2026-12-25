<script lang="ts">
  // Settings: the sections on the left, each one's choices on the right; saved together.
  import Icon from "$lib/Icon.svelte";
  import type { IconName } from "$lib/icons";
  import { api, inTauri, type RemoteInfo, type Settings } from "$lib/api";
  import { open as pickFolder, save as pickSave } from "@tauri-apps/plugin-dialog";
  import { onDestroy, onMount } from "svelte";
  import { ACCENTS, applyTheme } from "$lib/theme/apply";

  let {
    tab = "general",
    onclose,
    onsaved,
    say,
    browse,
    updateFound,
    installUpdate,
  }: {
    /// The section shown first.
    tab?: string;
    onclose: () => void;
    onsaved: (s: Settings) => void;
    say: (text: string, bad?: boolean) => void;
    browse: (current: string) => Promise<string | null>;
    updateFound: { version: string; notes: string | null } | null;
    installUpdate: () => void;
  } = $props();

  // An update the check here found (the page's own, from the start, otherwise).
  let found = $state<{ version: string; notes: string | null } | null>(null);
  const update = $derived(found ?? updateFound);

  async function run(p: Promise<unknown>) {
    try {
      await p;
    } catch (e) {
      say(String(e), true);
    }
  }

  // Tools (yt-dlp, FFmpeg) in Settings
  let toolVersions = $state<{ ytdlp: string | null; ffmpeg: string | null } | null>(null);

  let installing = $state(false);

  const OPENABLE: [string, string][] = [["video", "Videos"], ["music", "Music"], ["docs", "Documents"], ["images", "Pictures"]];

  let adapters = $state<{ name: string; description: string | null; up: boolean; addresses: string[] }[]>([]);

  let accounts = $state<{ id: number; service: string; user: string; key_page: string }[]>([]);

  let accService = $state("Real-Debrid");

  let accKey = $state("");

  let accBusy = $state(false);

  const KEY_PAGES: Record<string, string> = {
    "Real-Debrid": "https://real-debrid.com/apitoken",
    AllDebrid: "https://alldebrid.com/apikeys",
    Premiumize: "https://www.premiumize.me/account",
  };

  async function addAccount() {
    accBusy = true;
    try {
      const a = await api.addAccount(accService, accKey);
      accounts = [...accounts, a];
      accKey = "";
      say(`${a.service} account added: ${a.user}`);
    } catch (e) {
      say(String(e), true);
    } finally {
      accBusy = false;
    }
  }

  let remote = $state<RemoteInfo | null>(null);

  let pairCode = $state("");

  let updateMsg = $state("");

  async function checkUpdate() {
    updateMsg = "Checking…";
    try {
      const u = await api.checkUpdate();
      found = u;
      updateMsg = u ? `Ultimate Download Manager ${u.version} is available.` : "Ultimate Download Manager is up to date.";
    } catch (e) {
      updateMsg = String(e);
    }
  }

  const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

  async function installTools() {
    installing = true;
    try {
      toolVersions = await api.installTools();
      say("yt-dlp and FFmpeg are up to date");
    } catch (e) {
      say(String(e), true);
    } finally {
      installing = false;
    }
  }

  let draft = $state<Settings | null>(null);

  async function saveSettings() {
    if (!draft) return;
    try {
      await api.saveSettings({
        ...draft,
        max_parallel: Number(draft.max_parallel),
        connections: Number(draft.connections),
        global_limit_kib: Number(draft.global_limit_kib),
        slow_limit_kib: Number(draft.slow_limit_kib),
        remote_port: Number(draft.remote_port),
        torrent_port: Number(draft.torrent_port),
        torrent_down_kib: Number(draft.torrent_down_kib),
        torrent_up_kib: Number(draft.torrent_up_kib),
        seed_ratio: Number(draft.seed_ratio),
        seed_minutes: Number(draft.seed_minutes),
        rss_minutes: Number(draft.rss_minutes),
      });
      const now = await api.settings();
      saved = { theme: now.theme, accent: now.accent };
      onsaved(now);
      onclose();
      say("Settings saved");
    } catch (e) {
      say(String(e), true);
    }
  }

  let portBusy = $state(false);

  let portSaid = $state("");

  async function checkPort() {
    portBusy = true;
    portSaid = "";
    try {
      const r = await api.portCheck();
      portSaid = r.reachable ? `Yes: port ${r.port} is open, peers can connect.` : `No: port ${r.port} is closed. Turn on UPnP, or forward it in your router (or on your VPN).`;
    } catch (e) {
      portSaid = String(e);
    } finally {
      portBusy = false;
    }
  }

  let ctSource = $state("");

  let ctTrackers = $state("");

  let ctSeed = $state(true);

  let ctBusy = $state(false);

  let ctSaid = $state("");

  async function makeTorrent() {
    const base = ctSource.split(/[\\/]/).filter(Boolean).pop() ?? "shared";
    const out = await pickSave({ title: "Save the .torrent", defaultPath: `${base}.torrent`, filters: [{ name: "Torrent", extensions: ["torrent"] }] });
    if (!out) return;
    ctBusy = true;
    ctSaid = "";
    try {
      const magnet = await api.createTorrent(ctSource, ctTrackers, out, ctSeed);
      ctSaid = `Saved. Magnet: ${magnet}`;
      navigator.clipboard?.writeText(magnet).catch(() => {});
      say(ctSeed ? "Torrent made and shared; its magnet link is copied" : "Torrent made; its magnet link is copied");
    } catch (e) {
      ctSaid = String(e);
    } finally {
      ctBusy = false;
    }
  }

  type Keys<T> = { [K in keyof Settings]-?: Settings[K] extends T ? K : never }[keyof Settings];

  // The id, the name, the icon, and whether a gap goes above it.
  const SET_TABS: [string, string, IconName, boolean?][] = [
    ["general", "Downloads", "down"], ["after", "When finished", "done"], ["schedule", "Hours and queues", "clock"], ["look", "Look", "eye"],
    ["network", "Network", "active", true], ["sites", "Sites", "link"], ["rules", "Rules", "grab"], ["torrents", "Torrents and RSS", "magnet"], ["accounts", "Accounts", "lock"],
    ["remote", "Phone", "phone", true], ["app", "App", "settings"],
  ];

  // Each theme's own colours, for its small picture.
  const THEMES = [
    { id: "pine", name: "Pine", note: "Dark green, mint", bg: "#111a17", rail: "#0b1210", line: "#33443d", hero: "#3ecf8e" },
    { id: "dock", name: "Dock", note: "Graphite, amber", bg: "#19191b", rail: "#101011", line: "#38383b", hero: "#f0a63c" },
    { id: "dark", name: "Obsidian", note: "Black, green", bg: "#000000", rail: "#0b0b0b", line: "#2e2e2e", hero: "#2ebd85" },
    { id: "light", name: "Light", note: "White, green", bg: "#f6f6f7", rail: "#e2e6e5", line: "#cfd3d2", hero: "#0f8a5f" },
    { id: "system", name: "As Windows", note: "Pine or Light", bg: "#111a17", rail: "#0b1210", line: "#33443d", hero: "#3ecf8e" },
  ];

  // svelte-ignore state_referenced_locally
  let setTab = $state(tab);
  let pane = $state<HTMLElement>();

  function openTab(id: string) {
    setTab = id;
    pane?.scrollTo(0, 0);
  }

  let feedPreview = $state<{ title: string; guid: string; match: boolean }[] | null>(null);

  const proxyKind = (p: string) => (!p.trim() ? "none" : p.trim().toLowerCase() === "system" ? "system" : p.startsWith("pac:") ? "pac" : "manual");

  const proxyFor = (kind: string, current: string) =>
    kind === "none" ? "" : kind === "system" ? "system" : kind === "pac" ? (current.startsWith("pac:") ? current : "pac:") : proxyKind(current) === "manual" ? current : "socks5://127.0.0.1:1080";

  async function pickFile(title: string, extensions: string[]): Promise<string | null> {
    const f = await pickFolder({ directory: false, multiple: false, title, filters: [{ name: title, extensions }] });
    return typeof f === "string" ? f : null;
  }

  // The same matching as the app's (all words, none of the exclusions; * wildcards).
  function titleMatches(title: string, filter: string, exclude: string) {
    const t = title.toLowerCase();
    const has = (w: string) => (/[*?]/.test(w) ? new RegExp(w.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*").replace(/\?/g, ".")).test(t) : t.includes(w));
    const words = (x: string) => x.toLowerCase().split(/\s+/).filter(Boolean);
    return words(filter).every(has) && !words(exclude).some(has);
  }

  async function previewFeedItems(url: string, filter: string, exclude: string) {
    if (!url.trim()) return say("Enter the feed's address first.", true);
    feedPreview = null;
    try {
      const items = await api.previewFeed(url.trim());
      feedPreview = items.map((i) => ({ title: i.title, guid: i.guid, match: titleMatches(i.title, filter, exclude) }));
    } catch (e) {
      say(String(e), true);
    }
  }

  async function doExport() {
    const path = await pickSave({ title: "Save a backup", defaultPath: "ultimate-download-manager-backup.json", filters: [{ name: "Backup", extensions: ["json"] }] });
    if (!path) return;
    try {
      const n = await api.exportBackup(path);
      say(`Backup saved: settings and ${n} unfinished download${n === 1 ? "" : "s"}`);
    } catch (e) {
      say(String(e), true);
    }
  }

  async function doDiagnostics() {
    const path = await pickSave({ title: "Save diagnostics", defaultPath: "ultimate-download-manager-diagnostics.zip", filters: [{ name: "Zip", extensions: ["zip"] }] });
    if (!path) return;
    try {
      const n = await api.exportDiagnostics(path);
      say(`Diagnostics saved (${n} files)`);
    } catch (e) {
      say(String(e), true);
    }
  }

  async function doImport() {
    const path = await pickFile("Backup", ["json"]);
    if (!path) return;
    try {
      const n = await api.importBackup(path);
      onsaved(await api.settings());
      onclose();
      say(`Restored: settings and ${n} download${n === 1 ? "" : "s"} (paused)`);
    } catch (e) {
      say(String(e), true);
    }
  }

  // The theme and accent show at once while choosing; closing without saving puts the saved ones
  // back.
  let saved: { theme: string; accent: string } | null = null;
  $effect(() => {
    if (!draft) return;
    saved ??= { theme: draft.theme, accent: draft.accent };
    applyTheme(draft.theme, draft.accent);
  });
  onDestroy(() => {
    if (saved) applyTheme(saved.theme, saved.accent);
  });

  onMount(async () => {
    if (!inTauri) {
      // The browser preview: the defaults, to see the dialog.
      draft = {
        download_dir: "D:\\Downloads", max_parallel: 3, connections: 8, boost_connections: true, global_limit_kib: 0, notify: true, close_to_tray: true,
        seed_when_done: false, extract_archives: true, delete_archives_after_extract: false, scan_downloads: false, sort_by_type: true,
        watch_clipboard: false, adapter: "", schedule_enabled: false, schedule_start: "01:00", schedule_stop: "07:00",
        schedule_days: [true, true, true, true, true, true, true], when_done: "nothing", slow_enabled: false, slow_from: "09:00",
        slow_to: "18:00", slow_limit_kib: 1024, remote_on: false, remote_port: 8463, update_repo: "", check_updates: true,
        torrent_port: 0, torrent_dht: true, torrent_upnp: true, torrent_down_kib: 0, torrent_up_kib: 0, seed_ratio: 0, seed_minutes: 0,
        torrent_blocklist: "", feeds: [], rss_minutes: 30, proxy: "", reconnect_command: "", archive_passwords: [], rules: [],
        theme: "pine", accent: "", float_window: false, tray_speed: true, keep_awake: true, autostart: true, sound: false, sound_file: "", open_kinds: [], ui_scale: 100, extra_trackers: "", ask_where: true, ask_skip_types: [], last_dirs: {}, fav_dirs: [], recent_dirs: [], layout: "shelf",
        handle_torrents: true, txt_menu: true, hotkey: "CommandOrControl+Alt+D", complete_window: true, complete_min_mb: 50, app_after_done: "tray", window_after_done: "show",
        asked_torrents: true, site_limits: [], queues: [{ id: "night", name: "Tonight", parallel: 2, paused: false, from: "01:00", to: "07:00" }], main_paused: false, auto_convert: [], forget_after_days: 0,
      } as Settings;
      return;
    }
    draft = await api.settings();
    api.toolsStatus().then((t) => (toolVersions = t));
    api.adapters().then((a) => (adapters = a));
    api.accounts().then((a) => (accounts = a));
    api.remoteInfo().then((r) => (remote = r));
  });
</script>

<!-- One row: its name and a short note on the left, the control on the right. -->
{#snippet words(label: string, note: string)}
  <span class="txt"><b>{label}</b>{#if note}<small>{note}</small>{/if}</span>
{/snippet}

{#snippet toggle(key: Keys<boolean>, label: string, note = "", off = false)}
  <label class="row" class:off>{@render words(label, note)}<input class="switch" type="checkbox" role="switch" bind:checked={draft![key]} disabled={off} /></label>
{/snippet}

{#snippet num(key: Keys<number>, label: string, note: string, unit: string, min = 0, max = 9999999, step = 1)}
  <label class="row">{@render words(label, note)}<span class="num"><input type="number" {min} {max} {step} bind:value={(draft as any)[key]} /><i>{unit}</i></span></label>
{/snippet}

{#snippet seg(key: Keys<string>, label: string, note: string, options: [string, string][])}
  <div class="row">
    {@render words(label, note)}
    <span class="seg" role="radiogroup" aria-label={label}>
      {#each options as [value, name] (value)}
        <label class:on={draft![key] === value}><input type="radio" name={key} {value} bind:group={(draft as any)[key]} />{name}</label>
      {/each}
    </span>
  </div>
{/snippet}

{#snippet bin(label: string, act: () => void)}
  <button class="x" onclick={act} aria-label={label} title={label}><Icon name="trash" size={15} /></button>
{/snippet}

{#if draft}
  <div class="scrim" onclick={() => onclose()} role="presentation"></div>
  <div class="dialog settings" role="dialog" aria-modal="true" aria-labelledby="set-title">
    <nav class="set-nav" aria-label="Settings sections">
      <h2 id="set-title">Settings</h2>
      {#each SET_TABS as [id, label, icon, gap] (id)}
        <button class:on={setTab === id} class:gap aria-current={setTab === id} onclick={() => openTab(id)}><Icon name={icon} size={17} />{label}</button>
      {/each}
    </nav>
    <div class="set-main">
      <header><h2>{SET_TABS.find((t) => t[0] === setTab)?.[1]}</h2><button class="x" onclick={() => onclose()} aria-label="Close"><Icon name="close" size={16} /></button></header>
      <div class="set-pane" bind:this={pane}>
        {#if setTab === "general"}
          <section>
            <h3>Where files go</h3>
            <div class="row">
              <label class="txt" for="sdir"><b>Download folder</b></label>
              <span class="path"><input id="sdir" bind:value={draft.download_dir} spellcheck="false" /><button class="ghost" onclick={async () => { const p = await browse(draft!.download_dir); if (p && draft) draft.download_dir = p; }}>Browse</button></span>
            </div>
            {@render toggle("sort_by_type", "Sort into folders by type", "Video, Music, Documents and so on")}
            {@render toggle("ask_where", "Ask where to save browser downloads", "Opens the Download file info window for each one")}
            {#if draft.ask_where}
              <label class="row">{@render words("Never ask for these types", "They start in their type's folder")}<input class="mid" value={draft.ask_skip_types.join(", ")} placeholder="rar, zip, mp4" spellcheck="false"
                oninput={(e) => draft && (draft.ask_skip_types = e.currentTarget.value.split(/[\s,;]+/).map((x) => x.trim().replace(/^\./, "").toLowerCase()).filter(Boolean))} /></label>
            {/if}
          </section>
          <section>
            <h3>Speed</h3>
            {@render num("max_parallel", "Downloads at once", "", "", 1, 16)}
            {@render num("connections", "Connections per download", "", "", 1, 32)}
            {@render toggle("boost_connections", "Add connections on slow sites", "Up to 32, when a site slows each one down")}
            {@render num("global_limit_kib", "Speed limit", "For all downloads together, 0 for none", "KB/s")}
            {@render toggle("keep_awake", "Keep the computer awake while downloading")}
          </section>
          <section>
            <h3>Copied links</h3>
            {@render toggle("watch_clipboard", "Offer links I copy anywhere")}
            <label class="row">{@render words("Shortcut for the link I copied", "Works in any program, empty for none")}<input class="mid" bind:value={draft.hotkey} placeholder="CommandOrControl+Alt+D" spellcheck="false" /></label>
          </section>
        {:else if setTab === "after"}
          <section>
            <h3>Tell me</h3>
            {@render toggle("notify", "Notify me when a download finishes or fails")}
            {@render toggle("sound", "Play a sound when a download finishes")}
            {#if draft.sound}
              <div class="row"><label class="txt" for="snd"><b>Your own sound</b><small>A .wav file, empty for Windows' sound</small></label>
                <span class="path"><input id="snd" bind:value={draft.sound_file} placeholder="Windows' sound" spellcheck="false" /><button class="ghost" onclick={async () => { const f = await pickFile("Sound", ["wav"]); if (f && draft) draft.sound_file = f; }}>Browse</button></span></div>
            {/if}
            {@render toggle("complete_window", "Open the Download complete window", "", draft.window_after_done === "close")}
            {#if draft.complete_window && draft.window_after_done !== "close"}
              {@render num("complete_min_mb", "Only for downloads of at least", "", "MB")}
            {/if}
          </section>
          <section>
            <h3>Afterwards</h3>
            <div class="row">{@render words("Open these by themselves", "As soon as they finish. Programs never do")}<span class="days">{#each OPENABLE as [kind, name] (kind)}<label class:on={draft.open_kinds.includes(kind)}><input type="checkbox" value={kind} bind:group={draft.open_kinds} />{name}</label>{/each}</span></div>
            {@render seg("app_after_done", "The app", draft.app_after_done === "exit" ? "Closes once nothing is downloading, queued, unpacking or shared. The browser starts it again" : "Hides beside the clock, ready for the next download", [["tray", "Hide"], ["exit", "Close"]])}
            {@render seg("window_after_done", "The download's own window", draft.window_after_done === "close" ? "Closes as soon as the file is saved" : "Stays, with Open and Open folder", [["show", "Show the file"], ["close", "Close"]])}
            {@render num("forget_after_days", "Take finished downloads off the list", "The files stay, 0 for never", "days")}
          </section>
          <section>
            <h3>Archives and safety</h3>
            {@render toggle("extract_archives", "Unpack archives", "zip, 7z, rar and tar, into the same folder")}
            {@render toggle("delete_archives_after_extract", "Then move the archive to the Recycle Bin", "", !draft.extract_archives)}
            <label class="row tall">{@render words("Passwords for protected archives", "One per line, tried in order. A download can have its own too, in its details")}
              <textarea rows="3" spellcheck="false" value={draft.archive_passwords.join("\n")}
                oninput={(e) => draft && (draft.archive_passwords = e.currentTarget.value.split("\n").map((x) => x.trim()).filter(Boolean))}></textarea></label>
            {@render toggle("scan_downloads", "Scan each download with Microsoft Defender")}
          </section>
        {:else if setTab === "schedule"}
          <section>
            <h3>Hours</h3>
            {@render toggle("schedule_enabled", "Download only between these hours")}
            {#if draft.schedule_enabled}
              <div class="row">{@render words("Hours", "")}<span class="times"><input type="time" bind:value={draft.schedule_start} aria-label="From" />to<input type="time" bind:value={draft.schedule_stop} aria-label="Until" /></span></div>
              <div class="row">{@render words("Days", "")}<span class="days">{#each DAYS as d, i (d)}<label class:on={draft.schedule_days[i]}><input type="checkbox" bind:checked={draft.schedule_days[i]} />{d}</label>{/each}</span></div>
              <label class="row">{@render words("When everything has finished", "")}<select bind:value={draft.when_done}><option value="nothing">Do nothing</option><option value="sleep">Put the computer to sleep</option><option value="hibernate">Hibernate the computer</option><option value="shutdown">Shut the computer down</option></select></label>
            {/if}
            {@render toggle("slow_enabled", "Go slower during these hours", "Leaves speed for everyone else")}
            {#if draft.slow_enabled}
              <div class="row">{@render words("Slow hours", "")}<span class="times"><input type="time" bind:value={draft.slow_from} aria-label="From" />to<input type="time" bind:value={draft.slow_to} aria-label="Until" /></span></div>
              {@render num("slow_limit_kib", "Limit in those hours", "", "KB/s", 16)}
            {/if}
          </section>
          <section>
            <h3>Queues</h3>
            <p class="note">Each queue runs its own number of downloads at once, in its own hours if you set them. Right-click downloads to move them into one</p>
            {#each draft.queues as q, i (q.id)}
              <div class="item line">
                <input bind:value={q.name} placeholder="Tonight" aria-label="Queue name" />
                <span class="num"><input type="number" min="1" max="16" bind:value={q.parallel} aria-label="At once" /><i>at once</i></span>
                <span class="times"><input type="time" bind:value={q.from} aria-label="From" />to<input type="time" bind:value={q.to} aria-label="To" /></span>
                {@render bin("Remove queue", () => draft && (draft.queues = draft.queues.filter((_, k) => k !== i)))}
              </div>
            {/each}
            <button class="ghost add" onclick={() => draft && (draft.queues = [...draft.queues, { id: `q${Date.now().toString(36)}`, name: draft.queues.length ? `Queue ${draft.queues.length + 1}` : "Tonight", parallel: 2, paused: false, from: "", to: "" }])}><Icon name="plus" size={15} />Add a queue</button>
          </section>
        {:else if setTab === "look"}
          <section>
            <h3>Theme</h3>
            <div class="looks" role="radiogroup" aria-label="Theme">
              {#each THEMES as t (t.id)}
                <label class:on={draft.theme === t.id}>
                  <input type="radio" name="theme" value={t.id} bind:group={draft.theme} />
                  <span class="mini" style="--b:{t.bg};--r:{t.rail};--h:{t.hero};--l:{t.line}" class:half={t.id === "system"}><i></i><u></u><u></u><s></s></span>
                  <b>{t.name}</b><small>{t.note}</small>
                </label>
              {/each}
            </div>
          </section>
          <section>
            <div class="row">
              {@render words("Accent colour", "Progress, the selection and the speed line")}
              <span class="accents" role="radiogroup" aria-label="Accent colour">
                <button class="sw own" class:on={!draft.accent} role="radio" aria-checked={!draft.accent} onclick={() => draft && (draft.accent = "")}>Theme's own</button>
                {#each ACCENTS as a (a.id)}
                  <button class="sw" class:on={draft.accent === a.id} role="radio" aria-checked={draft.accent === a.id} title={a.name} aria-label={a.name} style="--sw:{a.color}" onclick={() => draft && (draft.accent = a.id)}></button>
                {/each}
                <label class="sw mine" class:on={draft.accent.startsWith("#")} title="Your own colour" style={draft.accent.startsWith("#") ? `--sw:${draft.accent}` : ""}><input type="color" aria-label="Your own colour" value={draft.accent.startsWith("#") ? draft.accent : "#3ecf8e"} oninput={(e) => draft && (draft.accent = e.currentTarget.value)} />{#if !draft.accent.startsWith("#")}<Icon name="plus" size={13} />{/if}</label>
              </span>
            </div>
            {@render seg("layout", "Main window", draft.layout === "table" ? "A compact list, for long queues" : "A cover for each download", [["shelf", "Shelf"], ["table", "List"]])}
            <label class="row">{@render words("Text and button size", "Of the main window")}<select bind:value={draft.ui_scale}>{#each [80, 90, 100, 110, 120, 130] as n (n)}<option value={n}>{n}%</option>{/each}</select></label>
            {@render toggle("float_window", "Floating window", "A small bubble over other windows with the speed. Drop links on it")}
            {@render toggle("tray_speed", "Speed on the icon beside the clock")}
          </section>
        {:else if setTab === "network"}
          <section>
            <h3>Connection</h3>
            <label class="row">{@render words("Download only through", draft.adapter ? "If this adapter goes off, downloads stop instead of using your normal connection. Torrents follow from the next start" : "To use only your VPN, connect it first, then pick it here")}
              <select bind:value={draft.adapter}>
                <option value="">Any connection</option>
                {#each adapters as a (a.name)}<option value={a.name}>{a.description ? `${a.description} (${a.name})` : a.name}{a.up ? "" : " (off)"}</option>{/each}
              </select></label>
            <label class="row">{@render words("Proxy", proxyKind(draft.proxy) === "manual" ? "SOCKS5 also carries torrents, from the next start. HTTP carries downloads only" : "")}
              <select value={proxyKind(draft.proxy)} onchange={(e) => draft && (draft.proxy = proxyFor(e.currentTarget.value, draft.proxy))}>
                <option value="none">No proxy</option>
                <option value="system">Windows' proxy settings</option>
                <option value="manual">HTTP or SOCKS proxy</option>
                <option value="pac">Automatic script (PAC)</option>
              </select></label>
            {#if proxyKind(draft.proxy) === "manual"}
              <label class="row tall">{@render words("Proxy address", "")}<input bind:value={draft.proxy} placeholder="socks5://user:pass@127.0.0.1:1080" spellcheck="false" /></label>
            {:else if proxyKind(draft.proxy) === "pac"}
              <label class="row tall">{@render words("Script address", "")}<input value={draft.proxy.slice(4)} oninput={(e) => draft && (draft.proxy = `pac:${e.currentTarget.value}`)} placeholder="http://wpad/wpad.dat" spellcheck="false" /></label>
            {/if}
          </section>
          <section>
            <h3>Reconnect</h3>
            <label class="row tall">{@render words("Run this when a file host says to wait", "For example your VPN's command to switch server. Runs at most once a minute, then the download tries again")}
              <input bind:value={draft.reconnect_command} placeholder={'"C:\\Program Files (x86)\\ExpressVPN\\services\\ExpressVPN.CLI.exe" connect smart'} spellcheck="false" /></label>
          </section>
        {:else if setTab === "sites"}
          <section>
            <p class="note">Settings for one site and its subdomains. The first match wins, and empty fields keep the usual setting</p>
            {#each draft.site_limits as sl, i (i)}
              <div class="item">
                <div class="line">
                  <input bind:value={sl.host} placeholder="example.com" spellcheck="false" aria-label="Site" />
                  {@render bin(`Remove ${sl.host || "this site"}`, () => draft && (draft.site_limits = draft.site_limits.filter((_, k) => k !== i)))}
                </div>
                <label class="row">{@render words("Speed limit", "0 for none")}<span class="num"><input type="number" min="0" bind:value={sl.kib} /><i>KB/s</i></span></label>
                <label class="row">{@render words("Connections", "0 for the usual")}<span class="num"><input type="number" min="0" max="32" bind:value={sl.connections} /><i></i></span></label>
                <div class="row"><label class="txt" for="sf{i}"><b>Folder</b><small>A name alone is inside the download folder</small></label>
                  <span class="path"><input id="sf{i}" bind:value={sl.folder} placeholder="Same as other downloads" spellcheck="false" /><button class="ghost" onclick={async () => { const p = await browse(sl.folder); if (p) sl.folder = p; }}>Browse</button></span></div>
                <label class="row">{@render words("User-Agent", "")}<input class="long" bind:value={sl.user_agent} placeholder="The browser's" spellcheck="false" /></label>
              </div>
            {/each}
            <button class="ghost add" onclick={() => draft && (draft.site_limits = [...draft.site_limits, { host: "", kib: 0, connections: 0, user_agent: "", folder: "" }])}><Icon name="plus" size={15} />Add a site</button>
            <p class="note">To leave a site's downloads to the browser, or hide its video button, use the browser extension's options</p>
          </section>
        {:else if setTab === "rules"}
          <section>
            <h3>New links</h3>
            <p class="note">Checked from top to bottom. The first rule that matches the site and the file name wins</p>
            {#each draft.rules as r, i (i)}
              <div class="item line">
                <input class="switch" type="checkbox" role="switch" bind:checked={r.enabled} aria-label="Rule on" />
                <input bind:value={r.host} placeholder="Any site" spellcheck="false" aria-label="Site" />
                <input bind:value={r.name} placeholder="Name, like *.nfo" spellcheck="false" aria-label="File name pattern" />
                <select bind:value={r.action} aria-label="What to do"><option value="folder">Save in</option><option value="paused">Add paused</option><option value="skip">Don't add</option></select>
                {#if r.action === "folder"}<input bind:value={r.folder} placeholder="Folder" spellcheck="false" aria-label="Folder" />{/if}
                {@render bin("Remove rule", () => draft && (draft.rules = draft.rules.filter((_, k) => k !== i)))}
              </div>
            {/each}
            <button class="ghost add" onclick={() => draft && (draft.rules = [...draft.rules, { enabled: true, host: "", name: "", action: "folder", folder: "" }])}><Icon name="plus" size={15} />Add a rule</button>
          </section>
          <section>
            <h3>Convert when finished</h3>
            <p class="note">Videos and songs from matching sites are converted into a new file beside the original</p>
            {#each draft.auto_convert as ac, i (i)}
              <div class="item line">
                <input class="switch" type="checkbox" role="switch" bind:checked={ac.enabled} aria-label="On" />
                <input bind:value={ac.host} placeholder="Any site" spellcheck="false" aria-label="Site" />
                <select bind:value={ac.category} aria-label="Type"><option value="">Video and music</option><option value="video">Video</option><option value="music">Music</option></select>
                <select bind:value={ac.preset} aria-label="Convert to"><option value="mp3">MP3</option><option value="m4a">M4A</option><option value="flac">FLAC</option><option value="mp4-copy">MP4, same quality</option><option value="mp4">MP4</option><option value="mp4-720">MP4 720p</option><option value="gif">GIF</option></select>
                <label class="tick"><input type="checkbox" bind:checked={ac.delete_original} />Delete original</label>
                {@render bin("Remove", () => draft && (draft.auto_convert = draft.auto_convert.filter((_, k) => k !== i)))}
              </div>
            {/each}
            <button class="ghost add" onclick={() => draft && (draft.auto_convert = [...draft.auto_convert, { enabled: true, host: "", category: "", preset: "mp3", delete_original: false }])}><Icon name="plus" size={15} />Add a conversion</button>
          </section>
        {:else if setTab === "torrents"}
          <section>
            <h3>Torrents</h3>
            {@render toggle("handle_torrents", "Open magnet links and .torrent files here")}
            {@render num("torrent_down_kib", "Download limit", "All torrents together, 0 for none", "KB/s")}
            {@render num("torrent_up_kib", "Upload limit", "All torrents together, 0 for none", "KB/s")}
            {@render toggle("seed_when_done", "Keep sharing after they finish")}
            {#if draft.seed_when_done}
              {@render num("seed_ratio", "Stop at ratio", "0 for never", "", 0, 9999, 0.1)}
              {@render num("seed_minutes", "Or after", "0 for never", "min")}
            {/if}
          </section>
          <section>
            <h3>Finding peers</h3>
            <p class="note">Changes here apply from the next start</p>
            {@render num("torrent_port", "Listening port", "0 picks one at each start", "", 0, 65535)}
            {@render toggle("torrent_dht", "Find peers without trackers", "DHT")}
            <label class="row tall">{@render words("Trackers to add to every torrent", "One per line, for new torrents. Private ones keep only their own")}<textarea rows="2" bind:value={draft.extra_trackers} placeholder="udp://tracker.opentrackr.org:1337/announce" spellcheck="false"></textarea></label>
            {@render toggle("torrent_upnp", "Ask the router to open the port", "UPnP")}
            <div class="row"><label class="txt" for="bl"><b>IP blocklist</b><small>P2P or eMule .dat file, gzipped is fine</small></label>
              <span class="path"><input id="bl" bind:value={draft.torrent_blocklist} placeholder="None" spellcheck="false" /><button class="ghost" onclick={async () => { const f = await pickFile("Blocklist", ["p2p", "dat", "txt", "gz"]); if (f && draft) draft.torrent_blocklist = f; }}>Browse</button></span></div>
            <div class="row"><span class="txt"><b>Can peers reach me?</b>{#if portSaid}<small class:ok={portSaid.startsWith("Yes")} class:bad={portSaid.startsWith("No")} role="status">{portSaid}</small>{/if}</span>
              <button class="ghost" onclick={checkPort} disabled={portBusy}>{portBusy ? "Checking…" : "Check"}</button></div>
          </section>
          <section>
            <h3>RSS feeds</h3>
            <p class="note">New items whose title has all the words are added as torrents. A feed's first check only marks what is already there</p>
            {#each draft.feeds as f, i (i)}
              <div class="item">
                <div class="line"><input class="switch" type="checkbox" role="switch" bind:checked={f.enabled} aria-label="Feed on" /><input bind:value={f.name} placeholder="Name" aria-label="Feed name" /><input bind:value={f.url} placeholder="https://…/rss" spellcheck="false" aria-label="Feed address" />{@render bin("Remove feed", () => draft && (draft.feeds = draft.feeds.filter((_, k) => k !== i)))}</div>
                <div class="line"><input bind:value={f.filter} placeholder="Must have (words, * ok)" spellcheck="false" aria-label="Words the title must have" /><input bind:value={f.exclude} placeholder="Must not have" spellcheck="false" aria-label="Words the title must not have" /></div>
                <div class="line"><input bind:value={f.folder} placeholder="The download folder" spellcheck="false" aria-label="Folder" /><button class="ghost" onclick={() => previewFeedItems(f.url, f.filter, f.exclude)}>Preview</button></div>
              </div>
            {/each}
            {#if feedPreview}
              <div class="feed-preview">
                <b>{feedPreview.length} items{feedPreview.length ? `, ${feedPreview.filter((x) => x.match).length} match` : ""}</b>
                {#each feedPreview.slice(0, 12) as it (it.guid)}<div class:muted={!it.match}>{it.match ? "✓" : "·"} {it.title}</div>{/each}
              </div>
            {/if}
            <button class="ghost add" onclick={() => draft && (draft.feeds = [...draft.feeds, { url: "", name: "", filter: "", exclude: "", folder: "", enabled: true }])}><Icon name="plus" size={15} />Add a feed</button>
            {#if draft.feeds.length}{@render num("rss_minutes", "Check every", "", "min", 5)}{/if}
          </section>
          <section>
            <h3>Make a .torrent</h3>
            <div class="row"><label class="txt" for="cts"><b>File or folder to share</b></label>
              <span class="path"><input id="cts" bind:value={ctSource} spellcheck="false" /><button class="ghost" onclick={async () => { const f = await pickFile("File", ["*"]); if (f) ctSource = f; }}>File</button><button class="ghost" onclick={async () => { const f = await browse(""); if (f) ctSource = f; }}>Folder</button></span></div>
            <label class="row tall">{@render words("Trackers", "One per line")}<textarea rows="2" bind:value={ctTrackers} placeholder="udp://tracker.opentrackr.org:1337/announce" spellcheck="false"></textarea></label>
            <label class="row">{@render words("Share it now", "")}<input class="switch" type="checkbox" role="switch" bind:checked={ctSeed} /></label>
            <button class="ghost add" disabled={!ctSource.trim() || ctBusy} onclick={makeTorrent}>{ctBusy ? "Making…" : "Make .torrent"}</button>
            {#if ctSaid}<p class="note mono" role="status">{ctSaid}</p>{/if}
          </section>
        {:else if setTab === "accounts"}
          <section>
            <p class="note">With a Real-Debrid, AllDebrid or Premiumize account, links from file hosts such as 1fichier and Rapidgator download at full speed. Without one, those hosts open in a browser window where you wait and solve their captcha, and the file is taken from there</p>
            {#each accounts as a (a.id)}
              <div class="row"><span class="txt"><b>{a.service}</b><small>{a.user}</small></span><button class="ghost" onclick={async () => { try { await api.removeAccount(a.id); accounts = accounts.filter((x) => x.id !== a.id); } catch (e) { say(String(e), true); } }}>Remove</button></div>
            {/each}
          </section>
          <section>
            <h3>Add an account</h3>
            <label class="row">{@render words("Service", "")}<select bind:value={accService}><option>Real-Debrid</option><option>AllDebrid</option><option>Premiumize</option></select></label>
            <div class="row"><label class="txt" for="akey"><b>API key</b><small>Kept in Windows Credential Manager</small></label>
              <span class="path"><input id="akey" type="password" bind:value={accKey} autocomplete="off" /><button class="ghost" onclick={addAccount} disabled={accBusy || !accKey.trim()}>{accBusy ? "Checking…" : "Add"}</button></span></div>
            <button class="linkish" onclick={() => run(api.openWeb(KEY_PAGES[accService]))}>Find my {accService} API key</button>
          </section>
        {:else if setTab === "remote"}
          <section>
            {@render toggle("remote_on", "Control downloads from my phone", "Over the home Wi-Fi, for paired phones only")}
            {#if remote && draft.remote_on}
              <div class="row"><span class="txt"><b>Pair a phone</b><small>Save first, then pair. Status: {remote.status}</small></span><button class="ghost" onclick={async () => { pairCode = await api.remotePair(); remote = await api.remoteInfo(); }}>Pair</button></div>
              {#each remote.urls as u (u)}<p class="note mono">{u}</p>{/each}
              {#if pairCode}<p class="code">Open the address above on your phone and enter <b>{pairCode}</b> (works once, for a few minutes). Accept the certificate warning the first time: Ultimate Download Manager made its own certificate.</p>{/if}
              {#each remote.devices as [id, name] (id)}
                <div class="row"><span class="txt"><b>{name}</b></span><button class="ghost" onclick={async () => { await api.remoteForget(id); remote = await api.remoteInfo(); }}>Forget</button></div>
              {/each}
            {/if}
          </section>
        {:else if setTab === "app"}
          <section>
            <h3>Windows</h3>
            {@render toggle("autostart", "Start with Windows", "Hidden beside the clock")}
            {@render toggle("close_to_tray", "Keep running when the window is closed")}
            {@render toggle("txt_menu", "Add to the right-click menu of text files", "Downloads the links inside")}
          </section>
          <section>
            <h3>Updates</h3>
            {@render toggle("check_updates", "Look for updates when the app starts")}
            <div class="row"><span class="txt"><b>Ultimate Download Manager</b>{#if updateMsg}<small role="status">{updateMsg}</small>{/if}</span>
              <span class="btns"><button class="ghost" onclick={checkUpdate}>Check now</button>{#if update}<button class="primary" onclick={installUpdate}>Install {update.version}</button>{/if}</span></div>
            <label class="row">{@render words("Releases repository", "On GitHub, public")}<input class="long" bind:value={draft.update_repo} placeholder="name/repository" spellcheck="false" /></label>
            <div class="row"><span class="txt"><b>Video tools</b><small>yt-dlp {toolVersions?.ytdlp ?? "not installed"}, FFmpeg {toolVersions?.ffmpeg ?? "not installed"}</small></span>
              <button class="ghost" onclick={installTools} disabled={installing}>{installing ? "Installing…" : toolVersions?.ytdlp ? "Update" : "Install"}</button></div>
          </section>
          <section>
            <h3>Backup and reports</h3>
            <div class="row">{@render words("Settings and unfinished downloads", "")}<span class="btns"><button class="ghost" onclick={doExport}>Save a copy</button><button class="ghost" onclick={doImport}>Restore</button></span></div>
            <div class="row">{@render words("Crash reports", "Saved on this computer only, never sent")}<button class="ghost" onclick={() => api.openCrashReports().catch((e) => say(String(e), true))}>Open folder</button></div>
            <div class="row">{@render words("Diagnostics for a bug report", "Logs and settings in one .zip, without your user name, passwords or logins. The logs still name the sites you downloaded from")}<button class="ghost" onclick={doDiagnostics}>Export</button></div>
          </section>
        {/if}
      </div>
      <footer><button class="ghost" onclick={() => onclose()}>Cancel</button><button class="primary" onclick={saveSettings}>Save</button></footer>
    </div>
  </div>
{/if}

<style>
  .settings.dialog { top: 50%; translate: 0 -50%; width: min(940px, calc(100vw - 32px)); height: min(700px, calc(100vh - 48px)); max-height: none; padding: 0; gap: 0; display: grid; grid-template: minmax(0, 1fr) / 212px minmax(0, 1fr); overflow: hidden; }
  .set-nav { background: var(--rail); border-right: 1px solid var(--line); padding: 20px 10px 12px; display: flex; flex-direction: column; gap: 2px; overflow: auto; }
  .set-nav h2 { padding: 0 10px 14px; }
  .set-nav button { flex: none; display: flex; align-items: center; gap: 11px; height: 36px; padding: 0 10px; border: 0; border-radius: 8px; background: none; color: var(--text-2); font-size: 14px; text-align: left; }
  .set-nav button.gap { margin-top: 14px; }
  .set-nav button:hover { background: var(--card-hover); color: var(--text); }
  .set-nav button.on { background: var(--sel); color: var(--text); }
  .set-main { display: grid; grid-template-rows: auto minmax(0, 1fr) auto; min-width: 0; min-height: 0; }
  header { display: flex; justify-content: space-between; align-items: center; padding: 16px 16px 12px 28px; }
  .set-pane { overflow: auto; padding: 0 28px 24px; scrollbar-gutter: stable; }
  footer { display: flex; justify-content: flex-end; gap: 8px; padding: 12px 28px; border-top: 1px solid var(--line); }

  section + section { margin-top: 28px; }
  .set-pane h3 { margin: 0 0 4px; font-size: 15px; }
  .set-pane .note { padding: 2px 0 10px; line-height: 1.5; max-width: 66ch; }
  .set-pane .note + .note { padding-top: 0; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 24px; min-height: 48px; padding: 7px 0; margin: 0; border-bottom: 1px solid var(--line); color: var(--text-2); font-size: 14px; }
  section > .row:last-child { border-bottom: 0; }
  .row.off { opacity: 0.5; }
  .row.tall { flex-direction: column; align-items: stretch; gap: 8px; padding: 12px 0; }
  .txt { display: flex; flex-direction: column; gap: 1px; min-width: 0; margin: 0; }
  .txt b { font-weight: 500; font-size: 14px; color: var(--text); }
  .txt small { font-size: 12.5px; line-height: 1.45; color: var(--muted); max-width: 52ch; overflow-wrap: anywhere; }
  .txt small.ok { color: var(--up); }
  .txt small.bad { color: var(--down); }
  .row > :not(.txt) { flex: none; }
  .row.tall > :not(.txt) { width: 100%; }

  /* The controls: one height, as wide as what goes in them. */
  .settings .set-pane input:not([type="checkbox"]):not([type="radio"]), .settings .set-pane select { height: 34px; padding: 0 10px; border-radius: 8px; font-size: 13.5px; }
  .settings .set-pane input:focus-visible, .settings .set-pane select:focus-visible, .settings .set-pane textarea:focus-visible { border-color: var(--hero); }
  .settings .row > select { width: 250px; }
  .settings .set-pane .row > input.mid { width: 210px; }
  .settings .set-pane .row > input.long { width: 300px; }
  .path { display: flex; gap: 8px; width: 380px; }
  .path input { flex: 1; min-width: 0; }
  .btns { display: flex; gap: 8px; }
  .set-pane .ghost, .set-pane .primary { height: 34px; padding: 0 14px; border-radius: 8px; font-size: 13.5px; }
  .set-pane .add { display: inline-flex; align-items: center; gap: 6px; margin-top: 10px; }
  .add + .note { margin-top: 12px; }
  .linkish { margin-top: 8px; }

  .num { display: flex; align-items: center; gap: 8px; color: var(--muted); font-size: 13px; }
  .settings .set-pane .num input:not([type="checkbox"]):not([type="radio"]) { width: 84px; text-align: right; }
  .num input::-webkit-inner-spin-button { display: none; }
  .num i { font-style: normal; white-space: nowrap; }
  .num i:empty { display: none; }
  .times { display: flex; align-items: center; gap: 8px; color: var(--muted); font-size: 13px; }
  .settings .set-pane .times input:not([type="checkbox"]):not([type="radio"]) { width: 126px; }

  .switch { appearance: none; flex: none; width: 38px; height: 22px; margin: 0; border-radius: 11px; background: var(--line3); position: relative; cursor: pointer; transition: background-color var(--t-fast) var(--ease); }
  .switch::after { content: ""; position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: var(--text); transition: transform var(--t-fast) var(--ease); }
  .switch:checked { background: var(--hero); }
  .switch:checked::after { background: var(--hero-text); transform: translateX(16px); }
  .switch:focus-visible { outline: 2px solid var(--text); outline-offset: 2px; }
  .switch:disabled { cursor: not-allowed; }

  .seg, .days { display: flex; padding: 3px; gap: 2px; border-radius: 9px; background: var(--field); border: 1px solid var(--line2); }
  .seg label, .days label { position: relative; margin: 0; height: 28px; padding: 0 12px; display: flex; align-items: center; border-radius: 6px; color: var(--muted); font-size: 13.5px; cursor: pointer; }
  .days label { padding: 0 9px; }
  .seg input, .days input, .looks input { position: absolute; opacity: 0; width: 0; height: 0; }
  .seg label:hover, .days label:hover { color: var(--text); }
  .seg label.on, .days label.on { background: var(--sel); color: var(--text); }
  .seg label:has(:focus-visible), .days label:has(:focus-visible), .looks label:has(:focus-visible) .mini { outline: 2px solid var(--text); outline-offset: 1px; }

  /* A queue, a site, a rule, a feed. */
  .item { display: flex; flex-direction: column; gap: 8px; padding: 10px 0; border-bottom: 1px solid var(--line); }
  .line { display: flex; flex-direction: row; align-items: center; gap: 8px; }
  .settings .set-pane .line > input:not(.switch), .settings .set-pane .line > select { flex: 1 1 0; width: 0; min-width: 0; }
  .item > .row:last-child { border-bottom: 0; }
  .item > .row { padding: 2px 0; min-height: 40px; }
  .tick { display: flex; align-items: center; gap: 7px; margin: 0; white-space: nowrap; color: var(--text-2); }

  .looks { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 12px; padding-top: 6px; }
  .looks label { position: relative; margin: 0; display: flex; flex-direction: column; cursor: pointer; }
  .looks b { margin-top: 8px; font-weight: 500; font-size: 13.5px; color: var(--text); }
  .looks small { font-size: 12px; color: var(--muted); line-height: 1.35; }
  /* The main window in small: its menu, two covers, the bar. */
  .mini { position: relative; display: block; aspect-ratio: 3 / 2; border-radius: 8px; background: var(--b); overflow: hidden; box-shadow: 0 0 0 1px var(--line2); }
  .mini i { position: absolute; inset: 0 auto 0 0; width: 24%; background: var(--r); }
  .mini u { position: absolute; top: 18%; left: 33%; width: 26%; height: 34%; border-radius: 3px; background: var(--l); }
  .mini u + u { left: 65%; }
  .mini s { position: absolute; left: 33%; bottom: 16%; width: 40%; height: 5px; border-radius: 3px; background: var(--h); }
  .mini.half::after { content: ""; position: absolute; inset: 0; clip-path: polygon(100% 0, 100% 100%, 0 100%); background: #f6f6f7; }
  .looks label:hover .mini { box-shadow: 0 0 0 1px var(--muted); }
  .looks label.on .mini { box-shadow: 0 0 0 2px var(--card), 0 0 0 4px var(--hero); }

  .accents { display: flex; align-items: center; gap: 7px; }
  .sw { width: 22px; height: 22px; padding: 0; border: 0; border-radius: 50%; background: var(--sw); }
  .sw.on { box-shadow: 0 0 0 2px var(--card), 0 0 0 4px var(--text); }
  .sw.mine { position: relative; display: grid; place-items: center; background: var(--sw, var(--field)); border: 1px solid var(--line2); color: var(--text-2); }
  .sw.mine input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: pointer; }
  .sw.mine:focus-within { outline: 2px solid var(--focus); outline-offset: 2px; }
  .sw.own { width: auto; height: 28px; padding: 0 11px; margin-right: 3px; border-radius: 14px; background: var(--field); border: 1px solid var(--line2); color: var(--text-2); font-size: 12.5px; }
  .feed-preview { font-size: 12.5px; padding: 10px 12px; margin-top: 10px; border-radius: 8px; background: var(--card-hover); display: flex; flex-direction: column; gap: 2px; max-height: 200px; overflow: auto; }

  @media (max-width: 1000px) { .path { width: 320px; } .settings .row > select { width: 210px; } }
</style>
