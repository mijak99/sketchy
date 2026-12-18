---
capability: Surface mesh
code: MESH
---
# Surface mesh

Purpose: every group's geometry is one surface mesh of vertices, edges and planar faces with holes, in which drawn edges stick together where they touch and close into faces as in SketchUp, so the drawing tools only have to add edges.

## Requirements

### MESH-001: Vertex merge
Status: approved
Points closer than the model tolerance of 0.001 mm SHALL be one vertex. Adding an edge whose ends are one vertex SHALL leave the mesh unchanged.

### MESH-002: Crossing edges split
Status: approved
When an added edge crosses an edge of the mesh, both edges SHALL be split at the crossing point. Edges that pass each other farther apart than the tolerance SHALL not be split.

#### Scenario: Two lines crossing
- GIVEN an edge from (0, 0, 0) to (10, 10, 0)
- WHEN an edge from (0, 10, 0) to (10, 0, 0) is added
- THEN the mesh has four edges meeting at a vertex at (5, 5, 0)

### MESH-003: T-junctions and touching vertices
Status: approved
An added edge that ends on an edge SHALL split that edge there, and an added edge that passes through a vertex SHALL be split at it. Edges that only touch at an end SHALL share that vertex.

### MESH-004: Collinear overlaps
Status: approved
An added edge that overlaps collinear edges SHALL share the overlapping parts with them, so no two edges join the same pair of vertices.

#### Scenario: Partial overlap
- GIVEN an edge from x = 0 to x = 10
- WHEN an edge from x = 5 to x = 15 on the same line is added
- THEN the mesh has three edges: 0 to 5, 5 to 10 and 10 to 15

### MESH-005: Closed coplanar loops form faces
Status: approved
When an added edge closes a loop of edges that lie in one plane within the tolerance, the loop SHALL become a face. A loop of edges not in one plane SHALL not form a face.

### MESH-006: An edge across a face splits it
Status: approved
An edge added across a face, from its boundary to its boundary, SHALL split the face into two faces with the original's orientation. The part with the larger area, net of its holes, SHALL keep the original face.

### MESH-007: Faces with holes
Status: approved
A loop added inside a face SHALL become a hole in that face and a new face filling the hole. A loop added around a face in its plane SHALL form a face with a hole where the inner face is. A loop that touches the face's boundary at a single vertex SHALL do the same, the face's boundary passing through that vertex twice.

### MESH-008: Loose edges form no face
Status: approved
An edge that bounds no area, such as an edge ending in the air or a single edge joining two separate loops, SHALL neither form a face nor change the faces it lies on.

### MESH-009: Face orientation
Status: approved
A new face SHALL face the same way as a face in its plane across its outer boundary, such as the face it is a hole in. With no such face, it SHALL face towards the negative side of the axis its plane is most nearly perpendicular to, so a face drawn on the ground faces down, as in SketchUp.

### MESH-010: Invariants
Status: approved
After every edit the mesh SHALL hold the invariants of the architecture: faces planar within the tolerance, no two vertices within the tolerance, no edge crossing another or passing through a vertex. In debug builds every edit SHALL check them and stop the program when one fails.

### MESH-011: Erasing edges
Status: approved
Erasing an edge SHALL remove it and every face it bounds, and SHALL remove vertices left with no edge. Erasing a face SHALL remove only the face.

### MESH-012: Coplanar faces merge
Status: approved
Where erasing edges leaves a closed region of a plane that the removed faces covered completely, the region SHALL become one face, facing as the removed face along its outer boundary did.

#### Scenario: Erasing the edge between two coplanar faces
- GIVEN a rectangle split into two faces by an edge across it
- WHEN that edge is erased
- THEN the mesh has one face covering the whole rectangle and four edges

### MESH-013: Collinear edges heal
Status: approved
Where erasing edges leaves a vertex joining exactly two collinear edges with the same hidden and soft state, those edges SHALL become one edge.

### MESH-014: Hidden and soft edges
Status: approved
An edge SHALL carry hidden and soft states that leave its geometry and faces unchanged. The parts of a split edge SHALL keep its states.

### MESH-015: Curves
Status: approved
The edges of one arc, circle or polygon that were on no curve before SHALL name one curve record holding its centre, normal, start, angle swept, number of segments and whether it is a polygon, so it can be edited as one. The parts of a split edge SHALL keep its curve, and erasing edges SHALL heal only edges of the same curve.
