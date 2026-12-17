---
id: TASK-4
title: Line tool, inference engine and Measurements box
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T23:22:00Z'
labels:
  - feat
dependencies:
  - TASK-2
  - TASK-3
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Line tool on the mesh core, rendered; inference engine (points, axes, parallel/perpendicular, from point, on face, Shift/Alt lock, arrow keys) with colours/tooltips; Measurements box with typed lengths and units (mm default) and amend-after-commit.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Inference kinds, colours and tooltips per modeler-ux.md
- [ ] #2 Typed length draws exact lengths; unit suffixes
- [ ] #3 Closing a loop makes a face
- [ ] #4 Inference answers within one frame
- [ ] #5 Zoom Extents frames the model's geometry, and pan, scroll zoom and recentre pivot on the geometry under the cursor (NAV-003, NAV-004, NAV-005, NAV-008)
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->
