---
capability: Push/Pull
code: PUSH
---
# Push/Pull

Purpose: the user turns faces into volumes, and changes volumes, with SketchUp's Push/Pull tool: the same clicks, modifier key, typed distances and double-click ([modeler-ux.md](../design/modeler-ux.md)).

The face being pushed or pulled moves along its normal by the distance; a positive distance moves it towards its front. The material behind a face is what pulling it out adds to and pushing it in removes from.

## Requirements

### PUSH-001: Starting the tool
Status: approved
The P key, the toolbar button and the Tools menu item SHALL make Push/Pull the active tool. The status bar SHALL show "Select a face to push or pull. Ctrl = copy face." (Option on macOS), and the Measurements box SHALL be labelled Distance and show the distance of the push or pull under way, or else the last one.

### PUSH-002: Pushing and pulling
Status: approved
A press on a face SHALL start pushing or pulling it, from the point pressed. The distance SHALL follow the cursor: the point of the line through the pressed point along the face's normal that shows nearest the cursor. A click, or the release ending a drag, SHALL commit the push or pull as one undo step named Push/Pull. Until then the face's moved outline and its side edges SHALL show as a preview and the model SHALL not change. The face under the cursor SHALL be highlighted before a press.

### PUSH-003: Inference
Status: approved
While pushing or pulling, an endpoint, midpoint, intersection or point on an edge under the cursor, or a point on a face out of the pushed face's plane, SHALL set the distance to bring the face level with that point, and SHALL show as that inference.

#### Scenario: Pulling up to a corner elsewhere
- GIVEN a 1000 mm high box and a separate rectangle on the ground
- WHEN the rectangle is pulled with the cursor on a top corner of the box
- THEN the rectangle becomes a box 1000 mm high

### PUSH-004: Side faces
Status: approved
A push or pull SHALL add a side face between each edge of the face, its holes' edges included, and that edge moved with the face, facing out of the material when pulling out and into the space left when pushing in; the moved face SHALL face as it did. A face with empty space behind it, where the first face met going back from it, if any, faces towards it, SHALL leave a face facing the other way where it was, so it closes a volume; when such a face faces down, a positive distance SHALL move it up. An edge left between a side face and a face in the same plane facing the same way SHALL be erased so the two become one face, so pulling the top of a box out makes the box taller without a line round it.

#### Scenario: A box from a rectangle
- GIVEN a 2000 × 1000 mm rectangle on the ground, facing down
- WHEN it is pulled up 500 mm
- THEN the mesh is a closed box of 6 faces and 12 edges, every face facing out

#### Scenario: Half of a split rectangle
- GIVEN a rectangle on the ground split into two by an edge across it
- WHEN one half is pulled up 500 mm
- THEN that half is a closed box facing out, standing on the edge it shares with the other half
- AND pulling the other half up 500 mm too makes one closed 2000 × 1000 × 500 mm box

### PUSH-005: Coinciding faces cut away
Status: approved
Where a side face or the moved face comes to lie on an existing face facing the other way across it, both SHALL be removed, and the edges of the push or pull left with no face SHALL be erased. So pushing a face onto a parallel face behind it SHALL cut a hole through, and pushing the top of a box down SHALL make the box lower.

#### Scenario: A hole through a wall
- GIVEN a 200 mm thick wall with a rectangle drawn on its front face
- WHEN the rectangle is pushed in 200 mm
- THEN the wall has a hole through it, lined by four faces, and the back face has a hole where the rectangle came through

### PUSH-006: Copy
Status: approved
Pressing and releasing Ctrl (Option on macOS) with no other key pressed in between SHALL toggle copying, shown by a + at the cursor (XFORM-006). A copying push or pull SHALL leave the original face in place and keep the existing faces it meets.

### PUSH-007: Curved sides
Status: approved
The edges of the moved face along an arc, circle or polygon SHALL name a curve record of that curve moved with the face (MESH-015), and the edges between side faces of two segments of one curve SHALL be soft, so a pulled circle shows as a smooth cylinder.

### PUSH-008: Typed distance
Status: approved
A distance typed while pushing or pulling SHALL commit it that far in the direction moved so far, or the way a positive distance moves the face when not moved yet; a negative value SHALL go the other way. A distance typed after a push or pull, before the next starts, SHALL redo it with that distance in its direction, in the same undo step.

### PUSH-009: Double-click
Status: approved
A double-click on a face SHALL push or pull it by the distance of the last push or pull, as one undo step.

### PUSH-010: Esc
Status: approved
Esc SHALL end the push or pull under way and leave the model unchanged.
