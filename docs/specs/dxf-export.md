---
capability: DXF export
code: DXFX
---
# DXF export

Purpose: the user takes a plan, section or elevation of the model to a CAD program, or to meshar, as a flat drawing ([meshar-interop.md](../design/meshar-interop.md), DXF export).

A section plane ([tags-scenes-sections.md](tags-scenes-sections.md)) cuts the model; the side its arrows point to stays drawn. The export draws what the plane cuts and what lies beyond it, seen along the arrows, as lines on layers named as meshar's drawings name them.

## Requirements

### DXFX-001: Export command
Status: approved
A section plane's context menu SHALL hold Export Section as DXF, whether or not the plane is active. It SHALL show the system's save dialog for DXF drawings, suggesting the document's file name ending in `.dxf` in the document's folder; a name typed without an extension SHALL get `.dxf`. The file SHALL be written on another thread and as safely as a document (FILE-006), and the status bar SHALL then say "Exported plan.dxf". Cancelling the dialog SHALL write nothing, and exporting SHALL not change the document.

### DXFX-002: The drawing
Status: approved
The file SHALL be DXF R2010 with metres as the units in its header (`$INSUNITS` 6) and coordinates in metres. The drawing SHALL be flat, at z 0, seen along the way the plane's arrows point: up in the drawing SHALL be the model's Z, or Y when the plane is within a degree of level, and coordinates SHALL be measured from the model's origin, so drawings along the same direction line up. The file SHALL hold the drawing's extents and open at a view of all of it.

#### Scenario: A plan
- GIVEN a room 4000 by 3000 mm with its corner at (1000, 2000), and a level section plane 1000 mm up with its arrows down
- WHEN it is exported
- THEN layer `CUT` holds a 4 by 3 m rectangle with its lower left corner at (1, 2)

### DXFX-003: Layers
Status: approved
Lines where the plane cuts faces SHALL go on layer `CUT`. Edges on the side that stays drawn, ending at the plane where they cross it, SHALL go on layer `VISIBLE`, also those behind faces; hidden and softened edges SHALL be left out. Edges of a group or component on a tag, or inside one, SHALL instead go on a layer named after that tag, the innermost when there are several, with `_` for characters DXF does not allow in a name and for `^`, which it reads as an escape; names differing only in case SHALL be one layer. What a hidden tag hides from the viewport SHALL be left out, cut lines included. `CUT` and `VISIBLE` SHALL always be in the file.

### DXFX-004: Lines
Status: approved
The drawing SHALL hold only LINE entities, a curve as its segments. Lines on one layer that overlap or touch end to end along the same straight line SHALL be drawn as one, and an edge seen end on SHALL be left out.

### DXFX-005: Exports that fail
Status: approved
A plane that leaves nothing to draw, and a file that cannot be written, SHALL show a message with the reason.
