---
id: TASK-3
title: Surface mesh core
status: To Do
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T22:35:00Z'
labels:
  - feat
dependencies:
  - TASK-2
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
