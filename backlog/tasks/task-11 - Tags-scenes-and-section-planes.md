---
id: TASK-11
title: Tags, scenes and section planes
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T07:59:00Z'
labels:
  - feat
dependencies:
  - TASK-9
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Tags panel and visibility, scenes with camera/tag/section state and tabs, Section Plane tool clipping in shader.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Tag visibility toggles
- [x] #2 Scene tabs animate the camera
- [x] #3 Section plane cuts the view
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Core: Tag/Scene in model, Instance.tag, Definition.sections (section::SectionPlane with stable id), Model.tags/scenes/active_section/camera, Model::visible(open) filters hidden-tag placements, Model::active_plane, SectionPlane::cut; Camera serde + lerp; Items.sections moved (not copied) by Definition::transform; Entity::Section. File format version 2, version 1 still read via private mirror types. App: Tags panel, Entity Info tag list, Scenes panel + scene tabs with 2 s transition, Section Plane tool, section outlines/picking/context menu Activate+Reverse, cut lines over the viewport, clip uniform in scene.wgsl; save writes the camera, open restores it. Spec docs/specs/tags-scenes-sections.md (SCN-001..009); document-files.md, architecture.md, interaction.md, modeler-ux.md and ADR 0005 (Proposed) updated.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented in 41586cc. Format version 2 (version 1 files still open: Untagged only, zoomed to extents). The camera is written into the file at save and taken back out on open; the in-memory Model.camera stays None.
Decisions: Untagged can be neither hidden nor renamed; tags are not deletable (YAGNI, and deletion would invalidate instance tags held in undo snapshots). Tag visibility, tag add/rename, Activate and scene commands mark the document changed but are not undo steps; tagging an instance, placing, moving, reversing and erasing a section plane are. Section planes live in definitions (like instances) and the active one is named by (placement path, id); a copy (Ctrl+Move) leaves section planes out. Scene transition 2 s with smoothstep; Previous and any navigation stop it. The Name Section Plane dialog of SketchUp is not shown (modeler-ux.md does not list it). Export Section as DXF left to TASK-14.
Review: blockers fixed (active plane resolved at the wrong copy, Previous not stopping a transition, stray cut points near the plane); re-review findings fixed (hidden plane cuts nothing, cut points clamped to edges, Previous test).
Known limitations (should-fix findings kept): picking and snapping still hit geometry the section cut hides; cut lines and section outlines are drawn over the viewport without a depth test (documented in architecture.md); the active plane's path can point at a sibling copy after an earlier instance is erased (falls back to the id); the Tags panel's Add Tag and rename are only covered through App methods, not driven egui widgets; tag names may be empty or duplicated.
Visual check: target/sections.png (sections_screenshot) shows tabs, Tags and Scenes panels, a group cut open by the active plane with thick cut lines and the orange plane with arrows.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Tags (panel, visibility, Entity Info tag list), scenes (panel: add, update, delete, reorder; tabs above the viewport animating the camera over 2 s) and the Section Plane tool (placed on a face, shader clipping, cut lines, Activate/Reverse context menu). Tags, scenes, section planes and the camera are saved in format version 2; version 1 files still open. Spec docs/specs/tags-scenes-sections.md (SCN-001..009); FILE-004/005, architecture, interaction, modeler-ux and ADR 0005 (Proposed) updated. Follow-up candidates: cut-aware picking/snapping, depth-tested cut lines, keeping the active plane's path in step when instances are erased, tag deletion.
<!-- SECTION:FINAL_SUMMARY:END -->
