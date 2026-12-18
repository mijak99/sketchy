---
id: TASK-10
title: Native file format, save and autosave
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T04:17:00Z'
labels:
  - feat
dependencies:
  - TASK-9
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Versioned binary document; atomic save; autosave recovery copy; New/Open/Save/Save As; title shows document.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Save is atomic
- [x] #2 Round trip preserves the model exactly
- [x] #3 Recovery copy offered after a crash
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Spec docs/specs/document-files.md (FILE-001..009). ADR 0005 (serde + postcard format, Proposed) and 0006 (rfd dialogs, chrono local time, Proposed). architecture.md Data & state and modeler-ux.md Documents updated.
1. sketchy-core: serde derives on mesh/model types; file.rs with encode/decode (magic SKETCHY\0 + u32 LE version + postcard), index/cycle validation, atomic write (temp + fsync + rename), read, recovery path AutoSave_<name>.
2. sketchy-app: ui/document.rs with New/Open/Save/Save As, unsaved-changes modal, background read/write jobs, 5-minute autosave to the recovery copy, recovery question on open, title and status bar; File menu and Ctrl+N/O/S/Shift+S; window close asks first; renderer drops buffers when the document is replaced.
3. Tests: core round trip/format/atomic tests (crates/core/tests/file.rs); app tests through the egui harness; screenshots target/file-menu.png, target/save-changes.png.
No migration: first file format.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented in 2af0d27.
- Format: SKETCHY\0 + u32 LE version (1) + postcard-serialized Model (ADR 0005, Proposed). Reader validates every index and rejects definition cycles before use; newer versions refused with both versions named.
- Atomic save: temp file beside the target, fsync, rename (Unix also flushes the folder). Tested for rename and create failures.
- App: ui/document.rs. Save/autosave write and Open reads on a background thread (one job at a time; a command needing the file waits). Save-before-continue (prompt) waits for the write and only continues if it succeeded. While a file is read the menus, toolbar, viewport and shortcuts are disabled.
- Autosave every 5 min (AUTOSAVE_SECS) to AutoSave_<file name>, only for documents with a file. Deleted on save, Don't Save, or unchanged close; a failed open keeps the old document's copy.
- Renderer drops GPU buffers when the document is replaced (document counter in Frame).
- Screenshots checked: target/file-menu.png, target/save-changes.png.
Review: blockers (autosave retry loop on failure, deferral comment) fixed; should-fixes fixed (copy deleted before open succeeded, edits during open, failed-save message overwritten, tests). Not changed: encoding runs on the UI thread before the write thread (fast for normal models; move into the thread with a model clone if large models hitch). Reopening the same file with Don't Save deletes its copy before the read (avoids offering our own autosave back).
Deviations: the open progress bar is indeterminate (file read in one call); the camera view is not saved, an opened document zooms to extents; untitled documents have no autosave.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Native .sketchy documents: versioned binary format (serde + postcard, magic header, version check, validation), atomic save, File menu and Ctrl+N/O/S/Shift+S with rfd dialogs, title with modified marker, save prompt on New/Open/Exit/close, background read/write, 5-minute autosave to AutoSave_<name> with recovery offered on next open. Spec docs/specs/document-files.md (FILE-001..009); ADRs 0005 and 0006 Proposed.
Follow-up candidates (pre-existing): entering a shared group calls make_unique without counting as an edit, so the title shows no * for that change; repo is not rustfmt-clean.
<!-- SECTION:FINAL_SUMMARY:END -->
