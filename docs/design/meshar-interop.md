# meshar interop

What sketchy reads from and writes for meshar, the photogrammetry service. The user moves the files by hand; sketchy never talks to meshar over the network.

## glTF import

| meshar file | Imports as |
|---|---|
| Textured scan (`.glb`) | A **reference scan**: one locked group, rendered textured, not editable. The inference engine snaps to its surface but not to its triangles' vertices or edges, which would be noise. |
| Fitted primitives (`primitives.glb`) | One group per named node (`floor`, `ceiling`, `wall_NN`, `box_NN_<face>`), with coplanar triangles merged back into faces so they can be pushed and pulled at once. |

A primitives file in metres records the scan's scale as `meshar_units_per_m` in its scene extras. A scan is in meshar's model units, so it overlays the primitives once scaled by the inverse of that factor. sketchy applies it whichever arrives first: a scan imported after primitives is scaled on import, and primitives imported after a scan rescale that scan. With no primitives the scan stays in its own units, and the user scales it with the Tape Measure by typing the true length of a known distance.

Any other glTF imports as one group per node, with its materials, and is editable.

## DXF import

meshar's drawings are DXF R2010 in metres: `plan.dxf` and one `wall_NN.dxf` elevation per wall. sketchy reads LINE, LWPOLYLINE, ARC, CIRCLE and TEXT entities from any DXF, in the units its header declares.

- The drawing comes in as one group on the ground plane at the origin, holding one sub-group per DXF layer so that layers never merge or split each other's edges and faces, ready to place with Move and Rotate. An elevation is rotated upright by the user, like any other drawing.
- Each layer's sub-group carries a tag of the layer's name and visibility, so meshar's CUT, VISIBLE, WINDOWS, DOORS, STAIRS, LABELS and ORTHO_FRAME layers show and hide separately, and PHOTO_LINES arrives hidden as meshar writes it.
- Lines that close a coplanar loop form faces, as if drawn with the Line tool, so a plan's wall outline is ready to push up.
- TEXT becomes text labels, so a NOT TO SCALE mark stays visible.
- Other entity types, such as IMAGE (meshar's orthophoto on ORTHO), MTEXT, INSERT, SPLINE and ELLIPSE, are skipped, and the status bar reports how many of each.

## DXF export

A section plane exports its cut as a 2D DXF R2010 in metres, with the units set in its header, looking along the plane's normal. It uses meshar's layer names for the same meaning: CUT for edges cut by the plane and VISIBLE for edges beyond it, so drawings from either tool look alike in a CAD program. Visible tags become further layers with their own names.

## glTF export

The whole model or a selection exports as glTF binary in metres, with materials, for meshar's viewer and other tools.

## Constraints

- There is deliberately no `.skp` import or export: the format is proprietary ([ADR 0001](../adr/0001-rust-wgpu-egui-native-app.md)).
