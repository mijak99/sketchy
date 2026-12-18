---
id: TASK-12
title: glTF import of primitives
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-18T18:40:00Z'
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
- [x] #1 Each mesh node imports as an editable group with coplanar triangles merged into faces, per docs/specs/gltf-import.md
- [x] #2 The import is one undo step and a bad file changes nothing
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implementation: sketchy_core::gltf_import (import, Imported::add_to) reads a GLB with the gltf crate (ADR 0009); the app's File > Import... runs it on a background thread (Job::Import) and adds the groups to ROOT as one "Import" undo step. No file format change. Tests: crates/core/tests/gltf_import.rs (GLTF-002..005, 17 tests, hand-built GLBs incl. a turned per-face-vertex box, holes, mirrored nodes, overlapping triangles, node loops) and two app tests in ui.rs (GLTF-001/005/006, import with a group open).
Decisions beyond the spec text: coplanar and weld tolerance is 0.01 mm, not the mesh's 0.001 mm, because glTF positions are f32; boundary vertices are projected onto the region's plane. A node reached twice or nested deeper than 256 fails as damaged. Axes follow the glTF spec (Y up); not yet checked against a real meshar file.
Independent review: 2 blockers (panic on overlapping coplanar triangles, stack overflow on self-child nodes) fixed, plus empty-group, error-text, missing-test and stale-doc findings; the re-review found a broken index accessor importing wrong geometry and a node-DAG blow-up, both fixed.
Known and accepted: the "Imported N groups" status text stays until the next save (it shares the Saved label); cancel() runs when an import completes, dropping a tool operation begun during loading; default-scene-vs-first-scene and external-buffer files are untested; Mesh::add_edge is quadratic, so very large triangle soups import slowly in debug builds (no cancel on the progress bar). Materials, textures, scan overlay and meshar_units_per_m are TASK-17; export is TASK-18.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
File > Import... reads a .glb as one group per mesh node at the top-level origin (mm, Z up), coplanar triangles merged into faces with holes and winding kept, one undo step, bad files fail with a message and change nothing. Spec docs/specs/gltf-import.md (GLTF-001..006), ADR 0009 (gltf crate, proposed), design meshar-interop.md updated. cargo test, clippy and devkit check are clean. Follow-up candidates (pre-existing): Mesh::add_edge is O(n) per edge so big meshes import slowly; the status-bar label shares the Saved slot.
<!-- SECTION:FINAL_SUMMARY:END -->
