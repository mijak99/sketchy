---
id: TASK-9
title: Groups, components and Outliner
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T03:57:00Z'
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
- [x] #1 Geometry in different groups never merges
- [x] #2 Editing one component instance changes all
- [x] #3 Outliner shows nesting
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented in e0e14f4. Core: model.rs (Model/Definition/Instance/Placement, make, make_unique, explode, per-definition snapshots; definitions are append-only so ids survive undo), Mesh::mapped, Mesh::merge, Definition::transform for instances, select::Entity::Instance and select::transformed, inference over placed meshes (inference::Placed), generic undo::History. App: the edit context's definition is edited in model coordinates (App::work) and mapped back after each commit; per-definition MeshIndex cache and GPU buffers keyed by definition version; instanced rendering with per-instance fade; G dialog (egui Modal), Make Group, context menu, Edit menu items, double-click/Esc/click-outside contexts, Outliner, Entity Info, blue oriented box for selected instances. A copied group shares its definition until opened, then is made unique (SketchUp). Undo/redo that changes a definition holding the open context closes contexts back to it.
Tests: core 9 new (tests/model.rs), app 14 new (GRP-001..013, SEL-009), render fade unit test, GPU screenshot groups_screenshots (target/groups.png, target/group-edit.png) checked by eye. Totals: 192 passed, 7 ignored (6 GPU screenshot tests pass with --ignored, 1 pre-existing ignored core test).
Review: 2 blockers fixed (undo could leave the path pointing at another instance; a clippy allow replaced by a type alias); should-fixes fixed (unique_name ignores orphaned definitions, Make Unique only for components, app-level GRP-003 test, GRP-013 tests). Re-review: no blockers.
Deferred review nits: (1) mapping the working copy back through the inverse context transform can add float drift to untouched vertices inside rotated/moved groups over many edit cycles; (2) Scale grips use model axes, so non-uniform scale of a rotated instance shears it (SketchUp scales along the instance's axes); (3) Entity Info's instance count counts instance records, not drawn instances under copied parents; (4) Make Unique names copies base#n (e.g. Component#1#1); (5) undo::History is generic over its snapshot type.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Groups and components: definitions owning one mesh each with transformed, nested instances; G makes a component (name dialog), Make Group/Make Unique/Explode on the context menu; double-click opens an edit context with everything else faded, Esc or a click outside closes it; Outliner shows nesting and selects; Entity Info names the group/component. Edits touch only the context's definition; inference and picking see every placed instance; renderer draws per-definition buffers instanced. Move/Rotate/Scale change instance transforms and keep the selection (SEL-009 updated). Spec docs/specs/groups-components.md (GRP-001..013); selection, move-rotate-scale, interaction, modeler-ux and architecture docs updated. No new ADR (ADR 0002 covers per-definition meshes). Follow-up candidates: scale instances along their own axes; avoid float drift when mapping edits back into transformed definitions; SketchUp naming for Make Unique copies; Entity Info counts under copied parents.
<!-- SECTION:FINAL_SUMMARY:END -->
