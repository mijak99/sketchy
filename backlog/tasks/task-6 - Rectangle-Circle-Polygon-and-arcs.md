---
id: TASK-6
title: Rectangle, Circle, Polygon and arcs
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T02:36:00Z'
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
- [ ] #1 Typed values per modeler-ux.md
- [ ] #2 Shapes form faces and split faces they are drawn on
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
