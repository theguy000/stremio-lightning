# Stremio Lightning QA Report Worker

Cloudflare Worker + Workers KV viewer for QA test reports. Renders uploaded Markdown reports as a live light/dark board (Board and Table views, drag-and-drop columns, inline video and screenshot streaming, and pre-filled GitHub issue links).

## Deploy on Cloudflare

1. Set the API token secret (used by QA/coding agents and browser drag-and-drop):
   ```sh
   npx wrangler secret put QA_API_TOKEN
   ```
2. Deploy from `.tools/qa-worker`:
   ```sh
   npx wrangler deploy
   ```
   Or connect this repository in the Cloudflare Dashboard with **Root directory** set to `.tools/qa-worker`.

## Upload a QA report (for `muse.ai` or CI)

1. POST the filled `QA-REPORT-TEMPLATE.md`:
   ```sh
   curl -X POST https://<worker-host>/api/reports \
     -H "Authorization: Bearer $QA_API_TOKEN" \
     -H "Content-Type: text/markdown" \
     --data-binary @report.md
   ```
   Response includes `id`, `url` (`/r/<id>`), and `mediaUploadBase`.

2. Upload each referenced video or screenshot (up to 24 MB per file):
   ```sh
   curl -X PUT https://<worker-host>/api/reports/<id>/media/media/rapid-toggle.mp4 \
     -H "Authorization: Bearer $QA_API_TOKEN" \
     -H "Content-Type: video/mp4" \
     --data-binary @media/rapid-toggle.mp4
   ```

## Move an item to Passed (for coding agents or humans)

- **In the browser:** drag a card to another column (or pick a column in the slide-over drawer). The browser asks once for `QA_API_TOKEN` and saves it locally.
- **From a coding agent after pushing a fix:**
  ```sh
  curl -X PATCH https://<worker-host>/api/reports/<id>/items/<item-id> \
    -H "Authorization: Bearer $QA_API_TOKEN" \
    -H "Content-Type: application/json" \
    -d '{"column":"passed","updatedBy":"agent","fixedInCommit":"518dfda"}'
  ```

## Delete an old QA run and its media

```sh
curl -X DELETE https://<worker-host>/api/reports/<id> \
  -H "Authorization: Bearer $QA_API_TOKEN"
```

## Local test

```sh
node --test test/worker.test.mjs
```
