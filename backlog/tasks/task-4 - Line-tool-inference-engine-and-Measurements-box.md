---
id: TASK-4
title: Line tool, inference engine and Measurements box
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T23:48:00Z'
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
- [x] #1 Inference kinds, colours and tooltips per modeler-ux.md
- [x] #2 Typed length draws exact lengths; unit suffixes
- [x] #3 Closing a loop makes a face
- [x] #4 Inference answers within one frame
- [x] #5 Zoom Extents frames the model's geometry, and pan, scroll zoom and recentre pivot on the geometry under the cursor (NAV-003, NAV-004, NAV-005, NAV-008)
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

Implemented in 067b2e4. Measurements (release build, cargo test --release -p sketchy-core --test inference inf_013 -- --nocapture): 60,600 edges / 30,000 faces, index build 22.5 ms, inference mean 0.21 ms, worst 3.0 ms (budget 16 ms). INF-013 is ignored in debug builds (debug runs Mesh::check after every edit); run it with --release. Visual check: cargo test -p sketchy-app line_tool_screenshot -- --ignored writes target/line-tool.png (rectangle face in blue-grey back colour, black edges, cyan Midpoint marker with green axis guide and tooltip, Length in the Measurements box).
Decisions: inference radius 10 px; hover dwell 0.25 s for reference edge/point; a typed length with the cursor on the start point (or after the line ended) amends the last edge; a segment that forms a face ends the line; Alt locks only on Windows/Linux. ADR 0004 (earcut) left Proposed for the user.
Review: 2 blockers (stale inference when the pointer left the viewport; a deferral comment) and should-fixes (locked point-direction colour, macOS Alt, Previous history on Line drags, repaint for hover dwell, Down arrow along an axis) fixed, re-reviewed clean. Not changed: Down arrow takes its direction from the current (possibly locked) point; Line tool repaints every 0.25 s while the pointer rests in the viewport; the amend path cannot fail in practice (length > tolerance) so its failure handling is minimal.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Line tool, inference engine and Measurements box. sketchy-core gains a BVH spatial index (bvh.rs), the inference engine (inference.rs: endpoint, midpoint, on edge, on face, axes, parallel/perpendicular, from point, intersections, ranking, occlusion, Shift/Alt and arrow locks, pick() for navigation), length parsing/formatting (units.rs, mm default, mm/cm/m/feet/inches) and Mesh::bounds/face_contains/triangles (earcut, ADR 0004 Proposed). The app gains the Line tool (click-click, drag, typed lengths, amend, Esc, face closes the line), typing into the Measurements box without focus, inference markers/lines/tooltips per modeler-ux.md, face and edge rendering, and navigation pivots and Zoom Extents on real geometry. Specs INF-001..013, MEAS-001..004, LINE-001..007, NAV-015, NAV-016. Follow-up candidates: mesh edits still scan the whole mesh (the BVH could serve add_edge); GPU buffers are rebuilt per mesh on each commit rather than per touched face; snapping to the axes' origin and to the drawing axes themselves is not inferred.
<!-- SECTION:FINAL_SUMMARY:END -->
