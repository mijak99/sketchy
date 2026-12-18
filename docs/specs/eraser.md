---
capability: Eraser and Delete
code: ERASE
---
# Eraser and Delete

Purpose: the user removes, hides and softens geometry with SketchUp's Eraser tool and the Delete key.

## Requirements

### ERASE-001: Starting the tool
Status: approved
The E key, the toolbar's Eraser button and Tools > Eraser SHALL make Eraser the active tool, and the status bar SHALL show its hint with its modifier keys.

### ERASE-002: Erasing edges
Status: approved
A click on an edge with the Eraser SHALL erase it. Dragging SHALL mark every edge the cursor passes over, showing the marked edges highlighted, and releasing SHALL erase them all as one edit. The Eraser SHALL ignore faces, and Esc SHALL drop the marked edges without erasing them.

### ERASE-003: Hiding and softening
Status: approved
Holding Shift when the Eraser click or drag ends SHALL hide the edges instead of erasing them; holding Ctrl SHALL soften them; holding Alt SHALL unsoften them. On macOS Option softens and Option+Shift unsoftens.

### ERASE-004: Hidden and softened edges
Status: approved
A hidden edge SHALL not be drawn, picked or inferred. A softened edge SHALL not be drawn and SHALL be picked only by the Eraser while unsoftening; the faces on either side of it SHALL be drawn as before.

### ERASE-005: Delete
Status: approved
The Delete key and Edit > Delete SHALL erase the selection: selected edges with the faces they bound, and selected faces leaving their edges. On macOS the delete (backspace) key does the same.

### ERASE-006: Unhide All
Status: approved
Edit > Unhide > All SHALL show every hidden edge again.

### ERASE-007: Smoothing
Status: future
Faces that meet at a softened edge SHALL be shaded as one smooth surface.
