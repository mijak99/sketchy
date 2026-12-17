---
id: TASK-4
title: Line tool, inference engine and Measurements box
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T23:41:00Z'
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

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Core (sketchy-core): bvh.rs (BVH over boxes), inference.rs (MeshIndex of edges and faces, Engine with ranking, hover references, Shift/arrow locks, pick() for navigation), units.rs (Measurements box lengths), mesh.rs gains bounds(), face_contains(), triangles() via earcut (ADR 0004, Proposed).
App: line.rs (Line tool state machine with amend), ui.rs (Tool::Line, L key, arrows, typing into the Measurements box, inference overlay with markers/tooltips, navigation pivots on geometry, Zoom Extents on mesh bounds), render.rs + scene.wgsl (face and edge pipelines, buffers rebuilt per mesh version).
Specs: new inference.md (INF-001..013), measurements.md (MEAS-001..004), line-tool.md (LINE-001..007); viewport-navigation.md gains NAV-015, NAV-016. Design: interaction.md, surface-mesh.md, architecture.md updated.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Spec: INF-001..INF-013, MEAS-001..MEAS-004, LINE-001..LINE-007, NAV-015, NAV-016 (new); ADR 0004 (Proposed): earcut for face triangulation.
<!-- SECTION:NOTES:END -->
