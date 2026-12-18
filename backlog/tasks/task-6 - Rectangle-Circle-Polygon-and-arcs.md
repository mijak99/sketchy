---
id: TASK-6
title: Rectangle, Circle, Polygon and arcs
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T02:42:00Z'
labels:
  - feat
dependencies:
  - TASK-4
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rectangle (Alt from centre, length,width), Rotated Rectangle, Circle and Polygon with segment counts, 2 Point Arc and Arc with bulge/radius/segments; arc metadata kept.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Typed values per modeler-ux.md
- [x] #2 Shapes form faces and split faces they are drawn on
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Triage: feat, spec needed, UI impact adjust (modeler-ux.md already fixes the tools, keys, modifiers and typed values; no change to it).
1. Spec docs/specs/shape-tools.md (SHAPE-001..011); MESH-015 (curve records) in surface-mesh.md.
2. Core: mesh::Curve + Edge.curve + Mesh::add_polyline; split keeps the curve, heal needs the same curve. core::shapes: plane axes, rectangle, two-point arc, bulge for radius, signed angle.
3. App: shapes::ShapeTool, one state machine for the six tools (clicks, drawing plane, segments, arc sweep, amend-after-commit by replaying the last click). ui.rs: Tool::Shape, R/C/A keys, toolbar and Draw menu, hints, Measurements labels, Shift/Alt/arrow handling per modeler-ux.md, preview drawing, points projected onto the drawing plane.
4. Design: surface-mesh.md (Curve), interaction.md (shape tools). No new ADR (arc metadata is ADR 0002).
5. Tests: core tests/shapes.rs, app unit tests, harness tests in ui.rs, ignored GPU screenshot target/shapes.png.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented in 3e7293c. Core: mesh::Curve (centre, normal, start, sweep, segments, polygon) named by Edge.curve, Mesh::add_polyline; core::shapes geometry. App: shapes::ShapeTool, one state machine for all six tools; typed values become the next click's point, and amend replays the last click on the mesh from before it (one undo step).
Decisions: drawing plane = face under the first click, else ground (Rectangle: axis plane with least cursor extent, ground on ties, so rectangles can stand upright). Off-plane line inferences (e.g. blue axis while placing a bulge) give way to the cursor ray on the plane; point inferences are projected. Shift locks only in Rotated Rectangle, Circle, Polygon; arrows only in Arc and 2 Point Arc; Rotated Rectangle Alt is Command on macOS, Rectangle's centre Alt is Option. Labels: Dimensions; Length then Width, Angle; Sides then Radius; Length then Bulge; Radius then Angle. Rotated Rectangle also takes a typed first-side length (SketchUp does). Segment counts persist while the tool stays active.
Review: 2 blockers raised; least_axis tie-break fixed; the Rotated Rectangle side-flip claim was refuted by a negative-side test (re-review agreed). add_polyline should-fixes (curve stealing, curve pushed with no edge, empty undo steps) fixed; mesh cloned only on commit.
Visual check: target/shapes.png (ignored GPU test shapes_screenshot) shows rectangle with circle hole, 2 Point Arc, 5-sided circle, and a live circle preview with Radius in the Measurements box.
Tests: 135 passed, 4 ignored (GPU/timing).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Rectangle (R, Alt from centre, length,width), Rotated Rectangle (width,angle, Shift/Alt locks), Circle (C) and Polygon (radius, Ns), 2 Point Arc (A; bulge, Nr, Ns) and Arc (radius, angle past 180, Ns) with previews, hints, Measurements labels and amend-after-commit. Shapes form faces and split faces they are drawn on. Arcs, circles and polygons keep a curve record on their edges (MESH-015) for later editing. Spec: docs/specs/shape-tools.md (SHAPE-001..011). No new ADR.
Follow-up candidates: SketchUp's Rectangle square/golden-section inferences, circle normal arrow locks, and editing curves (Entity Info) are not built; Line tool still clones the mesh on every click; curves of fully erased edges are never dropped from Mesh.curves.
<!-- SECTION:FINAL_SUMMARY:END -->
