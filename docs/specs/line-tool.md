---
capability: Line tool
code: LINE
---
# Line tool

Purpose: the user draws edges point to point with SketchUp's Line tool, and closed loops of edges become faces.

## Requirements

### LINE-001: Starting the tool
Status: approved
The L key, the toolbar's Line button and Draw > Line SHALL make Line the active tool. The status bar SHALL show "Select start point." until a line is started, then "Select end point or enter value." with its modifier keys, and the Measurements box SHALL be labelled Length.

### LINE-002: Drawing by clicks
Status: approved
A click SHALL start a line at the inferred point and the next click SHALL add an edge from there to the inferred point; the line then goes on from the edge's end. Pressing, dragging and releasing SHALL draw one edge from the press to the release. A click on the start point SHALL add nothing.

### LINE-003: Preview
Status: approved
While a line is started, a segment SHALL follow the cursor from the start point to the inferred point, in the colour of the axis, parallel or perpendicular inference it runs along and black otherwise, and the Measurements box SHALL show its length. The model SHALL not change until a click.

### LINE-004: Typed length
Status: approved
While a line is started and the cursor's point is away from the start point, a typed length SHALL add an edge of exactly that length from the start point towards the cursor's point, or away from it for a negative length, and the line SHALL go on from its end.

### LINE-005: Closing a face
Status: approved
An edge that forms a face SHALL end the line, so the next click starts a new one.

#### Scenario: Rectangle
- GIVEN the Line tool
- WHEN the user clicks (0, 0, 0), (1000, 0, 0), (1000, 800, 0), (0, 800, 0) and (0, 0, 0) again
- THEN the model has one 1000 × 800 mm face and the Line tool waits for a start point

### LINE-006: Changing the last edge
Status: approved
A length typed when the line has ended, or while the cursor's point is still the start point, SHALL redraw the last edge drawn at that length, from the same start in the same direction, replacing it. A line that was going on SHALL go on from the new end.

### LINE-007: Esc
Status: approved
Esc SHALL end the line in progress, keeping the edges already drawn.
