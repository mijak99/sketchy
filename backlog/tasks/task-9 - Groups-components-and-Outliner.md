---
id: TASK-9
title: Groups, components and Outliner
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T03:48:00Z'
labels:
  - feat
dependencies:
  - TASK-5
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Make Group, Make Component (G), edit context with fading and Esc, instancing, Make Unique, Explode, Outliner panel, Entity Info panel.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Geometry in different groups never merges
- [ ] #2 Editing one component instance changes all
- [ ] #3 Outliner shows nesting
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Core: model.rs (Model, Definition, Instance, Placement; make, make_unique, explode, snapshots), Mesh::mapped, Mesh::merge (shared draw step with transform), Definition::transform for instances, Entity::Instance, select::within with a placement transform and select::transformed, inference over placed meshes (inference::Placed), generic undo History.
2. App: the edit context's definition kept in model coordinates (App::work) and mapped back after each commit; per-definition indexes; picking owner (active, child instance, outside); G dialog, Make Group, context menu, Edit menu items, double-click/Esc/click-outside contexts, Outliner, Entity Info, instance boxes; transform tools take the definition; selection kept after Move/Rotate/Scale.
3. Renderer: GPU buffers per definition, instanced draw with per-instance transform and fade.
4. Docs: specs/groups-components.md (GRP-001..013), selection.md SEL-009 and SEL-007, move-rotate-scale.md intro, design interaction.md (Edit context, Undo, Selection), modeler-ux.md (Groups and components, Context menu).
<!-- SECTION:PLAN:END -->
