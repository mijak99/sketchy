---
id: TASK-13
title: DXF import
status: To Do
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T22:35:00Z'
labels:
  - feat
dependencies:
  - TASK-9
  - TASK-11
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
DXF import per meshar-interop.md: LINE, LWPOLYLINE, ARC, CIRCLE, TEXT; units from header; one sub-group per layer with tags; faces from closed loops; skipped entities counted.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 meshar plan.dxf imports with its layers as tags and PHOTO_LINES hidden
- [ ] #2 Wall outline forms faces ready to push up
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->
