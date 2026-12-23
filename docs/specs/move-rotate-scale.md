---
capability: Move, Rotate and Scale
code: XFORM
---
# Move, Rotate and Scale

Purpose: the user moves, copies, rotates and scales geometry with SketchUp's Move, Rotate and Scale tools: the same clicks, modifier keys and typed values ([modeler-ux.md](../design/modeler-ux.md)).

What a tool transforms is the selection or, with nothing selected, the entity under the cursor when the operation starts: for Move a vertex under the cursor (an endpoint inference), else the edge, face, group or component under it. Groups and components are transformed whole ([groups-components.md](groups-components.md), GRP-009).

## Requirements

### XFORM-001: Starting the tools
Status: approved
The M, Q and S keys, the toolbar buttons and the Tools menu items SHALL make Move, Rotate and Scale the active tool. The status bar SHALL show the tool's hint for its next click with its modifier keys, and the Measurements box SHALL be labelled Distance for Move, Angle for Rotate and Scale for Scale, showing the value of the operation under way, or else the last one.

### XFORM-002: Stretching
Status: approved
A transform SHALL move the vertices of the vertex, edges and faces it transforms; edges and faces joined to them that are not transformed SHALL stretch to stay joined, keeping the way they face.

#### Scenario: Moving a box's top up
- GIVEN a closed 2000 × 1000 × 1000 mm box
- WHEN its top face is moved up 500 mm
- THEN the box is 1500 mm high, closed, with 6 faces facing out

#### Scenario: Moving an edge
- GIVEN a 2000 × 1000 mm rectangle on the ground
- WHEN its right edge is moved 500 mm along the red axis
- THEN the rectangle is one 2500 × 1000 mm face

### XFORM-003: Faces that would bend
Status: approved
A Move that would bend a face out of its plane SHALL leave the model unchanged unless auto-fold is on, keep the move under way, and say why in the status bar. With auto-fold on, and always for Rotate and Scale, such a face SHALL be folded into planar faces along new edges. Tapping Alt (Command on macOS) SHALL toggle auto-fold for the Move tool.

#### Scenario: Lifting a corner of a box
- GIVEN a closed box
- WHEN a top corner is moved up 300 mm with auto-fold off
- THEN the box is unchanged and the status bar says why
- AND with auto-fold on, the box stays closed, its top folded into two planar faces

### XFORM-004: Move
Status: approved
A press SHALL pick the point to move from and a click, or the release ending a drag, the point to move to; the move SHALL commit as one undo step named Move. Until then the moved edges SHALL show as a preview and the model SHALL not change. The point to move to SHALL follow the inference with the start point as its reference; holding Shift SHALL lock the current inference, and the arrow keys SHALL lock a direction as in the Line tool.

### XFORM-005: Typed distance
Status: approved
A distance typed while moving SHALL commit the move that far in the direction moved; a distance typed after a move, before the next starts, SHALL redo it with that distance in its direction, in the same undo step.

### XFORM-006: Copy
Status: approved
In Push/Pull, Move and Rotate, pressing and releasing Ctrl (Option on macOS) with no other key pressed in between SHALL toggle copying, shown by a + at the cursor; Ctrl pressed with another key, such as Ctrl+Z, SHALL not toggle it. A copying Move or Rotate SHALL leave the original in place and add the moved or rotated copy, and copying SHALL stay on for the next operation, so copies can be made one after another.

### XFORM-007: Arrays
Status: approved
After a copying Move or Rotate, a typed `nx` such as `5x` SHALL replace the copy with n copies, each moved or rotated as far again as the one before, and a typed `/n` such as `/5` SHALL replace it with n copies evenly spaced up to where the copy was, in the same undo step. A distance or angle typed after an array SHALL change the copy's distance or angle, from which the array is made, and keep its count.

#### Scenario: Five copies in a row
- GIVEN a 1000 × 1000 mm square on the ground, copied 1500 mm along the red axis
- WHEN the user types `5x` and Enter
- THEN there are 6 squares, the last starting at 7500 mm
- AND typing `/5` instead gives copies starting at 300, 600, 900, 1200 and 1500 mm

### XFORM-008: Rotate
Status: approved
Before the first click a protractor SHALL show at the cursor, lying on the face under it, else on the ground; the right, left and up arrow keys SHALL lock it perpendicular to the red, green or blue axis, and the same arrow again SHALL free it. The first click SHALL set the centre, the second a point giving the start of the angle and the third a point giving its end, each point projected onto the protractor's plane; the rotation about the centre by the angle from start to end SHALL commit as one undo step named Rotate. Until then the rotated edges SHALL show as a preview and the model SHALL not change.

### XFORM-009: Typed angle and slope
Status: approved
After the second click, or after a rotation before the next starts, a typed number SHALL rotate by that angle in degrees, and a typed slope `rise:run` such as `3:12` by the angle whose tangent is rise over run, in the direction turned so far; after a rotation it SHALL redo it in the same undo step.

#### Scenario: A roof slope
- GIVEN a rectangle standing upright, being rotated about its bottom edge
- WHEN the user types `3:12` and Enter
- THEN it is rotated by 14.04°, the angle whose tangent is 3/12

### XFORM-010: Scale grips
Status: approved
With the Scale tool, a click on an entity with nothing on a grip SHALL select it. The selection's box, aligned with X, Y and Z, SHALL show grips at its corners, the middles of its edges and the middles of its faces, leaving out those that coincide on a flat selection. A press on a grip SHALL start scaling about the opposite grip, or about the box's centre while Ctrl (Option on macOS) is held; the factor SHALL follow the cursor along the line from that point through the grip. A corner grip SHALL scale uniformly and an edge or face grip only along the axes it moves on; holding Shift SHALL swap the two. A click, or the release ending a drag, SHALL commit the scale as one undo step named Scale.

### XFORM-011: Typed factor and length
Status: approved
While scaling, or after a scale before the next starts, a typed number SHALL scale by that factor, a negative one mirroring, and a typed length with a unit suffix such as `10m` SHALL scale so that the box's size from the grip to its opposite grip is that length; after a scale it SHALL redo it in the same undo step. A factor of zero SHALL change nothing.

### XFORM-012: Esc
Status: approved
Esc SHALL end the move, rotation or scale under way and leave the model unchanged.
