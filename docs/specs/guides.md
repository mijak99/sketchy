---
capability: Guides and measuring
code: GUIDE
---
# Guides and measuring

Purpose: the user places construction lines and points that tools snap to, as SketchUp's guides, without adding geometry to the model ([modeler-ux.md](../design/modeler-ux.md), Tools and Inference tables).

A guide is a guide line, infinite in both directions, or a guide point.

## Requirements

### GUIDE-001: Guides in the document
Status: approved
A guide SHALL belong to the definition it was made in: it SHALL move, turn and scale with that definition's instances, appear with every instance of it, and join the parent definition when an instance is exploded. Making a guide SHALL be one undo step, and undoing that step SHALL remove the guide.

### GUIDE-002: Saved in the file
Status: approved
A document file SHALL keep every definition's guides, from format version 3. Files of format versions 1 and 2 SHALL open with no guides.

### GUIDE-003: Inference
Status: approved
Every tool that takes the inferred point SHALL snap to the guides shown, whether or not it has a reference point. A guide point SHALL rank as an endpoint does, and a guide line as an axis line does, so where it crosses an edge the inference is an intersection (INF-008). Faces SHALL not hide guides from the inference.

#### Scenario: Snapping to a guide point
- GIVEN a guide point at (500, 500, 0), seen from the top
- WHEN the cursor comes within the inference radius of it, 10 mm off
- THEN the inferred point is (500, 500, 0) and the tooltip reads Guide Point

### GUIDE-004: Showing guides
Status: approved
The guides of every definition drawn SHALL show: a guide line as a thin dashed gray line across the viewport, a guide point as a small gray cross. Guides on a hidden tag's instances SHALL not show.

### GUIDE-005: Delete Guides
Status: approved
Edit > Delete Guides, and the search command of the same name, SHALL remove every guide in the model as one undo step named Delete Guides. With no guides in the model it SHALL do nothing.

### GUIDE-006: Starting the Tape Measure
Status: approved
The T key, the toolbar button and the Tools menu item SHALL make Tape Measure the active tool; changing to it from another tool SHALL start it in Guide Line mode. A tap of Ctrl (Option on macOS) SHALL go to the next of its modes, Guide Line, Guide Point and Measure, and drop a start point. The status bar SHALL say what a click does in the mode. The Measurements box SHALL be labelled Length and show the distance from the start point, or the one last measured. With a start point, the arrow keys SHALL lock directions (INF-011). Esc SHALL drop the start point and the distance measured.

### GUIDE-007: Guide lines
Status: approved
In Guide Line mode the first click SHALL set the start point. When it lies on an edge, other than at an end or a crossing, or on a guide line, the guide SHALL be parallel to that line, following the cursor straight out from it; otherwise the guide SHALL run through the start point and the cursor. The guide SHALL show as a preview, with the distance from the start point. A second click SHALL place it as one undo step named Guide Line. A typed length SHALL place it that far from the start point, on the cursor's side. A second click on the start point SHALL be refused with "Click away from the start point.".

#### Scenario: A line 250 mm from an edge
- GIVEN Guide Line mode and a 1000 mm edge along the red axis from the origin
- WHEN the user clicks the edge at (300, 0, 0), moves the cursor to its green side and types 250
- THEN a guide line runs through (300, 250, 0) along the red axis

### GUIDE-008: Guide points
Status: approved
In Guide Point mode a click SHALL make a guide point at the inferred point, as one undo step named Guide Point.

### GUIDE-009: Measuring and resizing
Status: approved
In Measure mode two clicks SHALL measure the distance between them, which SHALL stay in the Measurements box until the next click or Esc. Measuring nothing SHALL be refused with "Nothing to measure.". A length typed after measuring SHALL scale everything in the edit context, its geometry, groups, components, section planes and guides, uniformly about the context's own origin so that the distance measured becomes that length, as one undo step named Resize. A value typed before anything is measured SHALL show red and change nothing.

#### Scenario: Giving an edge its true length
- GIVEN a 1000 mm edge measured in Measure mode
- WHEN the user types 2m
- THEN the edge is 2000 mm long and everything else in the model has doubled in size with it

### GUIDE-010: Protractor
Status: approved
The toolbar button and the Tools menu item SHALL make Protractor the active tool. The first click SHALL place the vertex and the protractor's plane: perpendicular to the axis locked by an arrow key (Right red, Left green, Up blue, the same again frees it), else the face under the cursor, else the ground. The second click SHALL set the zero-degree direction, and the angle SHALL then follow the cursor on that plane, positive counter-clockwise as seen on screen. A third click, or a typed angle in degrees or as a slope such as 3:12, SHALL place a guide line through the vertex at that angle, as one undo step named Guide Line. A typed angle SHALL turn the way the cursor has. The guide SHALL show as a preview before it is placed. A tap of Ctrl (Option on macOS) SHALL toggle making guides: without, the third click only measures. The Measurements box SHALL be labelled Angle and show the angle under way, or else the last one. Esc SHALL cancel the angle under way.

#### Scenario: A guide line at 45 degrees
- GIVEN the Protractor in the top view, its vertex at (200, 200, 0) and its zero-degree direction along the red axis
- WHEN the user types 45
- THEN a guide line runs through the vertex along (1, 1, 0)
