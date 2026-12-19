---
id: TASK-23
title: Dimensions and Text tools
status: To Do
assignee: []
created_date: '2026-12-19T21:49:00Z'
updated_date: '2026-12-19T23:29:00Z'
labels:
  - feat
dependencies:
  - TASK-7
  - TASK-8
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Dimensions: linear dimension annotations between points or along an edge. Text: leader and screen text annotations. Both persist in the document. Split out of TASK-15.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Dimensions places a linear dimension that updates when its geometry changes
- [ ] #2 Text places a leader note or screen text, editable in place
- [ ] #3 Both are saved and loaded with the document and undoable
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
DXF import (TASK-13) skips TEXT until text labels exist; import TEXT as labels once the Text tool is done (meshar-interop.md).

DXF import (TASK-13) skips TEXT entities; import them as labels once the Text tool exists.
<!-- SECTION:NOTES:END -->
