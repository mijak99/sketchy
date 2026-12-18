---
id: TASK-8
title: Move, Rotate and Scale
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T03:25:00Z'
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
- [x] #1 Moving a vertex or edge stretches connected faces
- [x] #2 Arrays 5x and /5
- [x] #3 Rotate typed angle and 3:12 slope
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

Implemented in 01498a3. Mesh::transform (crates/core/src/transform.rs) redraws via erase/add_edge like push_pull: stretch, fold (triangle diagonals, coplanar folds erased), refusal (Bent), copies/arrays, curves kept under rigid/uniform transforms, mirrors keep faces outward. App tools in crates/app/src/transform.rs; ui::Tap fires copy/auto-fold on a lone modifier tap (key events and focus loss cancel it), used by Push/Pull, Move, Rotate: fixes Ctrl+Z flipping Push/Pull copy. Rotate always folds, as does Scale. Protractor faces the camera so a counter-clockwise turn on screen is positive. Scale: a click on an entity selects it; grips show for the selection; a factor shrinking the grip span to the tolerance is refused. Screenshots (ignored GPU test transform_screenshots) target/move.png, rotate.png, scale.png checked against modeler-ux.md. Review: 1 blocker (click at factor 0 deleted geometry) fixed; should-fixes (focus-loss tap, empty undo step on identity, duplicated lock code, UI test of Ctrl/Shift in Scale) fixed; nit on tiny typed factor fixed. Verification: cargo build, cargo test (170 passed, 6 ignored GPU/known), clippy -D warnings, devkit check all clean.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Move (M), Rotate (Q) and Scale (S) per modeler-ux.md: Move with stretch, Shift lock, arrow locks, Alt auto-fold toggle and refusal message for bent faces; Ctrl copy repeatedly with 5x and /5 arrays; Rotate with protractor on face/ground, arrow plane locks, typed angle or rise:run slope, arrays; Scale with 26/8 grips, Ctrl about centre, Shift uniform swap, factor or unit length. Spec XFORM-001..012; PUSH-006 and MEAS-001 reworded. Copy toggle now fires on a lone Ctrl tap in one shared place (ui::Tap). Simplifications: no 15-degree protractor snapping, no Down-arrow plane lock in Rotate, Scale typed values take one factor (no per-axis 1.5,2), selection empties after a transform (SEL-009). Follow-up candidates: curve records pile up on repeated whole-curve moves/pulls (Push/Pull pattern); pushpull.rs computes free(f) twice per push (pre-existing nit; review found no defect in the ground-face volume fix).
<!-- SECTION:FINAL_SUMMARY:END -->
