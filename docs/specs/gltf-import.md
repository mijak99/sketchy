---
capability: glTF import
code: GLTF
---
# glTF import

Purpose: the user brings meshar's fitted primitives, and any other glTF binary, into the model as groups they can edit ([meshar-interop.md](../design/meshar-interop.md), glTF import).

A glTF binary (`.glb`) holds nodes, some of which hold a triangle mesh. The import turns each such node into one group at the top level of the model. glTF is in metres with +Y up; the model is in millimetres with +Z up, so a point (x, y, z) of the file lands at (1000·x, −1000·z, 1000·y), which keeps the file's right-handed axes and winding. Materials and textures are not imported.

## Requirements

### GLTF-001: Import command
Status: approved
The File menu SHALL hold Import... below Save As..., showing the system's file dialog for glTF binaries and DXF drawings (DXF-001). The file picked SHALL be read on another thread with a progress bar and its name in the status bar, and its groups SHALL then be placed at the origin of the model's top level, whatever group is open for editing. Cancelling the dialog SHALL change nothing.

### GLTF-002: One group per mesh node
Status: approved
Each node of the file's default scene, or of its first scene when none is default, that holds a mesh SHALL become one group named after the node, or `Mesh#n` for the first unused n when it has no name. Its geometry SHALL be the node's triangles with the transforms of the node and its parents applied, so every group sits where the file puts it; a node without a mesh SHALL add no group. A mesh node whose mesh has no triangle SHALL add no group.

#### Scenario: Primitives
- GIVEN a file with nodes `floor`, `wall_00` and `box_01_top`, each holding a mesh
- WHEN it is imported
- THEN the model holds three groups with those names, all at the origin of the top level

### GLTF-003: Units and axes
Status: approved
Positions SHALL be multiplied by 1000 and turned from Y up to Z up as the introduction says, so a 4 m wall in a file imports 4000 mm long and its top faces up.

### GLTF-004: Coplanar triangles merge
Status: approved
Triangles of one node that share an edge and lie in one plane, within 0.01 mm (glTF positions are single precision), SHALL import as one face, with only the boundary of their union drawn, so an interior triangle edge is not an edge of the group; a hole in the union SHALL be a hole of the face, and vertices left on a straight boundary SHALL not be kept. Each face SHALL face the way its triangles' counter-clockwise winding does. Triangles that join no coplanar neighbour SHALL import as faces of their own, and a degenerate triangle SHALL be left out.

#### Scenario: A wall of two triangles
- GIVEN a node holding two triangles that make a 4 m by 3 m rectangle
- WHEN it is imported
- THEN its group holds one face and four edges, and pushing that face pulls the whole wall

### GLTF-005: Files that cannot import
Status: approved
A file that is not a glTF binary, whose buffers are not in the binary chunk, that is damaged, or that holds no triangle SHALL fail with a message naming the file and the reason, and SHALL leave the model unchanged. A mesh primitive that is not a list of triangles (points, lines, strips and fans) SHALL be left out, and the status bar SHALL say how many were.

### GLTF-006: Undo
Status: approved
An import SHALL be one undo step named Import, which removes every group it added; redo SHALL bring them back.
