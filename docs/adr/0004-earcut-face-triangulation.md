# 0004. Faces triangulated with the earcut crate
Status: Proposed
Date: 2026-12-18
Specs: NAV-015

## Context

The renderer draws faces as triangles, and a face is a planar polygon with any number of holes whose boundary may touch itself at a vertex ([surface-mesh.md](../design/surface-mesh.md)). Turning such a polygon into triangles needs hole bridging and ear clipping that copes with collinear and coincident points. The rest of the mesh already decides orientation exactly with the `robust` crate.

## Decision

`Mesh::triangles` projects a face onto the coordinate plane most nearly parallel to it and triangulates it with the `earcut` crate (a Rust port of mapbox/earcut, MIT or Apache-2.0, depending only on `num-traits`), then orders each triangle counter-clockwise about the face's normal.

## Alternatives

- **Writing ear clipping with hole bridging ourselves**: a few hundred lines with many degenerate cases that earcut already handles and tests.
- **A constrained Delaunay triangulator (spade) or a tessellator (lyon)**: better-shaped triangles or curves, but larger dependencies than drawing flat faces needs.

## Consequences

- One small dependency in `sketchy-core`.
- earcut works in floating point and can return fewer triangles than the face needs for badly degenerate polygons; such a face would show a gap, not corrupt the model, since triangles are used only for drawing.
- Section caps and exports that need triangles can reuse `Mesh::triangles`.
