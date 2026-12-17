---
id: TASK-3
title: Surface mesh core
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T23:08:00Z'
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
- [ ] #1 Edges crossing in one mesh split at the crossing
- [ ] #2 A closed coplanar loop forms a face; an edge across a face splits it
- [ ] #3 Faces with holes
- [ ] #4 Invariants checked in debug builds
- [ ] #5 Tests name requirement IDs
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Spec docs/specs/surface-mesh.md (MESH-001..010). Design docs/design/surface-mesh.md, linked from architecture.md. crates/core/src/mesh.rs: Mesh with vertices/edges/faces (faces hold half-edge loops; edges list their faces), add_edge (snap, split at crossings/T-junctions/overlaps, per-plane face finding via exact angular traversal, hole assignment), check() run after every edit in debug builds. robust crate for orient2d (ADR 0001). Tests in crates/core/tests/mesh.rs. No UX impact.
<!-- SECTION:PLAN:END -->
