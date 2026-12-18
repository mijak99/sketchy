# Surface mesh

The geometry of one group or component definition ([ADR 0002](../adr/0002-planar-surface-mesh-per-group.md)), in `sketchy-core` as `mesh::Mesh`. Behaviour is specified in [surface-mesh.md](../specs/surface-mesh.md).

## Structure

- **Vertex**: an f64 position and the edges that meet there.
- **Edge**: two vertices, the faces that use it, and hidden and soft states. An edge can bound any number of faces, or none. The states only change how it is drawn and picked; its parts keep them when it is split.
- **Curve**: an arc, circle or polygon drawn as one: centre, normal, start vector (its length the radius), angle swept and number of segments, and whether it is a polygon. Each of its edges names it (an edge already on a curve keeps that one), the parts of a split edge keep naming it, and erasing heals only edges of the same curve, so a later edit can find and redraw the whole curve. Curves are kept in a vector that is never renumbered; a curve whose edges are all erased stays behind.
- **Face**: a unit normal, an outer loop running counter-clockwise about the normal, and hole loops running clockwise. A loop is a cycle of half-edges; a half-edge is one use of an edge by one face, with the vertex it runs from.

Entities live in vectors and are named by their index. Half-edges belong to faces rather than pairing up as twins, so non-manifold edges (three faces on one edge) and open surfaces need no special case. A loop may pass through a vertex twice, where a hole touches the boundary.

## Adding an edge

`Mesh::add_edge(a, b)` is the one edit; the drawing tools call it once per segment, through `Mesh::add_polyline(points, curve)`, which also names the curve on the edges each segment gave.

1. Each end snaps to the nearest vertex within the tolerance, or becomes a new vertex that splits any edge it lies on. Splitting at a point up to the tolerance off an edge bends it, so its parts are split again at any vertex they pass within the tolerance, and a part that then joins the same two vertices as another edge merges into it.
2. Every edge that crosses the segment adds a vertex at the crossing, splitting that edge.
3. The vertices lying on the segment, in order along it, are joined by edges; parts that already exist are reused, so collinear overlaps share edges. New edges are split at any vertex they pass, as in step 1.
4. Face finding runs in each plane that holds one of these edges and an edge leaving its line, found by following collinear edges along the line; an existing face's plane is taken midway between its farthest-apart vertices.

### Face finding in one plane

The plane's edges are projected onto the coordinate plane most nearly parallel to it, which keeps the coordinates exact. Around each vertex the edges are sorted by angle, and walking each half-edge and turning to the next edge clockwise at each vertex traces the boundary cycles of the plane's regions. Edges with the same cycle on both sides (spurs and bridges) bound no area and are dropped. Counter-clockwise cycles bound regions; each clockwise cycle is a hole of the smallest region containing it.

Only regions with one of the added edges on a cycle change. Such a region keeps the face that lay on that side of its edges before; when two regions share one old face, it was split, and the one with the larger area net of holes keeps it while the other becomes a copy. A region with no old face becomes a new face when an added edge is on its outer cycle; it faces like the face of a region across its outer cycle, such as the face it is a hole in, or else the negative side of the plane's dominant axis.

## Erasing

`Mesh::erase(edges, faces)` is the other edit; the Eraser and Delete call it once per commit.

1. The faces bounded by the erased edges are lost with them. Before anything is removed, each lost face's half-edges are recorded as vertex pairs with the face on their left, seen from its plane's dominant axis, grouped by plane.
2. The erased edges and faces, the lost faces and vertices left with no edge are removed, and the remaining entities renumbered in order.
3. Face finding runs in each recorded plane, filling only regions every one of whose half-edges a lost face covered: two coplanar faces the erased edge divided become one, while a region one of whose sides was empty before stays empty. The new face faces as the lost face along its outer boundary did.
4. At each end of an erased edge left joining exactly two collinear edges with the same states, the two edges become one.

## Drawing and picking

`Mesh::triangles` triangulates a face for the renderer: its loops are projected onto the coordinate plane most nearly parallel to it and triangulated with earcut ([ADR 0004](../adr/0004-earcut-face-triangulation.md)), each triangle turned to run counter-clockwise about the face's normal. `Mesh::face_contains` tests a point in a face's plane against its loops with the exact winding test, for picking faces with a ray.

## Robustness

- Orientation tests (angular order, crossings, point in polygon) use exact predicates from the `robust` crate on unrounded coordinates.
- The tolerance only decides which points are the same point: vertex snapping, a point lying on an edge, two edges meeting, and whether a point lies in a plane.
- `Mesh::check` verifies the invariants; every edit calls it in debug builds.

## Limits

- Snapping, crossing tests and face finding scan the whole mesh, so an edit costs time linear in the mesh's size. A spatial index over vertices and edges is the way to faster edits on large meshes.
- The debug invariant check is quadratic in the number of edges.
- Two edges that each lie within the tolerance of a plane but pass each other farther apart than the tolerance are not split, though they cross in the projection; face finding in that plane then sees a graph that does not lie flat and may miss faces there.
