function escapeHtml(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function safeJsonForScript(obj) {
  return JSON.stringify(obj).replace(/</g, "\\u003c");
}

const BASE_CSS = `
  :root {
    --font-sans: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", Roboto, sans-serif;
    --font-mono: ui-monospace, "Cascadia Code", "SFMono-Regular", Menlo, Consolas, monospace;
    --accent: #6e56cf;
    --accent-hover: #7c66dc;
    --danger: #d93f46;
    --r-sm: 10px;
    --r-md: 16px;
    --r-lg: 22px;
  }
  [data-theme="light"] {
    --bg: #f6f6f4;
    --surface: #ffffff;
    --surface-subtle: #eeeeea;
    --surface-hover: #fafaf9;
    --border: rgba(20, 20, 19, 0.09);
    --border-strong: rgba(20, 20, 19, 0.16);
    --text: #161614;
    --text-2: #5c5c57;
    --text-3: #878780;
    --shadow-card: 0 1px 2px rgba(0, 0, 0, 0.04), 0 0 0 1px rgba(20, 20, 19, 0.07);
    --shadow-card-hover: 0 4px 12px rgba(0, 0, 0, 0.07), 0 0 0 1px rgba(20, 20, 19, 0.12);
    --shadow-drawer: -12px 0 36px rgba(0, 0, 0, 0.12);
    --scrim: rgba(15, 15, 14, 0.28);
    --code-bg: #f1f1ee;
    --media-bg: #111214;
    --drop-bg: rgba(110, 86, 207, 0.07);
  }
  [data-theme="dark"] {
    --bg: #0f1011;
    --surface: #18191b;
    --surface-subtle: #131416;
    --surface-hover: #1e2023;
    --border: rgba(255, 255, 255, 0.08);
    --border-strong: rgba(255, 255, 255, 0.15);
    --text: #ededec;
    --text-2: #9b9da3;
    --text-3: #6c6f77;
    --shadow-card: 0 1px 2px rgba(0, 0, 0, 0.28), 0 0 0 1px rgba(255, 255, 255, 0.07);
    --shadow-card-hover: 0 6px 18px rgba(0, 0, 0, 0.42), 0 0 0 1px rgba(255, 255, 255, 0.14);
    --shadow-drawer: -16px 0 44px rgba(0, 0, 0, 0.55);
    --scrim: rgba(0, 0, 0, 0.52);
    --code-bg: #121315;
    --media-bg: #08090a;
    --drop-bg: rgba(110, 86, 207, 0.12);
  }
  * { box-sizing: border-box; }
  html, body { margin: 0; padding: 0; min-height: 100%; }
  body {
    background: var(--bg);
    color: var(--text);
    font: 13.5px/1.5 var(--font-sans);
    -webkit-font-smoothing: antialiased;
    transition: background 140ms ease, color 140ms ease;
  }
  button, select { font: inherit; color: inherit; }
  code, pre { font-family: var(--font-mono); }
  a { color: inherit; }
  .topbar {
    position: sticky; top: 0; z-index: 20; height: 54px; padding: 0 24px;
    background: var(--bg); border-bottom: 1px solid var(--border);
    display: flex; align-items: center; justify-content: space-between; gap: 16px;
  }
  .topbar-left { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .back-link { font-size: 12.5px; color: var(--text-2); text-decoration: none; }
  .back-link:hover { color: var(--text); }
  .pr-num { font-family: var(--font-mono); font-size: 12.5px; color: var(--text-2); }
  .topbar h1 {
    margin: 0; font-size: 14.5px; font-weight: 600; letter-spacing: -0.015em;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .meta-group {
    display: flex; align-items: center; gap: 14px; margin-left: 8px;
    font-size: 12.5px; color: var(--text-2); white-space: nowrap;
  }
  @media (max-width: 860px) { .meta-group { display: none; } }
  .topbar-right { display: flex; align-items: center; gap: 12px; flex-shrink: 0; }
  .tally { display: flex; gap: 14px; font-size: 12.5px; color: var(--text-2); font-variant-numeric: tabular-nums; }
  @media (max-width: 640px) { .tally { display: none; } }
  .seg {
    display: inline-flex; padding: 2px; border-radius: var(--r-sm); corner-shape: squircle;
    background: var(--surface-subtle); border: 1px solid var(--border);
  }
  .seg button {
    border: 0; background: transparent; color: var(--text-2);
    padding: 4px 10px; border-radius: 7px; corner-shape: squircle;
    font-size: 12px; font-weight: 500; cursor: pointer;
  }
  .seg button.active { background: var(--surface); color: var(--text); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.12); }
  .icon-btn {
    width: 32px; height: 32px; border-radius: var(--r-sm); corner-shape: squircle;
    border: 1px solid var(--border); background: var(--surface); color: var(--text-2);
    display: grid; place-items: center; cursor: pointer;
  }
  .icon-btn:hover { border-color: var(--border-strong); color: var(--text); }
  .board-wrap { max-width: 1380px; margin: 0 auto; padding: 24px 24px 64px; }
  .board { display: grid; grid-template-columns: repeat(3, minmax(280px, 1fr)); gap: 18px; align-items: start; }
  @media (max-width: 940px) { .board { grid-template-columns: 1fr; } }
  .col {
    background: var(--surface-subtle); border-radius: var(--r-lg); corner-shape: squircle;
    padding: 12px; border: 1px solid var(--border); min-height: 220px;
    transition: background 120ms ease, border-color 120ms ease;
  }
  .col.drag-over { background: var(--drop-bg); border-color: var(--accent); }
  .col-head { display: flex; align-items: center; justify-content: space-between; padding: 4px 6px 12px; }
  .col-title { font-size: 13px; font-weight: 600; letter-spacing: -0.01em; }
  .col-count { font-size: 12px; color: var(--text-3); font-variant-numeric: tabular-nums; }
  .card {
    background: var(--surface); border-radius: var(--r-md); corner-shape: squircle;
    padding: 14px 15px; margin-bottom: 10px; box-shadow: var(--shadow-card);
    cursor: grab; transition: box-shadow 140ms ease, opacity 120ms ease;
  }
  .card:active { cursor: grabbing; }
  .card.dragging { opacity: 0.45; }
  .card:last-child { margin-bottom: 0; }
  .card:hover { background: var(--surface-hover); box-shadow: var(--shadow-card-hover); }
  .card.selected { box-shadow: 0 0 0 1.5px var(--accent), var(--shadow-card-hover); }
  .card-title { font-size: 13.5px; font-weight: 550; line-height: 1.4; margin: 0 0 6px; }
  .card-note {
    font-size: 12.5px; color: var(--text-2); line-height: 1.45;
    display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
  }
  .card-foot {
    margin-top: 10px; display: flex; align-items: center; justify-content: space-between;
    font-size: 11.5px; color: var(--text-3);
  }
  .sev-text { font-weight: 500; }
  .sev-blocker { color: var(--danger); }
  .media-chip { display: inline-flex; align-items: center; gap: 4px; font-variant-numeric: tabular-nums; }
  .table-wrap { max-width: 1120px; margin: 0 auto; padding: 24px 24px 64px; }
  .table-card {
    background: var(--surface); border-radius: var(--r-md); corner-shape: squircle;
    box-shadow: var(--shadow-card); overflow-x: auto;
  }
  table { width: 100%; border-collapse: collapse; font-variant-numeric: tabular-nums; }
  th {
    text-align: left; font-size: 12px; font-weight: 500; color: var(--text-3);
    padding: 12px 16px; border-bottom: 1px solid var(--border);
  }
  td { padding: 12px 16px; border-bottom: 1px solid var(--border); vertical-align: middle; }
  tbody tr:last-child td { border-bottom: 0; }
  tbody tr { cursor: pointer; }
  tbody tr:hover { background: var(--surface-hover); }
  tbody tr.selected { background: var(--surface-subtle); }
  .scrim {
    position: fixed; inset: 0; background: var(--scrim); z-index: 40;
    opacity: 0; pointer-events: none; transition: opacity 135ms ease;
  }
  .scrim.open { opacity: 1; pointer-events: auto; }
  .drawer {
    position: fixed; top: 0; right: 0; bottom: 0; width: min(580px, 95vw);
    background: var(--surface); border-left: 1px solid var(--border);
    box-shadow: var(--shadow-drawer); z-index: 50; display: flex; flex-direction: column;
    transform: translateX(100%); transition: transform 135ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .drawer.open { transform: translateX(0); transition: transform 180ms cubic-bezier(0.2, 0.8, 0.2, 1); }
  .drawer-head {
    padding: 14px 20px; border-bottom: 1px solid var(--border);
    display: flex; align-items: center; justify-content: space-between; gap: 12px;
  }
  .drawer-head-left { display: flex; align-items: center; gap: 10px; font-size: 12.5px; color: var(--text-2); }
  .col-select {
    background: var(--surface-subtle); border: 1px solid var(--border);
    border-radius: var(--r-sm); corner-shape: squircle; padding: 4px 8px; font-size: 12px; cursor: pointer;
  }
  .drawer-body { flex: 1; overflow-y: auto; padding: 22px 24px 28px; }
  .drawer-title { margin: 0 0 18px; font-size: 18px; font-weight: 600; line-height: 1.3; letter-spacing: -0.02em; }
  .media-stage {
    background: var(--media-bg); border-radius: var(--r-md); corner-shape: squircle;
    overflow: hidden; border: 1px solid var(--border); margin-bottom: 20px;
  }
  .media-stage video, .media-stage img { width: 100%; display: block; max-height: 360px; object-fit: contain; background: #000; }
  .media-caption {
    padding: 8px 12px; display: flex; justify-content: space-between; align-items: center;
    font-size: 12px; color: #9b9da3; border-top: 1px solid rgba(255, 255, 255, 0.07);
  }
  .diff-grid {
    display: grid; grid-template-columns: 1fr 1fr; gap: 16px; padding: 16px 0;
    border-top: 1px solid var(--border); border-bottom: 1px solid var(--border); margin-bottom: 18px;
  }
  @media (max-width: 520px) { .diff-grid { grid-template-columns: 1fr; } }
  .field-label { font-size: 11.5px; font-weight: 500; color: var(--text-3); margin-bottom: 5px; }
  .field-val { font-size: 13.5px; line-height: 1.5; }
  .section { margin-bottom: 18px; }
  .steps { margin: 6px 0 0 18px; padding: 0; }
  .steps li { margin-bottom: 4px; }
  .log-box {
    margin: 6px 0 0; padding: 11px 13px; border-radius: var(--r-sm); corner-shape: squircle;
    background: var(--code-bg); border: 1px solid var(--border); font-size: 12px;
    line-height: 1.5; color: var(--text-2); overflow-x: auto;
  }
  .drawer-foot {
    padding: 14px 20px; border-top: 1px solid var(--border);
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
  }
  .btn {
    display: inline-flex; align-items: center; gap: 7px; padding: 7px 13px;
    border-radius: var(--r-sm); corner-shape: squircle; font-size: 13px; font-weight: 500;
    cursor: pointer; text-decoration: none; border: 1px solid var(--border-strong);
    background: var(--surface); color: var(--text);
  }
  .btn:hover { background: var(--surface-hover); }
  .btn-primary { background: var(--accent); border-color: var(--accent); color: #fff; }
  .btn-primary:hover { background: var(--accent-hover); border-color: var(--accent-hover); }
  .empty-state {
    background: var(--surface); border-radius: var(--r-md); corner-shape: squircle;
    box-shadow: var(--shadow-card); padding: 40px 24px; text-align: center; color: var(--text-2);
  }
`;

const THEME_INIT_SCRIPT = `
  const savedTheme = localStorage.getItem("qa_theme");
  const initialTheme = savedTheme || (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
  document.documentElement.setAttribute("data-theme", initialTheme);
`;

export function renderIndexPage(reports) {
  return `<!doctype html>
<html lang="en" data-theme="dark">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Stremio Lightning QA Reports</title>
<link rel="icon" type="image/png" href="/favicon.png">
<style>${BASE_CSS}
  .idx-controls {
    display: flex; align-items: center; justify-content: space-between;
    gap: 12px; flex-wrap: wrap; margin-bottom: 16px;
  }
  .search-input {
    width: min(320px, 100%);
    padding: 7px 12px;
    border-radius: var(--r-sm); corner-shape: squircle;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 13px;
    outline: none;
  }
  .search-input::placeholder { color: var(--text-3); }
  .search-input:focus { border-color: var(--accent); }
  .del-btn {
    width: 28px; height: 28px; border-radius: 8px; corner-shape: squircle;
    border: 1px solid transparent; background: transparent; color: var(--text-3);
    display: inline-grid; place-items: center; cursor: pointer;
  }
  .del-btn:hover { color: var(--danger); border-color: var(--border); background: var(--surface-subtle); }
</style>
<script>${THEME_INIT_SCRIPT}</script>
</head>
<body>
<header class="topbar">
  <div class="topbar-left">
    <h1>Stremio Lightning QA Reports</h1>
  </div>
  <div class="topbar-right">
    <button class="icon-btn" id="theme-toggle" title="Toggle light and dark theme" aria-label="Toggle theme"></button>
  </div>
</header>
<main class="table-wrap">
  <div class="idx-controls">
    <input class="search-input" id="search" type="search" placeholder="Search PR, feature, commit, or OS">
    <div class="seg" role="tablist" aria-label="Filter runs">
      <button id="f-all" class="active" role="tab">All</button>
      <button id="f-open" role="tab">Open</button>
    </div>
  </div>
  <div id="runs-root"></div>
</main>
<script>
  let RUNS = ${safeJsonForScript(reports || [])};
  const state = { filter: "all", query: "" };
  const SUN = '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>';
  const MOON = '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>';
  const TRASH = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M8 6V4h8v2"/><path d="M19 6l-1 14H6L5 6"/></svg>';

  function esc(s) {
    return String(s ?? "").replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;");
  }

  async function deleteRun(id, label) {
    if (!confirm("Delete QA report " + label + " and its uploaded media?")) return;
    const sendDel = (token) => {
      const headers = {};
      if (token) headers["Authorization"] = "Bearer " + token;
      return fetch("/api/reports/" + encodeURIComponent(id), { method: "DELETE", headers });
    };
    let token = localStorage.getItem("qa_api_token") || "";
    let res = await sendDel(token);
    if (res.status === 401) {
      const entered = prompt("Enter QA API token to delete this report:");
      if (entered) {
        localStorage.setItem("qa_api_token", entered.trim());
        res = await sendDel(entered.trim());
      }
    }
    if (!res.ok) {
      alert("Could not delete report (status " + res.status + ").");
      return;
    }
    RUNS = RUNS.filter(r => r.id !== id);
    renderRuns();
  }

  function renderRuns() {
    document.getElementById("f-all").classList.toggle("active", state.filter === "all");
    document.getElementById("f-open").classList.toggle("active", state.filter === "open");
    const q = state.query.trim().toLowerCase();
    const filtered = RUNS.filter(r => {
      if (state.filter === "open" && !(r.needsFix > 0)) return false;
      if (!q) return true;
      const hay = ("#" + (r.pr || "") + " " + (r.feature || "") + " " + (r.commit || "") + " " + (r.os || "") + " " + (r.id || "")).toLowerCase();
      return hay.includes(q);
    });
    const root = document.getElementById("runs-root");
    if (!filtered.length) {
      root.innerHTML = '<div class="empty-state">' + (RUNS.length ? 'No matching QA reports.' : 'No QA reports uploaded yet.') + '</div>';
      return;
    }
    root.innerHTML = '<div class="table-card"><table><thead><tr>' +
      '<th style="width:90px">PR</th><th>Feature</th><th style="width:100px">Commit</th>' +
      '<th>Environment</th><th style="width:110px">Date</th><th style="width:95px">Open</th>' +
      '<th style="width:95px">Passed</th><th style="width:48px"></th>' +
    '</tr></thead><tbody>' + filtered.map(r => {
      const prLabel = r.pr ? "#" + r.pr : r.id;
      return '<tr data-href="/r/' + encodeURIComponent(r.id) + '">' +
        '<td><code>' + esc(prLabel) + '</code></td>' +
        '<td style="font-weight:550">' + esc(r.feature) + '</td>' +
        '<td><code>' + esc(r.commit || "") + '</code></td>' +
        '<td style="color:var(--text-2)">' + esc(r.os || "") + '</td>' +
        '<td style="color:var(--text-2)">' + esc(r.date || "") + '</td>' +
        '<td>' + (r.needsFix > 0 ? '<span class="sev-text sev-blocker">' + r.needsFix + ' to fix</span>' : '<span style="color:var(--text-2)">0 to fix</span>') + '</td>' +
        '<td style="color:var(--text-2)">' + r.passed + ' passed</td>' +
        '<td style="text-align:right"><button class="del-btn" data-del="' + esc(r.id) + '" data-lbl="' + esc(prLabel + " " + r.feature) + '" title="Delete report" aria-label="Delete report">' + TRASH + '</button></td>' +
      '</tr>';
    }).join("") + '</tbody></table></div>';

    root.querySelectorAll("tr[data-href]").forEach(tr => {
      tr.onclick = () => { location.href = tr.dataset.href; };
    });
    root.querySelectorAll("button[data-del]").forEach(btn => {
      btn.onclick = (e) => {
        e.stopPropagation();
        deleteRun(btn.dataset.del, btn.dataset.lbl);
      };
    });
  }

  function syncIcon() {
    const t = document.documentElement.getAttribute("data-theme");
    document.getElementById("theme-toggle").innerHTML = t === "dark" ? SUN : MOON;
  }
  document.getElementById("theme-toggle").onclick = () => {
    const next = document.documentElement.getAttribute("data-theme") === "dark" ? "light" : "dark";
    document.documentElement.setAttribute("data-theme", next);
    localStorage.setItem("qa_theme", next);
    syncIcon();
  };
  document.getElementById("f-all").onclick = () => { state.filter = "all"; renderRuns(); };
  document.getElementById("f-open").onclick = () => { state.filter = "open"; renderRuns(); };
  document.getElementById("search").oninput = (e) => { state.query = e.target.value; renderRuns(); };
  syncIcon();
  renderRuns();
</script>
</body>
</html>`;
}

export function renderReportPage(report, githubRepo) {
  const titlePrefix = report.pr ? `PR #${report.pr} ` : "";
  return `<!doctype html>
<html lang="en" data-theme="dark">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>${escapeHtml(titlePrefix + report.feature)} QA Report</title>
<link rel="icon" type="image/png" href="/favicon.png">
<style>${BASE_CSS}</style>
<script>${THEME_INIT_SCRIPT}</script>
</head>
<body>
<header class="topbar">
  <div class="topbar-left">
    <a class="back-link" href="/">All runs</a>
    ${report.pr ? `<span class="pr-num">#${escapeHtml(report.pr)}</span>` : ""}
    <h1>${escapeHtml(report.feature)}</h1>
    <div class="meta-group">
      ${report.commit ? `<code>${escapeHtml(report.commit)}</code>` : ""}
      ${report.os ? `<span>${escapeHtml(report.os)}</span>` : ""}
      ${report.date ? `<span>${escapeHtml(report.date)}</span>` : ""}
    </div>
  </div>
  <div class="topbar-right">
    <div class="tally" id="tally"></div>
    <div class="seg" role="tablist" aria-label="View">
      <button id="v-board" class="active" role="tab">Board</button>
      <button id="v-table" role="tab">Table</button>
    </div>
    <button class="icon-btn" id="theme-toggle" title="Toggle light and dark theme" aria-label="Toggle theme"></button>
  </div>
</header>

<div id="view-root"></div>
<div class="scrim" id="scrim"></div>
<aside class="drawer" id="drawer" aria-label="Finding details"></aside>

<script>
const REPORT = ${safeJsonForScript(report)};
const GITHUB_REPO = ${safeJsonForScript(githubRepo || "https://github.com/stremio-lightning-app/stremio-lightning")};

const ICONS = {
  sun: '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>',
  moon: '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>',
  video: '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 4 20 12 6 20 6 4"/></svg>',
  image: '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/></svg>',
  close: '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18M6 6l12 12"/></svg>',
  external: '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6M10 14 21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>'
};

const COLUMNS = [
  { key: "needs-fix", label: "Needs fix" },
  { key: "fix-later", label: "Fix later" },
  { key: "passed", label: "Passed" }
];

const state = {
  view: "board",
  selectedId: location.hash ? location.hash.slice(1) : null,
  dragId: null
};

function esc(s) {
  return String(s ?? "").replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;");
}

function mediaUrl(file) {
  if (!file) return "";
  if (/^https?:\/\//.test(file)) return file;
  const clean = file.replace(/^\/+/, "");
  return "/media/" + encodeURIComponent(REPORT.id) + "/" + clean.split("/").map(encodeURIComponent).join("/");
}

function issueUrl(item) {
  const reportLink = location.origin + "/r/" + encodeURIComponent(REPORT.id) + "#" + encodeURIComponent(item.id);
  const title = "[QA] " + item.title;
  const labels = item.scope === "pre-existing" ? "bug,qa-finding" : "bug,qa-finding,ready-for-agent";
  const body = [
    "QA report: " + reportLink,
    (REPORT.pr ? "PR #" + REPORT.pr + " " : "") + (REPORT.commit ? "(" + REPORT.commit + ") " : "") + "| " + item.priority,
    item.mediaFile ? "Evidence: " + location.origin + mediaUrl(item.mediaFile) : "",
    "", "### Expected", item.expected || "",
    "", "### Actual", item.actual || "",
    "", "### Steps", ...(item.steps || []).map((s, i) => (i + 1) + ". " + s),
    "", "### Logs", "\x60\x60\x60text", item.logs || "No output emitted.", "\x60\x60\x60"
  ].filter((x, i, a) => x !== "" || a[i - 1] !== "").join("\n");
  return GITHUB_REPO + "/issues/new?title=" + encodeURIComponent(title) + "&labels=" + encodeURIComponent(labels) + "&body=" + encodeURIComponent(body);
}

async function moveItem(itemId, newCol) {
  const item = REPORT.items.find(i => i.id === itemId);
  if (!item || item.column === newCol) return;
  const prevCol = item.column;
  item.column = newCol;
  item.updatedBy = "human";
  render();

  const sendPatch = async (token) => {
    const headers = { "Content-Type": "application/json" };
    if (token) headers["Authorization"] = "Bearer " + token;
    return fetch("/api/reports/" + encodeURIComponent(REPORT.id) + "/items/" + encodeURIComponent(itemId), {
      method: "PATCH",
      headers,
      body: JSON.stringify({ column: newCol, updatedBy: "human" })
    });
  };

  let token = localStorage.getItem("qa_api_token") || "";
  let res = await sendPatch(token);
  if (res.status === 401) {
    const entered = prompt("Enter QA API token to save board changes:");
    if (entered) {
      localStorage.setItem("qa_api_token", entered.trim());
      res = await sendPatch(entered.trim());
    }
  }
  if (!res.ok) {
    item.column = prevCol;
    render();
    alert("Could not save change (status " + res.status + "). Check your QA API token.");
  }
}

function syncThemeIcon() {
  const t = document.documentElement.getAttribute("data-theme");
  document.getElementById("theme-toggle").innerHTML = t === "dark" ? ICONS.sun : ICONS.moon;
}

function renderTally() {
  const needsFix = REPORT.items.filter(i => i.column === "needs-fix").length;
  const passed = REPORT.items.filter(i => i.column === "passed").length;
  document.getElementById("tally").innerHTML = "<span>" + needsFix + " to fix</span><span>" + passed + " passed</span>";
}

function renderBoard() {
  return '<main class="board-wrap"><div class="board">' + COLUMNS.map(col => {
    const cards = REPORT.items.filter(i => i.column === col.key);
    return '<section class="col" data-col="' + col.key + '">' +
      '<div class="col-head"><span class="col-title">' + col.label + '</span><span class="col-count">' + cards.length + '</span></div>' +
      cards.map(c => '<article class="card ' + (state.selectedId === c.id ? "selected" : "") + '" draggable="true" data-open="' + esc(c.id) + '">' +
        '<div class="card-title">' + esc(c.title) + '</div>' +
        '<div class="card-note">' + esc(c.actual || c.expected) + '</div>' +
        '<div class="card-foot">' +
          '<span class="sev-text ' + (c.blocker ? "sev-blocker" : "") + '">' + esc(c.priority) + '</span>' +
          (c.mediaKind !== "none" ? '<span class="media-chip">' + (c.mediaKind === "video" ? ICONS.video : ICONS.image) + '<span>' + esc(c.duration || c.mediaKind) + '</span></span>' : '') +
        '</div>' +
      '</article>').join("") +
    '</section>';
  }).join("") + '</div></main>';
}

function renderTable() {
  return '<main class="table-wrap"><div class="table-card"><table><thead><tr>' +
    '<th>Finding</th><th style="width:110px">Type</th><th style="width:120px">Column</th><th style="width:96px">Media</th>' +
  '</tr></thead><tbody>' + REPORT.items.map(item => {
    const colLabel = COLUMNS.find(c => c.key === item.column)?.label || "";
    return '<tr class="' + (state.selectedId === item.id ? "selected" : "") + '" data-open="' + esc(item.id) + '">' +
      '<td style="font-weight:500">' + esc(item.title) + '</td>' +
      '<td class="sev-text ' + (item.blocker ? "sev-blocker" : "") + '" style="' + (item.blocker ? "" : "color:var(--text-2)") + '">' + esc(item.priority) + '</td>' +
      '<td style="color:var(--text-2)">' + esc(colLabel) + '</td>' +
      '<td>' + (item.mediaKind !== "none" ? '<span class="media-chip">' + (item.mediaKind === "video" ? ICONS.video : ICONS.image) + ' ' + esc(item.duration || "") + '</span>' : '') + '</td>' +
    '</tr>';
  }).join("") + '</tbody></table></div></main>';
}

function renderMediaStage(item) {
  if (!item.mediaFile || item.mediaKind === "none") return "";
  const url = mediaUrl(item.mediaFile);
  const inner = item.mediaKind === "video"
    ? '<video controls playsinline preload="metadata" src="' + esc(url) + '"></video>'
    : '<a href="' + esc(url) + '" target="_blank" rel="noopener"><img src="' + esc(url) + '" alt="' + esc(item.title) + '"></a>';
  return '<div class="media-stage">' + inner +
    '<div class="media-caption"><code>' + esc(item.mediaFile) + '</code><span>' + esc(item.mediaKind === "video" ? "Video" : "Screenshot") + '</span></div></div>';
}

function renderDrawer() {
  const drawer = document.getElementById("drawer");
  const scrim = document.getElementById("scrim");
  const item = REPORT.items.find(i => i.id === state.selectedId);
  if (!item) {
    drawer.classList.remove("open");
    scrim.classList.remove("open");
    return;
  }
  const metaNote = item.fixedInCommit
    ? "Fixed in " + esc(item.fixedInCommit)
    : (item.updatedBy ? "Updated by " + esc(item.updatedBy) : "");

  drawer.innerHTML =
    '<div class="drawer-head">' +
      '<div class="drawer-head-left">' +
        '<span class="sev-text ' + (item.blocker ? "sev-blocker" : "") + '">' + esc(item.priority) + '</span>' +
        '<select class="col-select" id="col-select" aria-label="Move column">' +
          COLUMNS.map(c => '<option value="' + c.key + '" ' + (item.column === c.key ? "selected" : "") + '>' + c.label + '</option>').join("") +
        '</select>' +
      '</div>' +
      '<button class="icon-btn" id="drawer-close" aria-label="Close panel">' + ICONS.close + '</button>' +
    '</div>' +
    '<div class="drawer-body">' +
      '<h2 class="drawer-title">' + esc(item.title) + '</h2>' +
      renderMediaStage(item) +
      '<div class="diff-grid">' +
        '<div><div class="field-label">Expected</div><div class="field-val">' + esc(item.expected || "Not provided.") + '</div></div>' +
        '<div><div class="field-label">Actual</div><div class="field-val">' + esc(item.actual || "Not provided.") + '</div></div>' +
      '</div>' +
      ((item.steps && item.steps.length) ? '<div class="section"><div class="field-label">Reproduction steps</div><ol class="steps">' + item.steps.map(s => '<li>' + esc(s) + '</li>').join("") + '</ol></div>' : '') +
      '<div class="section"><div class="field-label">Logs</div>' +
        (item.logs ? '<pre class="log-box">' + esc(item.logs) + '</pre>' : '<div class="field-val" style="color:var(--text-3)">No output emitted.</div>') +
      '</div>' +
      (metaNote ? '<div class="section" style="font-size:12px;color:var(--text-3)">' + metaNote + '</div>' : '') +
    '</div>' +
    '<div class="drawer-foot">' +
      '<button class="btn" id="copy-link">Copy link</button>' +
      (item.column !== "passed"
        ? '<a class="btn btn-primary" href="' + issueUrl(item) + '" target="_blank" rel="noopener">Create GitHub issue ' + ICONS.external + '</a>'
        : '<span style="font-size:12.5px;color:var(--text-3)">In Passed</span>') +
    '</div>';

  drawer.classList.add("open");
  scrim.classList.add("open");

  document.getElementById("drawer-close").onclick = closeDrawer;
  document.getElementById("col-select").onchange = (e) => moveItem(item.id, e.target.value);
  document.getElementById("copy-link").onclick = (e) => {
    navigator.clipboard?.writeText(location.origin + "/r/" + encodeURIComponent(REPORT.id) + "#" + encodeURIComponent(item.id)).catch(() => {});
    e.target.textContent = "Copied";
    setTimeout(() => { e.target.textContent = "Copy link"; }, 1200);
  };
}

function closeDrawer() {
  state.selectedId = null;
  history.replaceState(null, "", location.pathname);
  render();
}

function bindDrag() {
  document.querySelectorAll(".card[draggable]").forEach(card => {
    card.addEventListener("dragstart", (e) => {
      state.dragId = card.dataset.open;
      card.classList.add("dragging");
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", state.dragId);
    });
    card.addEventListener("dragend", () => {
      card.classList.remove("dragging");
      state.dragId = null;
      document.querySelectorAll(".col.drag-over").forEach(c => c.classList.remove("drag-over"));
    });
  });
  document.querySelectorAll(".col[data-col]").forEach(col => {
    col.addEventListener("dragover", (e) => {
      e.preventDefault();
      e.dataTransfer.dropEffect = "move";
      col.classList.add("drag-over");
    });
    col.addEventListener("dragleave", (e) => {
      if (!col.contains(e.relatedTarget)) col.classList.remove("drag-over");
    });
    col.addEventListener("drop", (e) => {
      e.preventDefault();
      col.classList.remove("drag-over");
      const id = state.dragId || e.dataTransfer.getData("text/plain");
      if (id) moveItem(id, col.dataset.col);
    });
  });
}

function render() {
  syncThemeIcon();
  renderTally();
  document.getElementById("v-board").classList.toggle("active", state.view === "board");
  document.getElementById("v-table").classList.toggle("active", state.view === "table");
  document.getElementById("view-root").innerHTML = state.view === "board" ? renderBoard() : renderTable();
  document.querySelectorAll("[data-open]").forEach(el => {
    el.onclick = () => {
      state.selectedId = el.dataset.open;
      history.replaceState(null, "", "#" + encodeURIComponent(state.selectedId));
      render();
    };
  });
  bindDrag();
  renderDrawer();
}

document.getElementById("v-board").onclick = () => { state.view = "board"; render(); };
document.getElementById("v-table").onclick = () => { state.view = "table"; render(); };
document.getElementById("theme-toggle").onclick = () => {
  const next = document.documentElement.getAttribute("data-theme") === "dark" ? "light" : "dark";
  document.documentElement.setAttribute("data-theme", next);
  localStorage.setItem("qa_theme", next);
  syncThemeIcon();
};
document.getElementById("scrim").onclick = closeDrawer;
window.addEventListener("keydown", (e) => { if (e.key === "Escape" && state.selectedId) closeDrawer(); });

render();
</script>
</body>
</html>`;
}
