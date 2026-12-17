---
id: TASK-3
title: Surface mesh core
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T23:19:00Z'
labels:
  - feat
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Half-edge mesh of planar faces with holes (ADR 0002): add edge with splitting and vertex merge, face finding for closed coplanar loops, face splitting by an edge, exact predicates. Headless, fully unit-tested.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Edges crossing in one mesh split at the crossing
- [x] #2 A closed coplanar loop forms a face; an edge across a face splits it
- [x] #3 Faces with holes
- [x] #4 Invariants checked in debug builds
- [x] #5 Tests name requirement IDs
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Spec docs/specs/surface-mesh.md (MESH-001..010). Design docs/design/surface-mesh.md, linked from architecture.md. crates/core/src/mesh.rs: Mesh with vertices/edges/faces (faces hold half-edge loops; edges list their faces), add_edge (snap, split at crossings/T-junctions/overlaps, per-plane face finding via exact angular traversal, hole assignment), check() run after every edit in debug builds. robust crate for orient2d (ADR 0001). Tests in crates/core/tests/mesh.rs. No UX impact.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Spec: MESH-001..MESH-010 (docs/specs/surface-mesh.md). Design: docs/design/surface-mesh.md, linked from architecture.md.

Implemented in bd3bdd2.
- crates/core/src/mesh.rs: Mesh (vertices, edges, faces in dense Vecs, ids are indices). Faces hold loops of half-edges (edge + from vertex); edges list their faces, so non-manifold edges and open surfaces need no special case. Only dependency added: robust 1.2 (named in ADR 0001).
- add_edge: snap ends (TOLERANCE = 0.001 mm), exact crossing tests (orient2d in the coordinate plane most parallel to both edges), T-junction and collinear-overlap splitting, cascade split when a split bends an edge onto a nearby vertex, merge of edges that then join the same vertices, then face finding per plane (exact angular sort, cycle tracing, bridge removal, hole assignment by exact winding test).
- Judgement calls: new faces face the negative side of the plane's dominant axis (ground faces down, as in SketchUp), or like a coplanar neighbour across their outer boundary (e.g. the face they are a hole in); the split part with the larger net area keeps the original face id. Retracing an edge to re-form an erased face is not specified (no erase yet).
- check() verifies all invariants (O(E^2)); add_edge calls it in debug builds.
- Review: 3 blockers (collinear closing segment formed no face; within-tolerance split bending onto a nearby vertex; deferral comment) and should-fix (hole orientation) fixed; nits (net-area split, mid-plane planarity check) fixed. Re-review blocker (bent split creating duplicate edges) fixed with merge + tests. Left as documented limit: edges within tolerance of a plane but more than tolerance apart where they cross in projection are not split, so that plane may miss faces (design Limits).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Headless surface mesh in sketchy-core (crates/core/src/mesh.rs): add_edge merges vertices within 0.001 mm, splits edges at crossings, T-junctions and collinear overlaps, and forms planar faces with holes from closed coplanar loops; an edge across a face splits it. Orientation and crossing tests use exact predicates (robust crate); tolerances only decide which points are the same. Invariants checked after every edit in debug builds. Spec MESH-001..010, design docs/design/surface-mesh.md. 26 mesh tests (degenerate cases: collinear overlaps, T-junctions, holes, pinched holes, corner-touching loops, shallow crossings, within-tolerance bends); clippy and devkit check clean. Follow-up candidates: spatial index for the linear scans (TASK-4's inference index could serve it); edges within tolerance of a plane that cross only in projection.
<!-- SECTION:FINAL_SUMMARY:END -->
