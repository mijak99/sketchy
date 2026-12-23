---
capability: Drawing axes
code: AXES
---
# Drawing axes

Purpose: the user turns the red, green and blue axes to a model that does not lie along them, such as a building at an angle, so that tools snap along its walls, as with SketchUp's Axes tool ([modeler-ux.md](../design/modeler-ux.md), Tools table).

The drawing axes are an origin and three directions at right angles, red, green and blue, which start as the model's X, Y and Z. They steer inferences and locks. The ground plane, the standard views, the plane a shape is drawn on and the way a rectangle's sides run in it, the grips of Scale and coordinates in files stay with X, Y and Z.

## Requirements

### AXES-001: Starting the tool
Status: approved
The toolbar button and the Tools menu item SHALL make Axes the active tool. The status bar SHALL ask in turn: "Select the new origin.", "Select a point on the red axis." and "Select a point in the green axis direction.". Esc SHALL drop the clicks made. The Measurements box SHALL show nothing.

### AXES-002: Placing the axes
Status: approved
The first click SHALL pick the origin, the second a point the red axis runs through, and the third the side the green axis lies on, square to the red axis; the blue axis SHALL be at right angles to both, so that the three are right-handed. The axes under way SHALL show as a preview, and after the third click the axes drawn SHALL move. A second click on the origin SHALL be refused with "Click away from the origin.", and a third on the red axis with "Click away from the red axis.", leaving the earlier clicks. Placing the axes SHALL be a change to save, but no undo step.

#### Scenario: Axes along a wall at 45 degrees
- GIVEN the Axes tool in the top view
- WHEN the user clicks (300, 100, 0), then (800, 600, 0), then (300, 800, 0)
- THEN the axes meet at (300, 100, 0) with red along (1, 1, 0), green along (-1, 1, 0) and blue up

### AXES-003: Inference follows
Status: approved
The axis inferences (INF-004), from-point lines (INF-006), arrow-key locks (INF-011), and the planes and colour of the protractor (XFORM-008, GUIDE-010) SHALL use the drawing axes' directions.

### AXES-004: Saved with the document
Status: approved
A document file SHALL keep the drawing axes, from format version 4. Files of earlier versions SHALL open with the axes along X, Y and Z. A file whose axes are not at right angles, of unit length and right-handed SHALL be refused as damaged.
