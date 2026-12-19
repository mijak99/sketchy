---
id: TASK-24
title: Paint Bucket and materials panel
status: To Do
assignee: []
created_date: '2026-12-19T21:49:00Z'
updated_date: '2026-12-19T21:49:00Z'
labels:
  - feat
dependencies:
  - TASK-7
  - TASK-8
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Paint Bucket (B) with a materials panel: apply a material to faces and groups. Ctrl paints matching adjacent faces; Shift paints every face with the same material; Ctrl+Shift does so within the same object; Alt samples. Split out of TASK-15.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Materials panel lists, creates and edits materials; the active material paints faces and groups
- [ ] #2 Ctrl, Shift, Ctrl+Shift and Alt modifiers per modeler-ux.md
- [ ] #3 Materials persist in the native file format and show in the viewport
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->
