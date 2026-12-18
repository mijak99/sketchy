---
capability: Selection
code: SEL
---
# Selection

Purpose: the user selects edges and faces with SketchUp's Select and Lasso tools and their modifier keys, so later commands and tools act on the selection.

## Requirements

### SEL-001: Starting the tools
Status: approved
Space, the toolbar's Select button and Tools > Select SHALL make Select the active tool; Shift+Space, the toolbar's Lasso button and Tools > Lasso SHALL make Lasso the active tool. The status bar SHALL show each tool's hint.

### SEL-002: Clicking
Status: approved
A click with the Select tool SHALL replace the selection with the entity under the cursor, or empty it when there is none. An edge within the inference radius of the cursor SHALL be picked before the face under it; hidden and softened edges SHALL not be picked.

### SEL-003: Modifier keys
Status: approved
With the Select tool, Ctrl SHALL add the picked entities to the selection, Shift SHALL toggle each of them, and Ctrl+Shift SHALL remove them, for clicks and selection boxes alike. With the Lasso tool, Alt SHALL add, Shift SHALL toggle and Shift+Alt SHALL remove. On macOS Option takes Ctrl's place.

### SEL-004: Window and crossing boxes
Status: approved
Dragging with the Select tool SHALL draw a selection box. A box dragged left to right (a window, drawn solid) SHALL pick the entities wholly inside it; a box dragged right to left (a crossing box, drawn dashed) SHALL pick every entity inside it or crossing it, including a face the box lies within. Hidden edges SHALL not be picked.

#### Scenario: Window and crossing over half a rectangle
- GIVEN a rectangle face seen from above
- WHEN a box covering its left half is dragged left to right
- THEN only the left edge is selected
- AND the same box dragged right to left selects the face and its top, bottom and left edges

### SEL-005: Double and triple click
Status: approved
A double-click on a face SHALL select it with its edges, and on an edge SHALL select it with its faces. A triple-click SHALL select every entity connected to the one clicked. Without a modifier they replace the selection, with Ctrl+Shift they remove from it, and otherwise they add to it.

### SEL-006: Lasso
Status: approved
Dragging with the Lasso tool SHALL draw a freehand loop. A loop drawn clockwise SHALL pick the entities wholly inside it; a loop drawn counter-clockwise SHALL pick every entity inside or crossing it. A click with the Lasso tool SHALL pick as a click with the Select tool does.

### SEL-007: Select All and Select None
Status: approved
Ctrl+A and Edit > Select All SHALL select every edge that is not hidden and every face; Ctrl+T and Edit > Select None SHALL empty the selection.

### SEL-008: Showing the selection
Status: approved
Selected edges SHALL be drawn in blue and selected faces SHALL be drawn with a blue stipple. Entity Info SHALL name what is selected: "No Selection", "Edge" with its length, "Face", or the number of entities.

### SEL-009: Selection after edits
Status: approved
An edit to the model, its undo or its redo SHALL empty the selection.
