---
capability: Offset
code: OFFS
---
# Offset

Purpose: the user offsets a face's boundary by a dragged or typed distance with SketchUp's Offset tool: the same press, cursor, click and typed value ([modeler-ux.md](../design/modeler-ux.md), Tools table).

A copy of the face's boundary appears parallel to it at the offset distance, splitting the face inward or surrounding it outward. The distance is positive outward, the loop growing, and negative inward. Every loop of the face offsets by the same distance, each edge moving to its left, into the face, for that distance.

## Requirements

### OFFS-001: Starting the tool
Status: approved
The F key, the toolbar button and the Tools menu item SHALL make Offset the active tool. The status bar SHALL show "Select a face to offset.", and the Measurements box SHALL be labelled Distance and show the distance under way, or else the last one.

### OFFS-002: Offsetting
Status: approved
A press on a face SHALL start offsetting it, remembering the loop edge nearest the pressed point. The distance SHALL follow the cursor: minus the component of the cursor's point, on the face's plane, from the edge's start, along the edge's left direction, the face normal crossed with the edge direction. A click SHALL commit the offset as one undo step named Offset. Until then the new loops SHALL show as a preview and the model SHALL not change. The face under the cursor SHALL be highlighted before a press.

#### Scenario: Dragging inward
- GIVEN the Offset tool and a face on the ground
- WHEN the user presses on it, moves the cursor into the face and clicks
- THEN a copy of the face's boundary lies inside it at the distance the cursor set, as one undo step named Offset

### OFFS-003: Result
Status: approved
An inward loop SHALL split the face into an inner face and a ring face. An outward loop SHALL make a face with a hole where the original face is. A face with holes SHALL offset every loop of its definition.

#### Scenario: Offsetting a large face inward
- GIVEN a 4000 × 4000 mm face on the ground
- WHEN it is offset by -1000
- THEN the model holds a 2000 × 2000 mm face inside a ring face of area 12 000 000 mm²

### OFFS-004: Refusals
Status: approved
An offset SHALL be refused, with the model unchanged and a message in the status bar, when the distance is within the tolerance ("Nothing to offset"), when any vertex's incoming and outgoing left directions nearly oppose (1 + l1·l2 < 1e-6), when any new edge collapses or flips against its old edge, or when two non-adjacent new edges of any loop properly cross ("Offset too large").

### OFFS-005: Typed distance
Status: approved
A typed length SHALL offset the face under way, or the face of the last offset, by that distance: positive outward, negative inward, committing at once as typing does in Push/Pull.