---
id: TASK-7
title: Push/Pull
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T03:03:00Z'
labels:
  - feat
dependencies:
  - TASK-4
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Push/Pull on faces with typed distance, Ctrl copy of face, double-click repeat, cut-through onto parallel faces.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Extrusion creates side faces
- [x] #2 Pushing to a parallel face behind cuts a hole
- [x] #3 Double-click repeats last distance
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Spec docs/specs/push-pull.md (PUSH-001..010).
2. Core: Mesh::push_pull / pull_direction / face_loops in crates/core/src/pushpull.rs, built on add_polyline + erase; Mesh::reverse; inference::screen_nearest made public.
3. App: crates/app/src/pushpull.rs PushPullTool (start/hover/click/typed/double_click/escape/forget); ui.rs wires Tool::PushPull (P key, toolbar, Tools menu, hint, Distance box, Ctrl toggle, preview, face highlight).
4. Design: interaction.md (Push/Pull section), surface-mesh.md (Push/Pull op, limits).
5. Tests: crates/core/tests/pushpull.rs, app unit + harness tests, ignored GPU screenshot target/push-pull.png.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implementation (commit 4255ef5):
- Core Mesh::push_pull (crates/core/src/pushpull.rs) is built on add_polyline + erase: list the prism faces (moved face, side quads, base for a face with empty space behind it), erase the face unless copying, add moved loops (per-curve runs name a moved curve copy) and connectors, then orient new faces, cut new faces that land on an opposite-facing existing face (cut-through, box top pushed down), drop bare prism edges, soften connectors between segments of one curve, and erase prism edges between two same-facing coplanar faces (stretch without seams).
- "Empty space behind" = a ray back from the face meets no face or the front of one; such faces keep a base, always add material, and when facing down a positive distance moves them up (SketchUp flips ground faces). Faces on volumes keep SketchUp's orientation rule (pulling a reversed face out of a volume gives a reversed extrusion).
- App PushPullTool (crates/app/src/pushpull.rs): press on face starts, click or drag release commits, typed distance commits/amends (one undo step "Push/Pull"), double-click repeats last distance, Ctrl (Option on macOS) toggles copy with a "+" at the cursor, Esc cancels. Inference: point inferences or a point on another face set the distance level with it; otherwise the point on the normal line nearest the cursor on screen (inference::screen_nearest made public).
- Verified headlessly: target/push-pull.png (box from typed distance, cylinder via double-click with smooth sides, window pushed through, side being pulled with preview) matches modeler-ux.md.
Review: fresh-subagent flow:review. Blocker (ground faces next to a split half or a box came out inside out/open) fixed by the empty-space-behind rule, with tests for both cases. Fixed should-fixes: only faces touching the push are examined; PUSH-008 wording; Measurements box shows the last committed distance after Esc; added tests for PUSH-003 On Face and PUSH-007 arcs; separate copy_held; copy resets on tool switch.
Left as is: Ctrl pressed as part of a shortcut (Ctrl+Z) also toggles copy; the box shows the unsigned distance; one push clones the mesh three times (app undo, tool amend, op); no automated test for the "+" marker (visible in screenshots only).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Push/Pull tool per modeler-ux.md: P key, toolbar, Tools menu; press-drag or click-move-click; typed distance and amend-after-commit as one undo step; double-click repeats the last distance; Ctrl/Option toggles copy (original face kept); inference snaps the distance level with points or faces elsewhere. Core Mesh::push_pull adds side faces (holes included), stretches volumes without seams, cuts holes when pushed onto a parallel face behind, and gives curved edges soft side edges and a moved curve record. Spec docs/specs/push-pull.md (PUSH-001..010); design updated in interaction.md and surface-mesh.md; no ADR.
Follow-up candidates: smooth shading of curved sides (soft edges hidden but faces flat-shaded); preview outlines draw over geometry without occlusion; Ctrl inside shortcuts toggles copy; partial face coincidence judged by one interior point; push/pull checks touched faces against every face from before (linear per touched face).
<!-- SECTION:FINAL_SUMMARY:END -->
