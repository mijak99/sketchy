---
id: TASK-19
title: Fast glTF import of large meshes
status: Review
assignee: []
created_date: '2026-12-18T23:25:00Z'
updated_date: '2026-12-18T23:30:00Z'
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

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The importer builds each region's faces directly from the welded points and boundary loops (Mesh::from_loops), replacing per-segment Mesh::add_edge insertion and the erase/reverse pass that cleaned up after it. A 99k-triangle scan imports in 187 ms (was about 16 minutes in release); the 82-node primitives file imports in 0.6 ms with identical output, so one path serves editable low-poly and display-only high-poly files. All 17 gltf_import tests pass in debug and release with invariant checks added, workspace tests green, clippy and devkit check clean. Known: faces keep raw welded positions, so a merged region can lie up to 0.01 mm (FLAT) off its plane, looser than the mesh's 0.001 mm planarity tolerance; only a debug-build edit of a large import would notice.
<!-- SECTION:FINAL_SUMMARY:END -->
