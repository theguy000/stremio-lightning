---
pr: 116
commit: a412c6c
branch: feat/picture-in-picture
feature: Picture-in-Picture
date: 2026-12-02
os: Debian 13 X11
build: debug
tester: muse.ai
---

<!--
INSTRUCTIONS FOR QA AGENTS (such as muse.ai)

Fill this Markdown file after testing a build, then POST it to the QA Worker:
  POST https://<worker-host>/api/reports
  Authorization: Bearer <QA_API_TOKEN>
  Content-Type: text/markdown

Then upload every referenced media file with PUT:
  PUT https://<worker-host>/api/reports/<report-id>/media/<relative-path>
  Authorization: Bearer <QA_API_TOKEN>
  Content-Type: video/mp4   (or image/png)

Evidence rules for every failed check:
1. Video required (.mp4 or .webm, 5 to 15 seconds, under 20 MB; re-encode with ffmpeg -crf 28 if larger):
   Use video for any motion, timing, playback, resize, drag, focus, flicker, or
   window-state bug. Show the trigger and the broken result in one clip.
2. Screenshot required (.png or .webp):
   Use a screenshot for any static layout, overlap, clipping, alignment, or wrong
   icon bug. Capture the exact failing viewport size (for example 320x180).
3. Logs required:
   Paste exact stderr, console, or mpv error lines inside the fenced code block.
   Write `none emitted` if the process logged nothing.
4. Classification:
   - Severity: `Blocker`, `Bug`, `Polish`, or `Older bug`
   - Scope: `pr` (introduced or changed by this PR) or `pre-existing` (already broken on master)
5. Write each item so another coding agent can reproduce and fix it without asking follow-up questions.
-->

## Findings

### Short descriptive title of the bug
- **Severity:** `Blocker`
- **Scope:** `pr`
- **Evidence:** `media/bug-name.mp4 (0:11)`
- **Expected:** Exact expected behavior with sizes, coordinates, or states.
- **Actual:** Exact observed behavior.
- **Repro steps:**
  1. Open a stream and wait for playback.
  2. Trigger the failing action.
  3. Observe the broken state.
- **Logs:**
  ```text
  none emitted
  ```

### Example pre-existing bug (lands in Fix later)
- **Severity:** `Older bug`
- **Scope:** `pre-existing`
- **Evidence:** `media/older-bug.png (320x180)`
- **Expected:** Expected state.
- **Actual:** Observed state.
- **Repro steps:**
  1. Reproduce without using the PR feature.
- **Logs:**
  ```text
  none emitted
  ```

## Passed

### Short descriptive title of passing check
- **Evidence:** `media/pass-check.mp4 (0:08)`
- **Expected:** Expected behavior.
- **Actual:** Verified working as expected.
- **Repro steps:**
  1. Run the check.
- **Logs:**
  ```text
  none emitted
  ```
