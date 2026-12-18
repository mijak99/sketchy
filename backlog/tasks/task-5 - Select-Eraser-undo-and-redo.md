---
id: TASK-5
title: Select, Eraser, undo and redo
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T00:03:00Z'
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
- [ ] #1 Selection rules per modeler-ux.md
- [ ] #2 Ctrl+Z/Ctrl+Y restore exact mesh state
- [ ] #3 Eraser Shift hides, Ctrl softens, Alt unsoftens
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
<!-- SECTION:NOTES:END -->
