---
capability: Groups and components
code: GRP
---
# Groups and components

Purpose: the user keeps geometry apart in groups and components, edits a component once for all its instances, and finds them in the Outliner, as in SketchUp ([modeler-ux.md](../design/modeler-ux.md), Groups and components).

The document is a set of component definitions, each owning one mesh and the instances of other definitions placed in it with a transform; the top level is a definition too. A group is a definition marked as a group, which keeps one instance of its own. The edit context is the definition being edited: the top level, or the group or component opened for editing.

## Requirements

### GRP-001: Make Component
Status: approved
G, the toolbar's Make Component button, Edit > Make Component... and the context menu's Make Component... SHALL open the Create Component dialog when something is selected, with its Definition name set to the first unused `Component#n`. Create, or Enter in the name, SHALL move the selected edges, faces and instances into a component definition of that name, put one instance of it where they were, and select that instance; Cancel or Esc SHALL close the dialog and change nothing. A selected face SHALL take its edges along; an edge that also bounds a face left out SHALL stay with that face as well.

### GRP-002: Make Group
Status: approved
The context menu's Make Group and Edit > Make Group SHALL make a group of the selection as Make Component does, without a dialog, and select it.

### GRP-003: Separate geometry
Status: approved
Geometry in different groups or components SHALL never merge: drawing, erasing or transforming in one edit context SHALL never split, join or move the edges and faces of another.

#### Scenario: Drawing across a group
- GIVEN a rectangle made into a group
- WHEN a line is drawn at the top level across it
- THEN the line is drawn at the top level and the group's rectangle is unchanged

### GRP-004: Selecting groups and components
Status: approved
In the edit context, a click SHALL select the whole group or component holding the edge or face clicked, a window SHALL select a group or component wholly inside it and a crossing box one inside or crossing it, and Select All SHALL select every group and component of the edit context with its edges and faces. A selected group or component SHALL show its box, along its own axes, in blue. Delete and the context menu's Erase SHALL erase the selected groups and components with the selected edges and faces.

### GRP-005: Edit context
Status: approved
A double-click on a group or component, or the context menu's Edit Group or Edit Component, SHALL open it for editing: everything outside it SHALL fade, and tools SHALL change only its geometry. Esc with no operation under way, and Edit > Close Group/Component, SHALL close it, back to the context holding it; a click with the Select tool on what lies outside it, or on empty space, SHALL close contexts back to the one holding what was clicked.

#### Scenario: Opening a group and leaving it
- GIVEN a rectangle made into a group
- WHEN the user double-clicks it and draws a line across it
- THEN only the group's rectangle is split
- AND Esc closes the group

### GRP-006: Instances share their definition
Status: approved
Every instance of a component SHALL show its definition's geometry, placed by its own transform, so an edit made in one instance SHALL change them all.

### GRP-007: Make Unique
Status: approved
The context menu's Make Unique, shown when a selected component shares its definition with another instance, SHALL give each selected instance a copy of its definition of its own, named after it with `#n`, so that editing it changes no other instance.

### GRP-008: Explode
Status: approved
The context menu's Explode SHALL replace each selected group or component with its geometry, which joins the edit context's geometry where they touch, keeping the way its faces face, and with the groups and components it held, keeping their places.

### GRP-009: Moving, rotating and scaling instances
Status: approved
Move, Rotate and Scale SHALL transform a selected group or component, or one under the cursor with nothing selected, by changing its transform and leaving its definition's geometry unchanged; a preview SHALL show its edges where they go. A copy SHALL be another instance of the same definition. Opening a group whose definition another instance shares SHALL first give it a copy of its own, so editing a copied group changes only that group.

### GRP-010: Inference across groups
Status: approved
The inference engine SHALL snap to the endpoints, midpoints, edges and faces of every group and component drawn, where their transforms place them, whatever the edit context.

### GRP-011: Outliner
Status: approved
The Outliner panel SHALL list every group and component in the model, each indented under the one holding it: a group by its name, a component by its definition's name in angle brackets. A click on a row SHALL open the context holding that instance and select it. A double-click on a row SHALL open that group or component for editing, as a double-click in the viewport does (GRP-005).

#### Scenario: Opening a layer from the Outliner
- GIVEN an imported drawing whose layers are sub-groups of the drawing group
- WHEN the user double-clicks a layer's row in the Outliner
- THEN the drawing group and that layer group are open for editing, and the layer's faces are reachable

### GRP-012: Entity Info
Status: approved
With one group selected, Entity Info SHALL show "Group" and its name; with one component selected, "Component" with the number of its instances in the model, and its definition's name.

### GRP-013: Undo
Status: approved
Make Component, Make Group, Make Unique, Explode and every tool commit in an edit context SHALL each be one undo step, which restores the definitions it changed exactly; an undo or redo that changes a definition holding the open group or component SHALL close the contexts back to that definition.
