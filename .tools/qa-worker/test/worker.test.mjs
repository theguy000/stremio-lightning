import test from "node:test";
import assert from "node:assert/strict";
import worker from "../src/index.js";
import { parseMarkdownReport } from "../src/markdown.js";

function createMockR2() {
  const store = new Map();
  return {
    async put(key, value, opts = {}) {
      let bytes;
      if (typeof value === "string") {
        bytes = new TextEncoder().encode(value);
      } else if (value instanceof Uint8Array) {
        bytes = value;
      } else if (value && typeof value.getReader === "function") {
        const chunks = [];
        const reader = value.getReader();
        while (true) {
          const { done, value: chunk } = await reader.read();
          if (done) break;
          chunks.push(chunk);
        }
        const total = chunks.reduce((n, c) => n + c.byteLength, 0);
        bytes = new Uint8Array(total);
        let offset = 0;
        for (const c of chunks) {
          bytes.set(c, offset);
          offset += c.byteLength;
        }
      } else {
        bytes = new Uint8Array(await new Response(value).arrayBuffer());
      }
      store.set(key, { bytes, httpMetadata: opts.httpMetadata || {} });
    },
    async head(key) {
      const entry = store.get(key);
      if (!entry) return null;
      return { size: entry.bytes.byteLength, httpMetadata: entry.httpMetadata };
    },
    async get(key, opts = {}) {
      const entry = store.get(key);
      if (!entry) return null;
      let slice = entry.bytes;
      if (opts.range) {
        const { offset = 0, length } = opts.range;
        slice = entry.bytes.slice(offset, offset + length);
      }
      return {
        size: entry.bytes.byteLength,
        httpMetadata: entry.httpMetadata,
        body: slice,
        async json() {
          return JSON.parse(new TextDecoder().decode(slice));
        },
        async text() {
          return new TextDecoder().decode(slice);
        },
      };
    },
  };
}

const SAMPLE_MD = `---
pr: 116
commit: a412c6c
branch: feat/picture-in-picture
feature: Picture-in-Picture
date: 2026-12-02
os: Debian 13 X11
---

<!-- agent comment stripped -->

## Findings

### Rapid p toggle corrupts saved PiP size
- **Severity:** \`Blocker\`
- **Scope:** \`pr\`
- **Evidence:** \`media/rapid-toggle.mp4 (0:11)\`
- **Expected:** Keeps 480x270.
- **Actual:** Saves 1328x717.
- **Repro steps:**
  1. Open stream.
  2. Press p 10 times.
- **Logs:**
  \`\`\`text
  settings.json => 1328x717
  \`\`\`

### Normal fullscreen exit shifts window
- **Severity:** \`Older bug\`
- **Scope:** \`pre-existing\`
- **Evidence:** \`media/fullscreen.png (320x180)\`
- **Expected:** Restores (296, 189).
- **Actual:** Restores (591, 358).
- **Logs:**
  \`\`\`text
  none emitted
  \`\`\`

## Passed

### Enter and exit PiP smoothly
- **Evidence:** \`media/enter-exit.mp4 (0:08)\`
- **Expected:** Works cleanly.
- **Actual:** Verified.
`;

test("parseMarkdownReport maps sections, columns, media, and logs", () => {
  const parsed = parseMarkdownReport(SAMPLE_MD);
  assert.equal(parsed.pr, "116");
  assert.equal(parsed.commit, "a412c6c");
  assert.equal(parsed.items.length, 3);

  const [blocker, older, passed] = parsed.items;
  assert.equal(blocker.column, "needs-fix");
  assert.equal(blocker.blocker, true);
  assert.equal(blocker.mediaKind, "video");
  assert.equal(blocker.mediaFile, "media/rapid-toggle.mp4");
  assert.equal(blocker.duration, "0:11");
  assert.deepEqual(blocker.steps, ["Open stream.", "Press p 10 times."]);
  assert.equal(blocker.logs, "settings.json => 1328x717");

  assert.equal(older.column, "fix-later");
  assert.equal(older.mediaKind, "screenshot");
  assert.equal(older.logs, "");

  assert.equal(passed.column, "passed");
  assert.equal(passed.priority, "Passed");
});

test("worker handles upload, auth, inline range media, HTML render, and PATCH triage", async () => {
  const env = {
    QA_BUCKET: createMockR2(),
    QA_API_TOKEN: "secret-token",
    GITHUB_REPO: "https://github.com/stremio-lightning-app/stremio-lightning",
  };

  // Unauthorized POST fails
  const unauth = await worker.fetch(
    new Request("https://qa.example/api/reports", { method: "POST", body: SAMPLE_MD }),
    env,
  );
  assert.equal(unauth.status, 401);

  // Authorized Markdown POST succeeds
  const createdRes = await worker.fetch(
    new Request("https://qa.example/api/reports", {
      method: "POST",
      headers: {
        Authorization: "Bearer secret-token",
        "Content-Type": "text/markdown",
      },
      body: SAMPLE_MD,
    }),
    env,
  );
  assert.equal(createdRes.status, 201);
  const created = await createdRes.json();
  assert.match(created.id, /^pr116-a412c6c-/);

  // Upload MP4 and verify inline Range streaming (206)
  const videoBytes = new Uint8Array([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
  const putMedia = await worker.fetch(
    new Request(`${created.mediaUploadBase}/media/rapid-toggle.mp4`, {
      method: "PUT",
      headers: { Authorization: "Bearer secret-token", "Content-Type": "video/mp4" },
      body: videoBytes,
    }),
    env,
  );
  assert.equal(putMedia.status, 201);

  const rangeRes = await worker.fetch(
    new Request(`https://qa.example/media/${created.id}/media/rapid-toggle.mp4`, {
      headers: { Range: "bytes=0-3" },
    }),
    env,
  );
  assert.equal(rangeRes.status, 206);
  assert.equal(rangeRes.headers.get("Content-Disposition"), "inline");
  assert.equal(rangeRes.headers.get("Content-Range"), "bytes 0-3/10");
  assert.equal(rangeRes.headers.get("Content-Type"), "video/mp4");
  assert.deepEqual(new Uint8Array(await rangeRes.arrayBuffer()), new Uint8Array([0, 1, 2, 3]));

  // Render HTML report & index
  const pageRes = await worker.fetch(new Request(created.url), env);
  assert.equal(pageRes.status, 200);
  const pageHtml = await pageRes.text();
  assert.match(pageHtml, /Picture-in-Picture/);
  assert.match(pageHtml, /corner-shape: squircle/);

  // PATCH item column to passed (as a coding agent after pushing a fix)
  const reportJson = await (await worker.fetch(new Request(created.apiUrl), env)).json();
  const itemId = reportJson.items[0].id;
  const patchRes = await worker.fetch(
    new Request(`https://qa.example/api/reports/${created.id}/items/${itemId}`, {
      method: "PATCH",
      headers: {
        Authorization: "Bearer secret-token",
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ column: "passed", updatedBy: "agent", fixedInCommit: "518dfda" }),
    }),
    env,
  );
  assert.equal(patchRes.status, 200);
  const patched = await patchRes.json();
  assert.equal(patched.item.column, "passed");
  assert.equal(patched.item.fixedInCommit, "518dfda");
  assert.equal(patched.summary.needsFix, 0);
  assert.equal(patched.summary.passed, 2);

  // Index reflects updated counts
  const idxRes = await worker.fetch(new Request("https://qa.example/"), env);
  assert.equal(idxRes.status, 200);
  const idxHtml = await idxRes.text();
  assert.match(idxHtml, /0 to fix/);
  assert.match(idxHtml, /2 passed/);
});
