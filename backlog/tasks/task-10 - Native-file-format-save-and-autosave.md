---
id: TASK-10
title: Native file format, save and autosave
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T04:09:00Z'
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
- [ ] #1 Save is atomic
- [ ] #2 Round trip preserves the model exactly
- [ ] #3 Recovery copy offered after a crash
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
