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

## Push/Pull

`Mesh::push_pull(face, distance, copy)` (in `pushpull.rs`) builds on the two edits above rather than editing loops itself:

1. It lists the faces the push makes, as polygons: the moved face, a side quad for each half-edge of the face's loops, and for a face with empty space behind it (a ray back from its interior meets no face, or the front of one) the face itself left behind. Each has the way it should face: out of the material when it adds material (pulling out, or any face with empty space behind it), into the space left when it removes it (pushing in).
2. Unless copying, or the face has empty space behind it, the face is erased (only the face).
3. The moved loops are added with `add_polyline`, a run of edges on one curve at a time so the moved run names a moved copy of the curve, then an edge from each vertex to its moved place. Face finding forms the new faces and splits the existing faces they lie on.
4. Each face with a vertex on the push's segments whose interior point lies in one of the listed polygons is checked against the mesh from before: where no face lay there it is turned to face the way listed; where a face facing the other way lay there, it is erased, which is how pushing onto a parallel face cuts a hole and pushing a box's top down lowers it. A face in none of the polygons where no face was (filling a hole of the moved face) is erased too.
5. Edges along the push's segments left with no face are erased; edges from a vertex between two segments of one curve are softened; and edges along the segments between two faces facing the same way are erased, so the faces merge (MESH-012) and a box pulled taller keeps no line round it.

## Transform

`Mesh::transform(items, transforms, copy, fold)` (in `transform.rs`) moves, rotates or scales by redrawing, as Push/Pull does, rather than moving vertices in place, so geometry it lands on merges and splits as drawn geometry does:

1. The moved vertices are those of the items. Without copying, every edge and face with a moved vertex is redrawn, so what joins the items stretches; when copying, only the items' own edges and faces are, once per transform.
2. Each redrawn face's loops, with moved vertices transformed, are checked for flatness. A flat one is listed as a polygon with the way it should face: the normal its loop runs counter-clockwise about, turned round when the transform mirrors. One that would bend refuses the whole transform unless folding, when its triangles are listed instead and their diagonals drawn as fold edges.
3. Without copying, the redrawn edges are erased (losing the redrawn faces); then each is added again transformed, naming a transformed copy of its curve when the whole curve moves by a rigid or uniform transform, and the fold edges are added.
4. Each face on the added edges is turned the way the listed polygon it lies in faces, where no face other than a redrawn one lay before; one in no polygon where no face lay is erased, as is a face a copy's edges alone would close. Hidden and soft states return to the redrawn edges, and fold edges left between two faces in one plane are erased.

## Drawing and picking

`Mesh::triangles` triangulates a face for the renderer: its loops are projected onto the coordinate plane most nearly parallel to it and triangulated with earcut ([ADR 0004](../adr/0004-earcut-face-triangulation.md)), each triangle turned to run counter-clockwise about the face's normal. `Mesh::face_contains` tests a point in a face's plane against its loops with the exact winding test, for picking faces with a ray.

## Robustness

- Orientation tests (angular order, crossings, point in polygon) use exact predicates from the `robust` crate on unrounded coordinates.
- The tolerance only decides which points are the same point: vertex snapping, a point lying on an edge, two edges meeting, and whether a point lies in a plane.
- `Mesh::check` verifies the invariants; every edit calls it in debug builds.

## Limits

- Snapping, crossing tests and face finding scan the whole mesh, so an edit costs time linear in the mesh's size. A spatial index over vertices and edges is the way to faster edits on large meshes.
- The debug invariant check is quadratic in the number of edges.
- A transform redraws every edge on a moved vertex, so it costs as much as drawing them, and judges each face it forms by one interior point, as Push/Pull does.
- Push/Pull finds the vertices, faces and edges of the push by testing each against its segments, in time proportional to the mesh times the face's edges, and tests each face it finds against every face from before.
- A face that only partly coincides with an existing face is judged by one interior point. Curved side faces are drawn flat-shaded; their soft edges are hidden but the shading is not smoothed.
- Two edges that each lie within the tolerance of a plane but pass each other farther apart than the tolerance are not split, though they cross in the projection; face finding in that plane then sees a graph that does not lie flat and may miss faces there.
