---
id: TASK-19
title: Fast glTF import of large meshes
status: To Do
assignee: []
created_date: '2026-12-18T23:25:00Z'
updated_date: '2026-12-18T23:25:00Z'
labels:
  - perf
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
File > Import... spends ~16 minutes on a 99k-triangle scan: the importer feeds every region boundary through Mesh::add_edge, which scans all vertices and edges per segment. Build the mesh directly from the welded points and each region's boundary loops instead, so import is linear in the triangle count: the scan in under 0.2 s, the primitives file unchanged, one path for editable low-poly and display-only high-poly files.
<!-- SECTION:DESCRIPTION:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->
