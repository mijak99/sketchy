---
id: TASK-5
title: Select, Eraser, undo and redo
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T00:10:00Z'
labels:
  - feat
dependencies:
  - TASK-4
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Select tool (click, Ctrl/Shift modifiers, window/crossing, double/triple click), Lasso, Delete, Eraser with hide/soften, per-mesh snapshot undo/redo.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Selection rules per modeler-ux.md
- [x] #2 Ctrl+Z/Ctrl+Y restore exact mesh state
- [x] #3 Eraser Shift hides, Ctrl softens, Alt unsoftens
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Core (sketchy-core): mesh.rs gains edge hidden/soft states, Mesh::erase (faces lost with erased edges; coplanar faces refilled by face finding where lost faces covered every side; collinear edges healed), set_hidden/set_soft, PartialEq; select.rs (Entity, Selection, Op, apply, with_neighbours, connected, all, within for window/crossing boxes and lassos); undo.rs (History of named mesh snapshots, 100 steps); inference.rs skips hidden edges and gains pick_entity.
App: ui.rs Select/Lasso/Eraser tools and modifiers, Delete, Ctrl+Z/Y, Ctrl+A/T, Edit menu (Undo/Redo names, Delete, Select All/None, Unhide > All), Entity Info; every commit goes through App::commit (Line segments too; amends change the step). render.rs + scene.wgsl: selected edges blue, selected faces stippled, hidden/soft edges not drawn.
Specs: new selection.md (SEL-001..009), eraser.md (ERASE-001..006), undo.md (UNDO-001..005); surface-mesh.md gains MESH-011..014. Design: modeler-ux.md, interaction.md (Selection, Undo), surface-mesh.md (Erasing), architecture.md.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Spec: SEL-001..SEL-009, ERASE-001..ERASE-006, UNDO-001..UNDO-005 (new); MESH-011..MESH-014 added to surface-mesh.md.

Spec: ERASE-007 (Status: future) added for smooth shading across softened edges.
Implemented in a990f7c. Tests: 114 pass, 3 ignored (GPU screenshots, INF-013 release-only). Visual check: cargo test -p sketchy-app select_screenshot -- --ignored writes target/select.png (selected face blue-stippled with blue edges, softened and hidden edges not drawn, dashed crossing box, Entity Info "5 Entities").
Decisions: double/triple click add (Ctrl+Shift removes, no modifier replaces); a lasso click selects like Select; any edit, undo or redo empties the selection (ids renumber); Eraser picks only edges and samples the drag path every 4 px; mode is read from the modifiers held at release; Unhide is Edit > Unhide > All only (no Edit > Hide yet); undo keeps 100 steps; Undo/Redo/Delete/Unhide cancel the tool operation so an amend can never change another step; selection is drawn as a GPU overlay rebuilt only when the selection changes; soft edges are still inference candidates for the Line tool.
Review: no blockers. Should-fixes fixed: fast Eraser drags, selection overlay instead of full rebuild, smoothing moved to ERASE-007 (future); nits fixed (macOS Undo label, held Undo repeats, Esc cancels a box drag, failed amend restores the mesh, test tidy-ups, Eraser hint says Soften). Re-review clean. Not changed: Eraser unsoften is Alt on Windows as modeler-ux.md says (reviewer recalls SketchUp's Ctrl+Shift; user to confirm); each Line segment clones the mesh twice (history + amend); Ctrl+Shift+Z undoes on Windows.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Select, Lasso, Eraser, Delete and undo/redo. sketchy-core gains Mesh::erase (edges take their faces, coplanar faces merge where the lost faces covered the whole region, collinear edges heal), edge hidden/soft states, select.rs (selection ops, double/triple-click picks, window/crossing polygons with near-plane clipping, Select All) and undo.rs (named per-mesh snapshots, 100 steps); hidden edges are skipped by inference and picking (pick_entity). The app gains Select (Ctrl add, Shift toggle, Ctrl+Shift remove, left-right window solid, right-left crossing dashed, double/triple click), Lasso (clockwise window, counter-clockwise crossing, Alt/Shift/Shift+Alt), Eraser (click/drag, Shift hide, Ctrl soften, Alt unsoften, Esc), Delete, Ctrl+Z/Ctrl+Y (Cmd variants on macOS), Ctrl+A/Ctrl+T, Edit menu with step names and Unhide > All, Entity Info, blue selection overlay, hidden/soft edges not drawn. Specs SEL-001..009, ERASE-001..007 (007 future), UNDO-001..005, MESH-011..014. Follow-up candidates: smooth shading across soft edges (ERASE-007); Edit > Hide and View > Hidden Geometry; confirm Eraser unsoften key (Alt vs Ctrl+Shift); avoid the second mesh clone per Line segment.
<!-- SECTION:FINAL_SUMMARY:END -->
