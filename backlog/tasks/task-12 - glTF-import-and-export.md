---
id: TASK-12
title: glTF import of primitives
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T17:54:00Z'
labels:
  - feat
dependencies:
  - TASK-9
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
File > Import... reads a glTF binary at the origin as one group per mesh node, in mm with Z up, coplanar triangles merged back into faces. Reference scans, meshar_units_per_m scaling and materials follow in the tickets that depend on this one.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each mesh node imports as an editable group with coplanar triangles merged into faces, per docs/specs/gltf-import.md
- [ ] #2 The import is one undo step and a bad file changes nothing
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->
