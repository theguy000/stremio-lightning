function slugify(text) {
  return String(text || "item")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48) || "item";
}

function parseFrontmatter(raw) {
  const match = raw.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?/);
  if (!match) return { meta: {}, body: raw };
  const meta = {};
  for (const line of match[1].split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const idx = trimmed.indexOf(":");
    if (idx === -1) continue;
    const key = trimmed.slice(0, idx).trim();
    const val = trimmed.slice(idx + 1).trim().replace(/^["']|["']$/g, "");
    if (val) meta[key] = val;
  }
  return { meta, body: raw.slice(match[0].length) };
}

function stripHtmlComments(text) {
  return text.replace(/<!--[\s\S]*?-->/g, "");
}

function inferMediaKind(filePath) {
  const lower = (filePath || "").toLowerCase();
  if (/\.(mp4|webm|mov|m4v)$/.test(lower)) return "video";
  if (/\.(png|jpe?g|webp|gif)$/.test(lower)) return "screenshot";
  return "none";
}

function normalizePriority(raw, isPassed) {
  if (isPassed) return { priority: "Passed", blocker: false };
  const v = (raw || "").toLowerCase();
  if (v.includes("p0") || v.includes("blocker")) return { priority: "Blocker", blocker: true };
  if (v.includes("p1") || v.includes("bug") || v.includes("regression")) return { priority: "Bug", blocker: false };
  if (v.includes("p2") || v.includes("polish")) return { priority: "Polish", blocker: false };
  if (v.includes("pre") || v.includes("older")) return { priority: "Older bug", blocker: false };
  return { priority: raw ? raw.trim() : "Bug", blocker: false };
}

function parseItemBlock(title, blockText, sectionKind, usedIds) {
  const lines = blockText.split(/\r?\n/);
  const fields = {};
  const steps = [];
  let inSteps = false;
  let inCode = false;
  const codeLines = [];

  for (const line of lines) {
    const t = line.trim();
    if (t.startsWith("```")) {
      inCode = !inCode;
      continue;
    }
    if (inCode) {
      codeLines.push(line);
      continue;
    }
    const fieldMatch = t.match(/^-\s*\*\*([^*]+?):\*\*\s*(.*)$/);
    if (fieldMatch) {
      const k = fieldMatch[1].trim().toLowerCase();
      const v = fieldMatch[2].trim().replace(/^`|`$/g, "");
      fields[k] = v;
      inSteps = k.startsWith("repro") || k === "steps";
      continue;
    }
    if (inSteps) {
      const stepMatch = t.match(/^(?:\d+\.|-)\s+(.*)$/);
      if (stepMatch) {
        steps.push(stepMatch[1].trim());
        continue;
      }
      if (t) inSteps = false;
    }
  }

  const isPassed = sectionKind === "passed";
  const scope = (fields.scope || (isPassed ? "pr" : "pr")).toLowerCase();
  const { priority, blocker } = normalizePriority(fields.severity || fields.priority, isPassed);

  const mediaKey = Object.keys(fields).find((k) => k.startsWith("evidence") || k === "media");
  const rawMedia = mediaKey ? fields[mediaKey].replace(/^`|`$/g, "") : "";
  const mediaParts = rawMedia.split(/\s+/);
  const mediaFile = (mediaParts[0] || "").replace(/^`+|`+$/g, "");
  const duration = mediaParts.slice(1).join(" ").replace(/^\(|\)$/g, "");
  const mediaKind = inferMediaKind(mediaFile);

  let column = isPassed ? "passed" : "needs-fix";
  if (!isPassed && (scope === "pre-existing" || scope === "environment" || priority === "Older bug")) {
    column = "fix-later";
  }

  const baseId = slugify(title);
  let id = baseId;
  let n = 2;
  while (usedIds.has(id)) {
    id = `${baseId}-${n++}`;
  }
  usedIds.add(id);

  const logs = codeLines.join("\n").trim();

  return {
    id,
    title: title.trim(),
    status: isPassed ? "pass" : "fail",
    priority,
    blocker,
    scope,
    column,
    mediaKind,
    mediaFile,
    duration: duration || (mediaKind === "screenshot" ? "Image" : mediaKind === "video" ? "Video" : ""),
    expected: fields.expected || "",
    actual: fields.actual || "",
    steps,
    logs: logs.toLowerCase() === "none emitted" ? "" : logs,
    updatedBy: null,
    fixedInCommit: null,
    issueUrl: null,
  };
}

export function parseMarkdownReport(markdownText) {
  const { meta, body } = parseFrontmatter(markdownText || "");
  const cleanBody = stripHtmlComments(body);
  const usedIds = new Set();
  const items = [];

  let sectionKind = "findings";
  const h2Parts = cleanBody.split(/^##\s+/m);

  for (let i = 1; i < h2Parts.length; i++) {
    const part = h2Parts[i];
    const nl = part.indexOf("\n");
    const heading = (nl === -1 ? part : part.slice(0, nl)).trim().toLowerCase();
    const content = nl === -1 ? "" : part.slice(nl + 1);

    if (heading.includes("pass")) {
      sectionKind = "passed";
    } else if (heading.includes("finding") || heading.includes("fail") || heading.includes("bug")) {
      sectionKind = "findings";
    } else {
      continue;
    }

    const h3Parts = content.split(/^###\s+/m);
    for (let j = 1; j < h3Parts.length; j++) {
      const itemPart = h3Parts[j];
      const inl = itemPart.indexOf("\n");
      const rawTitle = (inl === -1 ? itemPart : itemPart.slice(0, inl)).trim();
      const itemBody = inl === -1 ? "" : itemPart.slice(inl + 1);
      if (!rawTitle) continue;
      // Strip optional legacy prefix like "F-01: " if an agent still writes one.
      const cleanTitle = rawTitle.replace(/^[A-Z]-\d+[:.\s-]+/, "").trim() || rawTitle;
      items.push(parseItemBlock(cleanTitle, itemBody, sectionKind, usedIds));
    }
  }

  return {
    pr: meta.pr || "",
    commit: meta.commit || "",
    branch: meta.branch || "",
    feature: meta.feature || "QA Report",
    date: meta.date || new Date().toISOString().slice(0, 10),
    os: meta.os || "",
    build: meta.build || "",
    tester: meta.tester || "muse.ai",
    items,
  };
}
