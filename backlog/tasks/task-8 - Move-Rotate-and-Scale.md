---
id: TASK-8
title: Move, Rotate and Scale
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T03:18:00Z'
labels:
  - feat
dependencies:
  - TASK-5
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Move (Ctrl copy, arrays 5x and /5, Shift lock, Alt auto-fold, arrows), Rotate (protractor, Ctrl copy, angle and slope, arrays), Scale (Ctrl centre, Shift uniform, factor or length).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Moving a vertex or edge stretches connected faces
- [ ] #2 Arrays 5x and /5
- [ ] #3 Rotate typed angle and 3:12 slope
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Core: Mesh::transform(items, transforms, copy, fold) in crates/core/src/transform.rs, redrawing via erase/add_edge like push_pull (stretch, fold, refuse, copy arrays, curves, mirror). App: crates/app/src/transform.rs MoveTool/RotateTool/ScaleTool; ui.rs wiring (keys M/Q/S, toolbar, menu, hints, labels, typed values incl. '/n'), shared ui::Tap for Ctrl/Alt taps replacing Push/Pull's press-edge toggle. Docs: specs move-rotate-scale.md (XFORM-001..012), PUSH-006 and MEAS-001 reworded; interaction.md and surface-mesh.md sections.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Spec: XFORM-001..XFORM-012 (new docs/specs/move-rotate-scale.md); PUSH-006 reworded to a Ctrl tap; MEAS-001 lets `/` start a value in Move and Rotate.
<!-- SECTION:NOTES:END -->
