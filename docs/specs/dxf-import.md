---
capability: DXF import
code: DXF
---
# DXF import

Purpose: the user brings meshar's drawings, and any other DXF, into the model as groups they can edit ([meshar-interop.md](../design/meshar-interop.md), DXF import).

A DXF drawing holds entities on layers, with the file's units in its header. The import turns each layer that drew something into one sub-group under a single drawing group at the top level, tagged with the layer's name and visibility. Drawing coordinates map straight to model coordinates (x, y, z), so a plan lands on the ground plane. Materials are not imported.

## Requirements

### DXF-001: Import command
Status: approved
The File menu's Import... SHALL show the system's file dialog for glTF binaries and DXF drawings. A file ending `.dxf`, in any case, SHALL be read as a DXF drawing, anything else as a glTF binary. The file picked SHALL be read on another thread with a progress bar and its name in the status bar, and cancelling the dialog SHALL change nothing.

### DXF-002: Layout
Status: approved
The drawing SHALL come in as one group named after the file, without its `.dxf` extension, at the top level origin, whatever group is open for editing. The group SHALL hold one sub-group per layer that drew something, named after the layer, in the order the layers first drew something.

#### Scenario: Primitives
- GIVEN a drawing with layers `CUT` and `VISIBLE`, `VISIBLE` drawing first
- WHEN it is imported
- THEN the model holds one group named after the file, with sub-groups `CUT` and `VISIBLE` in the order the layers first drew

### DXF-003: Units
Status: approved
Coordinates SHALL be scaled from the file's units to millimetres: metres by 1000, millimetres by 1, centimetres by 10, inches by 25.4, feet by 304.8. A header that declares no units SHALL be read as millimetres, and the status bar SHALL say so. Any other unit SHALL make the file fail with a message.

#### Scenario: A plan in metres
- GIVEN a metres drawing holding a closed LWPOLYLINE 4 by 3
- WHEN it is imported
- THEN its sub-group holds one face 4000 by 3000 mm

### DXF-004: Lines and polylines
Status: approved
A LINE SHALL draw an edge between its two points. An LWPOLYLINE SHALL draw edges between its vertices, closing them when its closed flag is set. A vertex with a bulge `b` SHALL make the segment to the next vertex an arc bulging towards the point at half the chord plus the bulge offset, `b` being the tangent of a quarter of the included angle, positive counter-clockwise; a bulge of zero draws the straight segment.

#### Scenario: A closed rectangle
- GIVEN a closed LWPOLYLINE with four vertices and no bulges
- WHEN it is imported
- THEN its layer's sub-group holds one face bounded by four edges

### DXF-005: Arcs and circles
Status: approved
An ARC SHALL draw from its start angle to its end angle, in degrees, counter-clockwise about +Z; an end angle not after the start SHALL add 360. A CIRCLE SHALL draw a full turn. Both SHALL be drawn as curves of 24 segments per full turn, at least 2 segments, and kept as a Curve record. An ARC, CIRCLE or LWPOLYLINE whose extrusion direction is not +Z SHALL be skipped and counted under its type.

### DXF-006: Faces
Status: approved
Edges SHALL be drawn with `Mesh::add_polyline`, so a closed coplanar loop forms a face as drawing it with the Line tool does. Layers SHALL never share edges or faces: each layer's entities draw into its own mesh.

#### Scenario: Pulling a wall
- GIVEN an imported closed outline of lines on layer CUT, which forms one face
- WHEN the user opens the drawing group, then the CUT group, and pulls its face with Push/Pull
- THEN the layer's sub-group holds a solid

### DXF-007: Layers as tags
Status: approved
Each layer's sub-group SHALL carry a tag named after the layer. A layer whose name matches an existing tag SHALL reuse that tag and leave its visibility alone; otherwise a tag SHALL be added, visible unless the layer is off.

#### Scenario: An off layer
- GIVEN a drawing with layer `PHOTO_LINES` off
- WHEN it is imported
- THEN its sub-group's tag is hidden, and a second import reuses the tag without changing its visibility

### DXF-008: Skipped entities
Status: approved
Every entity other than LINE, LWPOLYLINE, ARC and CIRCLE, including TEXT, IMAGE, MTEXT, INSERT, SPLINE and ELLIPSE, SHALL be left out, and the status bar SHALL say how many of each type were, as in "Imported plan.dxf: 7 layers, skipped 3 SPLINE, 1 TEXT".

### DXF-009: Files that cannot import
Status: approved
A file that is not a DXF drawing, that is damaged, that declares an unsupported unit, or that holds no entity sketchy reads SHALL fail with a message naming the file and the reason, and SHALL leave the model unchanged.

### DXF-010: Undo
Status: approved
An import SHALL be one undo step named Import, which removes the drawing group it added; redo SHALL bring it back. Tags added by the import SHALL stay after an undo.