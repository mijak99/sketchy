# meshar interop

What sketchy reads from and writes for meshar, the photogrammetry service. The user moves the files by hand; sketchy never talks to meshar over the network.

## glTF import

| meshar file | Imports as |
|---|---|
| Textured scan (`.glb`) | A **reference scan**: one locked group, rendered textured, not editable. The inference engine snaps to its surface but not to its triangles' vertices or edges, which would be noise. |
| Fitted primitives (`primitives.glb`) | One group per named node (`floor`, `ceiling`, `wall_NN`, `box_NN_<face>`), with coplanar triangles merged back into faces so they can be pushed and pulled at once. |

A primitives file in metres records the scan's scale as `meshar_units_per_m` in its scene extras. A scan is in meshar's model units, so it overlays the primitives once scaled by the inverse of that factor. sketchy applies it whichever arrives first: a scan imported after primitives is scaled on import, and primitives imported after a scan rescale that scan. With no primitives the scan stays in its own units, and the user scales it with the Tape Measure by typing the true length of a known distance.

Any other glTF imports as one group per node, and is editable. Both come in at the origin of the top level, in millimetres with Z up, as [gltf-import.md](../specs/gltf-import.md) specifies.

### How a node becomes a group

`sketchy_core::gltf_import::import` reads a glTF binary with the `gltf` crate ([ADR 0009](../adr/0009-gltf-crate.md)) and returns the groups to add, so it is tested without a window. For each mesh node it applies the node's world transform and the unit and axis change to every triangle, welds vertices onto a grid of 0.01 mm, and gathers the triangles into planar components: triangles that share an edge and whose planes agree within 0.01 mm, which absorbs the single-precision positions glTF stores. The boundary of a component is the directed edges whose reverse no triangle of it has; they chain into loops, vertices where a loop runs straight on are dropped, and `Mesh::add_polyline` draws each loop, which forms the face as drawing it by hand would. A loop that bounds a hole fills in its own face, which is erased again; each face is turned to the way its triangles' winding faces. The app shell reads the file on a background thread like a document ([document-files.md](../specs/document-files.md)) and adds the definitions as one undo step.

## DXF import

meshar's drawings are DXF R2010 in metres: `plan.dxf` and one `wall_NN.dxf` elevation per wall. sketchy reads LINE, LWPOLYLINE, ARC, CIRCLE and TEXT entities from any DXF, in the units its header declares.

- The drawing comes in as one group on the ground plane at the origin, holding one sub-group per DXF layer so that layers never merge or split each other's edges and faces, ready to place with Move and Rotate. An elevation is rotated upright by the user, like any other drawing.
- Each layer's sub-group carries a tag of the layer's name and visibility, so meshar's CUT, VISIBLE, WINDOWS, DOORS, STAIRS, LABELS and ORTHO_FRAME layers show and hide separately, and PHOTO_LINES arrives hidden when meshar turns its layer off; the DXF reader does not expose the frozen flag, so a frozen layer reads visible ([ADR 0010](../adr/0010-dxf-crate.md)).
- Lines that close a coplanar loop form faces, as if drawn with the Line tool, so a plan's wall outline is ready to push up.
- TEXT is skipped until text labels exist; once the Text tool has landed, TEXT imports as labels, so a NOT TO SCALE mark stays visible.
- Other entity types, such as IMAGE (meshar's orthophoto on ORTHO), MTEXT, INSERT, SPLINE and ELLIPSE, are skipped, and the status bar reports how many of each.

### How a drawing becomes groups

`sketchy_core::dxf_import::import` reads a DXF with the `dxf` crate ([ADR 0010](../adr/0010-dxf-crate.md)) and returns the layers and skipped entities, so it is tested without a window. Each entity draws into its layer's mesh with `Mesh::add_edge` and `Mesh::add_polyline`, scaled from the file's units to millimetres, so a closed coplanar loop forms a face as drawing it by hand would; each layer keeps its own mesh, so layers never share edges or faces. The app shell reads the file on a background thread like a document ([document-files.md](../specs/document-files.md)) and adds the drawing group and its sub-groups as one undo step. To edit a layer, open the drawing group and then the layer group, by double-clicking each in the viewport or its row in the Outliner.

## DXF export

A section plane exports its cut as a 2D DXF R2010 in metres, with the units set in its header, looking along the plane's normal. It uses meshar's layer names for the same meaning: CUT for edges cut by the plane and VISIBLE for edges beyond it, so drawings from either tool look alike in a CAD program. Visible tags become further layers with their own names, holding the edges beyond the cut of what is on them; what the plane cuts is on CUT whatever its tag. Edges behind faces are drawn too: there is no hidden-line removal.

`sketchy_core::dxf_export::export` makes the file's bytes from the placements the viewport draws, writing the group codes itself ([ADR 0011](../adr/0011-dxf-export-written-by-hand.md)), so it is tested without a window, and by reading its files back with the `dxf` crate. The app shell writes them on a background thread ([dxf-export.md](../specs/dxf-export.md)).

## glTF export

The whole model or a selection exports as glTF binary in metres, with materials, for meshar's viewer and other tools.

## Constraints

- There is deliberately no `.skp` import or export: the format is proprietary ([ADR 0001](../adr/0001-rust-wgpu-egui-native-app.md)).
