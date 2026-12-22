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
