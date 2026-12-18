---
id: TASK-7
title: Push/Pull
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T02:56:00Z'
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
- [ ] #1 Extrusion creates side faces
- [ ] #2 Pushing to a parallel face behind cuts a hole
- [ ] #3 Double-click repeats last distance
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
