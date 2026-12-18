---
id: TASK-17
title: Reference scan import and meshar_units_per_m scaling
status: To Do
assignee: []
created_date: '2026-12-18T17:54:00Z'
updated_date: '2026-12-18T17:54:00Z'
labels:
  - feat
dependencies:
  - TASK-12
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Textured scan (.glb) imports as a locked reference scan: textured, surface snapping, textures loading after geometry. Primitives record meshar_units_per_m; scan and primitives scale to each other in either import order. Needs a model concept for scans and materials, a file format version, and ADRs. Split from TASK-12.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Behaviour per meshar-interop.md for scans
- [ ] #2 Primitives and scan overlay in either import order
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->
