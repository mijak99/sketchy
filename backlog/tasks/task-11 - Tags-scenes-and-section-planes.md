---
id: TASK-11
title: Tags, scenes and section planes
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T07:51:00Z'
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
- [ ] #1 Tag visibility toggles
- [ ] #2 Scene tabs animate the camera
- [ ] #3 Section plane cuts the view
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Core: Tag/Scene in model, Instance.tag, Definition.sections (section::SectionPlane with stable id), Model.tags/scenes/active_section/camera, Model::visible(open) filters hidden-tag placements, Model::active_plane, SectionPlane::cut; Camera serde + lerp; Items.sections moved (not copied) by Definition::transform; Entity::Section. File format version 2, version 1 still read via private mirror types. App: Tags panel, Entity Info tag list, Scenes panel + scene tabs with 2 s transition, Section Plane tool, section outlines/picking/context menu Activate+Reverse, cut lines over the viewport, clip uniform in scene.wgsl; save writes the camera, open restores it. Spec docs/specs/tags-scenes-sections.md (SCN-001..009); document-files.md, architecture.md, interaction.md, modeler-ux.md and ADR 0005 (Proposed) updated.
<!-- SECTION:PLAN:END -->
