---
capability: Shape tools
code: SHAPE
---
# Shape tools

Purpose: the user draws rectangles, circles, polygons and arcs with SketchUp's Rectangle, Rotated Rectangle, Circle, Polygon, Arc and 2 Point Arc tools, with the same clicks, modifier keys and typed values ([modeler-ux.md](../design/modeler-ux.md)).

The shape's first click sets its drawing plane: the plane of the face under the cursor, or with no face there the horizontal plane through the click. Until the last click a shape is only a preview.

## Requirements

### SHAPE-001: Starting the tools
Status: approved
The R, C and A keys SHALL make Rectangle, Circle and 2 Point Arc the active tool. Each of the six tools SHALL be started by its toolbar button and its Draw menu item. The status bar SHALL show the tool's hint for its next click with its modifier keys, and the Measurements box SHALL be labelled Dimensions for Rectangle; Length, then Width, Angle for Rotated Rectangle; Sides, then Radius for Circle and Polygon; Length, then Bulge for 2 Point Arc; and Radius, then Angle for Arc.

### SHAPE-002: Points on the drawing plane
Status: approved
A point given after a shape's first click, where the drawing plane fixes it, SHALL lie in the drawing plane: an inferred endpoint, midpoint, intersection or point on an edge projected onto the plane; otherwise the inferred point when it lies in the plane, else where the cursor's ray meets the plane.

### SHAPE-003: Rectangle
Status: approved
A click SHALL set a corner and the next click the opposite corner of a rectangle whose sides run along the drawing plane's axes: the red axis projected onto the plane, or the green axis on a plane facing red, and the direction perpendicular to it. With no face under the first corner, the drawing plane SHALL be the red-green, red-blue or green-blue plane through the first corner along whose normal the cursor is nearest the corner, the red-green plane when the blue extent ties, so a rectangle can stand upright. Holding Alt SHALL make the first click the rectangle's centre. A typed `length,width` SHALL draw a rectangle of that size, length along the first axis, towards the cursor's quadrant, or away from it for a negative value; from the centre it is the whole size. A rectangle with a side shorter than the tolerance SHALL not be drawn.

#### Scenario: Typed size from the centre
- GIVEN the Rectangle tool, Alt held and a first click at (0, 0, 0) on the ground
- WHEN the user types `2000,1000` and Enter
- THEN the model has a 2000 × 1000 mm face from (-1000, -500, 0) to (1000, 500, 0)

### SHAPE-004: Rotated Rectangle
Status: approved
A click SHALL set the first corner, the next click the second corner, making the first side, and the third click the far side: perpendicular to the first side at any angle about it, at the cursor's distance from it. A typed length SHALL set the first side's length towards the cursor; a typed `width,angle` SHALL set the far side's distance and its angle in degrees from the drawing plane, on the cursor's side of the first side, turning towards the plane's normal. Holding Shift SHALL lock the current inference, fixing the direction and plane; holding Alt (Command on macOS) SHALL keep the points after the first in the drawing plane.

#### Scenario: A wall from a typed angle
- GIVEN the Rotated Rectangle tool with corners at (0, 0, 0) and (3000, 0, 0) on the ground and the cursor on the positive green side
- WHEN the user types `2400,90` and Enter
- THEN the model has a vertical 3000 × 2400 mm face from (0, 0, 0) to (3000, 0, 2400)

### SHAPE-005: Circle and Polygon
Status: approved
A click SHALL set the centre and the next click a vertex, giving the radius and where the first segment starts. A circle SHALL have 24 segments and a polygon 6 sides unless set otherwise. A typed length SHALL set the radius towards the cursor. A typed count such as `12s`, from 3 to 999, SHALL set the number of segments or sides: before the centre for the shapes to come, during a shape for it, and after a shape by redrawing it. Holding Shift SHALL lock the current inference.

### SHAPE-006: 2 Point Arc
Status: approved
A click SHALL set the start, the next click the end and the third the bulge: the arc's distance from the middle of the chord, perpendicular to the chord on the cursor's side, in the plane holding the chord that is nearest the drawing plane: the drawing plane itself when the chord lies in it, tilted about the chord otherwise. A typed length SHALL set the chord's length after the first click and the bulge after the second. After the second click a typed radius such as `500r` SHALL bulge the arc to that radius, keeping it shallower or deeper than a half circle as it is, and `12s` SHALL set its segments; an arc has 12 segments unless set otherwise. The arrow keys SHALL lock the direction as in the Line tool.

#### Scenario: Half circle
- GIVEN the 2 Point Arc tool with clicks at (0, 0, 0) and (1000, 0, 0)
- WHEN the user types `500` and Enter with the cursor on the positive green side
- THEN the model has a 12-edge half circle of radius 500 mm centred on (500, 0, 0) through (500, 500, 0)

### SHAPE-007: Arc
Status: approved
A click SHALL set the centre, the next click the start, giving the radius, and the third the end, at the angle the cursor has swept round the centre from the start, which SHALL follow the cursor past a half turn up to a full turn. A typed length SHALL set the radius towards the cursor; after the second click a typed number SHALL set the angle swept in degrees, in the direction swept so far, and `12s` its segments. The arrow keys SHALL lock the direction as in the Line tool.

### SHAPE-008: Preview
Status: approved
Until the shape's last click, it SHALL show as a preview following the inferred point, and the Measurements box SHALL show its current size; the model SHALL not change.

### SHAPE-009: Faces
Status: approved
A shape's edges SHALL be added to the mesh as the Line tool's are, so a closed shape forms a face, a shape drawn on a face splits it, and a shape crossing edges splits them.

#### Scenario: A circle on a face
- GIVEN a 2000 × 2000 mm face on the ground
- WHEN a circle of radius 500 mm is drawn at its middle
- THEN the face has a 24-sided hole filled by a new face

### SHAPE-010: Changing the last shape
Status: approved
A value typed after a shape is drawn, and before the next shape is started, SHALL redraw that shape with the value as if it had been typed before its last click, replacing it in the same undo step.

### SHAPE-011: Esc
Status: approved
Esc SHALL discard the shape in progress and leave the model unchanged.
