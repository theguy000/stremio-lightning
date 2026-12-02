import { parseMarkdownReport } from "./markdown.js";
import { renderIndexPage, renderReportPage } from "./ui.js";
import { faviconResponse } from "./favicon.js";

const VALID_COLUMNS = new Set(["needs-fix", "fix-later", "passed"]);
const SAFE_ID_RE = /^[a-z0-9][a-z0-9_-]{0,79}$/i;
const MAX_MEDIA_BYTES = 24 * 1024 * 1024;

function json(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8" },
  });
}

function html(body, status = 200) {
  return new Response(body, {
    status,
    headers: { "Content-Type": "text/html; charset=utf-8" },
  });
}

function constantTimeEqual(a, b) {
  if (typeof a !== "string" || typeof b !== "string" || a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) {
    diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  }
  return diff === 0;
}

function isAuthorized(request, env) {
  const secret = env.QA_API_TOKEN;
  if (!secret) return true;
  const header = request.headers.get("Authorization") || "";
  if (!header.startsWith("Bearer ")) return false;
  return constantTimeEqual(header.slice(7).trim(), secret);
}

function contentTypeFor(path) {
  const lower = path.toLowerCase();
  if (lower.endsWith(".mp4")) return "video/mp4";
  if (lower.endsWith(".webm")) return "video/webm";
  if (lower.endsWith(".mov")) return "video/quicktime";
  if (lower.endsWith(".png")) return "image/png";
  if (lower.endsWith(".jpg") || lower.endsWith(".jpeg")) return "image/jpeg";
  if (lower.endsWith(".webp")) return "image/webp";
  if (lower.endsWith(".gif")) return "image/gif";
  return "application/octet-stream";
}

function sanitizeMediaPath(rawPath) {
  const parts = rawPath.split("/").map(decodeURIComponent).filter(Boolean);
  if (!parts.length) return null;
  for (const part of parts) {
    if (part === "." || part === ".." || part.includes("\\") || part.includes("\0")) return null;
  }
  return parts.join("/");
}

function summarizeReport(report) {
  const items = report.items || [];
  return {
    id: report.id,
    pr: report.pr || "",
    commit: report.commit || "",
    feature: report.feature || "QA Report",
    os: report.os || "",
    date: report.date || "",
    createdAt: report.createdAt || new Date().toISOString(),
    needsFix: items.filter((i) => i.column === "needs-fix").length,
    fixLater: items.filter((i) => i.column === "fix-later").length,
    passed: items.filter((i) => i.column === "passed").length,
  };
}

async function readIndex(kv) {
  const parsed = await kv.get("index", "json");
  return Array.isArray(parsed) ? parsed : [];
}

async function upsertIndex(kv, report) {
  const summary = summarizeReport(report);
  const current = await readIndex(kv);
  const next = [summary, ...current.filter((r) => r.id !== report.id)].slice(0, 200);
  await kv.put("index", JSON.stringify(next));
}

async function removeFromIndex(kv, id) {
  const current = await readIndex(kv);
  const next = current.filter((r) => r.id !== id);
  await kv.put("index", JSON.stringify(next));
}

function makeReportId(report) {
  const prPart = report.pr ? `pr${String(report.pr).replace(/[^a-z0-9]/gi, "")}` : "run";
  const shaPart = report.commit ? String(report.commit).replace(/[^a-z0-9]/gi, "").slice(0, 7) : "";
  const rand = crypto.randomUUID().slice(0, 6);
  return [prPart, shaPart, rand].filter(Boolean).join("-").toLowerCase();
}

async function handleMediaGet(request, kv, id, mediaPath) {
  const key = `media:${id}:${mediaPath}`;
  const { value, metadata } = await kv.getWithMetadata(key, "arrayBuffer");
  if (!value) return new Response("Not found", { status: 404 });

  const bytes = new Uint8Array(value);
  const size = bytes.byteLength;
  const ct = metadata?.contentType || contentTypeFor(mediaPath);
  const rangeHeader = request.headers.get("Range");

  if (rangeHeader) {
    const m = rangeHeader.match(/^bytes=(\d+)-(\d*)$/);
    if (m) {
      const start = Number(m[1]);
      const end = m[2] ? Math.min(Number(m[2]), size - 1) : size - 1;
      if (start >= size || start > end) {
        return new Response("Range not satisfiable", {
          status: 416,
          headers: { "Content-Range": `bytes */${size}` },
        });
      }
      const slice = bytes.subarray(start, end + 1);
      return new Response(slice, {
        status: 206,
        headers: {
          "Content-Type": ct,
          "Content-Disposition": "inline",
          "Accept-Ranges": "bytes",
          "Content-Range": `bytes ${start}-${end}/${size}`,
          "Content-Length": String(slice.byteLength),
          "Cache-Control": "public, max-age=31536000, immutable",
        },
      });
    }
  }

  return new Response(bytes, {
    status: 200,
    headers: {
      "Content-Type": ct,
      "Content-Disposition": "inline",
      "Accept-Ranges": "bytes",
      "Content-Length": String(size),
      "Cache-Control": "public, max-age=31536000, immutable",
    },
  });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const { pathname } = url;
    const method = request.method;
    const kv = env.QA_STORE;

    if (!kv) {
      return json({ error: "QA_STORE KV binding is not configured" }, 500);
    }

    if (method === "GET" && (pathname === "/favicon.png" || pathname === "/favicon.ico")) {
      return faviconResponse();
    }

    if (method === "GET" && pathname === "/") {
      const reports = await readIndex(kv);
      return html(renderIndexPage(reports));
    }

    if (method === "GET" && pathname === "/api/reports") {
      const reports = await readIndex(kv);
      return json({ reports });
    }

    if (method === "POST" && pathname === "/api/reports") {
      if (!isAuthorized(request, env)) return json({ error: "Unauthorized" }, 401);
      const ct = (request.headers.get("Content-Type") || "").toLowerCase();
      let report;
      if (ct.includes("application/json")) {
        report = await request.json();
      } else {
        const text = await request.text();
        report = parseMarkdownReport(text);
      }
      const id = report.id && SAFE_ID_RE.test(report.id) ? report.id : makeReportId(report);
      report.id = id;
      report.createdAt = report.createdAt || new Date().toISOString();
      report.items = Array.isArray(report.items) ? report.items : [];

      await kv.put(`report:${id}`, JSON.stringify(report));
      await upsertIndex(kv, report);

      return json({
        id,
        url: `${url.origin}/r/${id}`,
        apiUrl: `${url.origin}/api/reports/${id}`,
        mediaUploadBase: `${url.origin}/api/reports/${id}/media`,
      }, 201);
    }

    const reportPageMatch = pathname.match(/^\/r\/([^/]+)$/);
    if (method === "GET" && reportPageMatch) {
      const id = decodeURIComponent(reportPageMatch[1]);
      if (!SAFE_ID_RE.test(id)) return new Response("Invalid report id", { status: 400 });
      const report = await kv.get(`report:${id}`, "json");
      if (!report) return new Response("Report not found", { status: 404 });
      return html(renderReportPage(report, env.GITHUB_REPO));
    }

    const reportApiMatch = pathname.match(/^\/api\/reports\/([^/]+)$/);
    if (reportApiMatch && (method === "GET" || method === "DELETE")) {
      const id = decodeURIComponent(reportApiMatch[1]);
      if (!SAFE_ID_RE.test(id)) return json({ error: "Invalid report id" }, 400);

      if (method === "GET") {
        const report = await kv.get(`report:${id}`, "json");
        if (!report) return json({ error: "Report not found" }, 404);
        return json(report);
      }

      if (!isAuthorized(request, env)) return json({ error: "Unauthorized" }, 401);
      await kv.delete(`report:${id}`);
      const listed = await kv.list({ prefix: `media:${id}:` });
      for (const k of listed.keys || []) {
        await kv.delete(k.name);
      }
      await removeFromIndex(kv, id);
      return json({ deleted: id });
    }

    const itemPatchMatch = pathname.match(/^\/api\/reports\/([^/]+)\/items\/([^/]+)$/);
    if (method === "PATCH" && itemPatchMatch) {
      if (!isAuthorized(request, env)) return json({ error: "Unauthorized" }, 401);
      const id = decodeURIComponent(itemPatchMatch[1]);
      const itemId = decodeURIComponent(itemPatchMatch[2]);
      if (!SAFE_ID_RE.test(id)) return json({ error: "Invalid report id" }, 400);

      const report = await kv.get(`report:${id}`, "json");
      if (!report) return json({ error: "Report not found" }, 404);
      const item = (report.items || []).find((i) => i.id === itemId);
      if (!item) return json({ error: "Item not found" }, 404);

      const body = await request.json();
      if (body.column !== undefined) {
        if (!VALID_COLUMNS.has(body.column)) {
          return json({ error: "Invalid column. Use needs-fix, fix-later, or passed." }, 400);
        }
        item.column = body.column;
      }
      if (typeof body.updatedBy === "string") item.updatedBy = body.updatedBy.slice(0, 64);
      if (typeof body.fixedInCommit === "string") item.fixedInCommit = body.fixedInCommit.slice(0, 40);
      if (typeof body.issueUrl === "string") item.issueUrl = body.issueUrl.slice(0, 300);

      await kv.put(`report:${id}`, JSON.stringify(report));
      await upsertIndex(kv, report);
      return json({ item, summary: summarizeReport(report) });
    }

    const mediaUploadMatch = pathname.match(/^\/api\/reports\/([^/]+)\/media\/(.+)$/);
    if (method === "PUT" && mediaUploadMatch) {
      if (!isAuthorized(request, env)) return json({ error: "Unauthorized" }, 401);
      const id = decodeURIComponent(mediaUploadMatch[1]);
      const mediaPath = sanitizeMediaPath(mediaUploadMatch[2]);
      if (!SAFE_ID_RE.test(id) || !mediaPath) return json({ error: "Invalid path" }, 400);

      const buf = await request.arrayBuffer();
      if (buf.byteLength > MAX_MEDIA_BYTES) {
        return json({ error: "Media file exceeds 24 MB limit. Re-encode clip with ffmpeg -crf 28." }, 413);
      }

      const ct = request.headers.get("Content-Type") || contentTypeFor(mediaPath);
      await kv.put(`media:${id}:${mediaPath}`, buf, {
        metadata: { contentType: ct, size: buf.byteLength },
      });
      return json({ url: `${url.origin}/media/${id}/${mediaPath}` }, 201);
    }

    const mediaGetMatch = pathname.match(/^\/media\/([^/]+)\/(.+)$/);
    if (method === "GET" && mediaGetMatch) {
      const id = decodeURIComponent(mediaGetMatch[1]);
      const mediaPath = sanitizeMediaPath(mediaGetMatch[2]);
      if (!SAFE_ID_RE.test(id) || !mediaPath) return new Response("Invalid path", { status: 400 });
      return handleMediaGet(request, kv, id, mediaPath);
    }

    return new Response("Not found", { status: 404 });
  },
};
