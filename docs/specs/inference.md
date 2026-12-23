---
capability: Inference
code: INF
---
# Inference

Purpose: while a drawing tool runs, the cursor snaps to the points, edges, faces and directions the user means, as SketchUp's inference engine does, so geometry is precise without typing coordinates.

The reference point is where the tool's current operation started, such as the start of the line being drawn. Distances on screen are in logical pixels.

## Requirements

### INF-001: Points on edges
Status: approved
The cursor SHALL snap to an edge's endpoint (Endpoint), its midpoint (Midpoint) or the point of the edge nearest the cursor (On Edge) when that point shows within 10 pixels of the cursor.

### INF-002: On a face
Status: approved
With nothing else to snap to, the cursor SHALL snap to the point of the nearest face under it (On Face).

### INF-003: Hidden geometry
Status: approved
Points and edges hidden behind a face SHALL not be inferred.

### INF-004: Along an axis
Status: approved
With a reference point, the cursor SHALL snap to the red, green or blue direction of the drawing axes ([axes.md](axes.md)) through the reference point (On Red Axis, On Green Axis, On Blue Axis) when that line shows within 10 pixels of the cursor, at the point of the line that shows nearest the cursor.

### INF-005: Parallel and perpendicular to an edge
Status: approved
Hovering over an edge for 0.25 s SHALL make it the reference edge. With a reference point, the cursor SHALL then snap to the line through the reference point parallel to the reference edge (Parallel to Edge) or perpendicular to it (Perpendicular to Edge), the perpendicular lying in the plane of the edge's face, or in a horizontal plane when the edge has no face. A direction along an axis SHALL show as the axis inference instead.

#### Scenario: Drawing parallel to a diagonal
- GIVEN an edge from (0, 0, 0) to (1000, 1000, 0) hovered for 0.25 s, and a line started at (2000, 0, 0)
- WHEN the cursor moves near (2700, 700, 0)
- THEN the point snaps onto the line through (2000, 0, 0) along (1, 1, 0), shown as Parallel to Edge

### INF-006: From a point
Status: approved
Hovering over an endpoint, midpoint or intersection for 0.25 s SHALL make it the hovered point. The cursor SHALL then snap to the lines through the hovered point along the drawing axes (From Point), which SHALL show as a dotted line from the hovered point.

### INF-007: Intersections
Status: approved
Where an axis, parallel, perpendicular, from-point or guide line crosses an edge within 10 pixels of the cursor, the cursor SHALL snap to the crossing (Intersection). Where two such lines cross within 10 pixels of the cursor, it SHALL snap to their crossing and show both lines.

#### Scenario: Along the red axis to an edge
- GIVEN an edge along the green direction at x = 1000 and a line started at (0, 100, 0)
- WHEN the cursor nears the point where the red axis through the start meets the edge
- THEN the point is (1000, 100, 0), shown as Intersection with the red axis line

### INF-008: Ranking
Status: approved
When several inferences are within reach, the cursor SHALL take, in this order: an endpoint, midpoint or guide point, an intersection with an edge, a point on an edge, the crossing of two lines, one line (axis, parallel, perpendicular, from point or guide), a point on a face. Within one rank the inference nearest the cursor on screen SHALL win. A point that also lies on an axis, parallel, perpendicular or from-point line SHALL show that line as well. A guide line along an axis, parallel or perpendicular line from the reference point SHALL give way to it.

### INF-009: Without an inference
Status: approved
With nothing to snap to, the point SHALL be where the cursor's ray meets the ground plane in front of the camera, or, when the ray does not meet it there, on the plane through the reference point (or the camera's target, without one) facing the camera.

### INF-010: Locking the inference
Status: approved
Holding Shift (in the Line tool on Windows and Linux, Shift or Alt) SHALL lock the current inference until released: an axis, parallel, perpendicular, from-point or guide line, an edge's line, a face's plane, or the direction from the reference point to an inferred point. While locked, the point SHALL stay on the locked line or plane, at the place nearest the cursor or, when the cursor is on an endpoint, midpoint, intersection or edge, level with that point. A locked line SHALL show thicker.

#### Scenario: Matching a height
- GIVEN a line started on the ground and the blue axis locked
- WHEN the cursor hovers an endpoint 2400 mm up
- THEN the line's end point is on the blue axis, 2400 mm up

### INF-011: Arrow keys
Status: approved
With a reference point, the Right, Left and Up arrow keys SHALL lock the red, green and blue axis, and the Down arrow SHALL lock the parallel or the perpendicular to the reference edge, whichever is nearer the direction from the reference point to the cursor's point. Pressing the same arrow again SHALL free the lock. A click that places a point SHALL free it too.

### INF-012: Showing the inference
Status: approved
The inferred point SHALL show with the marker, colour and tooltip that modeler-ux.md gives for its kind, including On Guide and Guide Point, the lines of linear inferences in their colours, and a from-point line dotted. A guide line SHALL show as the guide it is, with no further line unless it is locked.

### INF-013: One frame
Status: approved
Finding the inference for a cursor position SHALL take under 16 ms, one frame at 60 Hz, in a release build on a mesh of 60 000 edges and 30 000 faces.
