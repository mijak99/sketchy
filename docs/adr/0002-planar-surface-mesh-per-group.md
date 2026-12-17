# 0002. Planar surface mesh per group, not a solid kernel
Status: Accepted
Date: 2026-12-17

## Context

Push/pull modelling works on surfaces: edges and planar faces that stick together where they touch, inside groups that keep them apart. Architecture and construction models are almost entirely planar. Curves appear as segmented arcs and circles. Edits must stay fast on models with hundreds of thousands of faces.

## Decision

- The model is a surface model: vertices, edges and planar faces with holes, held in a half-edge mesh. Curves are segmented, with arc metadata kept so they can be edited as one.
- Each group or component definition owns its own mesh. Geometry merges and splits only within one mesh, so an edit touches only the mesh of the group being edited.
- Meshes need not be closed or manifold. Solid checks and booleans come later as ops over meshes that are closed.
- Undo snapshots the meshes a commit touches.

## Alternatives

- **B-rep solid kernel (OpenCascade, truck)**: built for exact curved solids, which these models rarely need. Push/pull and sticky edges on open surfaces don't fit a solid model, and the kernel adds a large dependency.
- **One mesh for the whole model**: every edit and index rebuild would scale with the model, and groups would need a second mechanism to stop geometry merging.
- **Indexed triangle soup**: simple to render, but faces with holes, edge selection and face finding need the adjacency a half-edge mesh keeps.
- **Operation log instead of snapshots for undo**: smaller in memory, but every op needs a correct inverse; snapshots of one group are cheap enough.

## Consequences

- Face finding (closing loops into faces) and edge intersection are the hardest code and need the most tests.
- Exact predicates and a vertex-merge tolerance are needed from the first op.
- Curved solids are approximated by segments, as in SketchUp.
