---
capability: Tags, scenes and section planes
code: SCN
---
# Tags, scenes and section planes

Purpose: the user hides groups and components by tag, keeps named views as scenes and goes back to them, and cuts the model open with a section plane, as in SketchUp ([modeler-ux.md](../design/modeler-ux.md), Tags, scenes and sections).

Tags belong to the document: a list whose first tag is Untagged. Each group or component instance has one tag; edges and faces have none. A section plane is placed in a definition, like an instance, and at most one section plane in the document is active.

## Requirements

### SCN-001: Tags panel
Status: approved
The Tags panel SHALL list Untagged first and then every tag in the order added, each with a visibility checkbox and its name. Add Tag SHALL add a visible tag named `Tag`, or `Tag1`, `Tag2` and so on when that name is taken. A tag's name SHALL be editable in the panel; Untagged SHALL be neither renamed nor hidden.

### SCN-002: Tag visibility
Status: approved
Clearing a tag's checkbox SHALL hide every group and component on that tag, with everything inside them: they SHALL not be drawn, picked, snapped to, selected by a box or Select All, or counted by Zoom Extents, and SHALL stay in the Outliner. A group or component holding the edit context SHALL stay shown. Ticking the checkbox SHALL show them again. Changing a tag's visibility SHALL mark the document changed.

#### Scenario: Hiding a tag
- GIVEN a group on the tag Walls
- WHEN the user clears Walls' checkbox and clicks where the group was
- THEN the group is not drawn and nothing is selected

### SCN-003: Tagging groups and components
Status: approved
With one group or component selected, Entity Info SHALL show a Tag list holding every tag, with the instance's tag chosen; choosing another SHALL put the instance on it as one undo step. A group or component made SHALL be Untagged; a copy SHALL keep its original's tag, and an Explode SHALL keep the tags of the instances it releases.

### SCN-004: Scenes panel
Status: approved
A scene SHALL store the camera, which tags are hidden and the active section plane. The Scenes panel SHALL list the scenes in order and hold Add Scene, Delete Scene, Update Scene, Move Scene Up and Move Scene Down. Add Scene SHALL add a scene of the current view, named `Scene n` with the lowest number not taken, at the end, and make it the current scene; a click on a scene in the panel SHALL go to it as its tab does and make it the current scene. Update Scene SHALL store the current view in the current scene, keeping its name; Delete Scene SHALL remove the current scene; Move Scene Up and Move Scene Down SHALL move it one place. Each SHALL mark the document changed.

### SCN-005: Scene tabs
Status: approved
While the document has scenes, a tab for each SHALL show above the viewport, in the scenes' order, the current scene's tab highlighted. A click on a tab SHALL show and hide the tags as the scene stores them and make its section plane the active one at once, and SHALL move the camera to the scene's over 2 seconds, eye, target, up and field of view passing smoothly in between and the projection switching at the end. Navigating during the move SHALL stop it where it is.

### SCN-006: Section Plane tool
Status: approved
The toolbar's Section Plane button and Tools > Section Plane SHALL start the Section Plane tool, whose hint is "Place section plane on a face.". Over a face the tool SHALL show the plane in the face's plane; a click SHALL place a section plane there in the edit context, its arrows pointing into the face, and make it the active section plane, as one undo step. A click on no face SHALL place nothing.

### SCN-007: Section cut
Status: approved
With an active section plane, the viewport SHALL not draw the faces and edges on the side its arrows point away from, cutting them in the shader, and SHALL draw where the plane cuts the faces shown as thick black lines. Geometry within 0.05 mm of the plane SHALL stay drawn. With no active section plane, or one inside a group or component hidden by its tag, nothing SHALL be cut.

### SCN-008: Section plane entities
Status: approved
Every section plane shown SHALL be drawn as a rectangle in its plane, around the model as seen along the plane's normal with a margin of a tenth of its size, with an arrow at each corner the way it faces: orange when active, grey otherwise, blue when selected. A click on its outline with the Select tool SHALL select it, and Entity Info SHALL name it "Section Plane". Delete and the context menu's Erase SHALL erase it; Move, Rotate and Scale SHALL move it with the selection, and a copy SHALL leave it out. Its context menu SHALL hold Activate, which makes it the active section plane or, when it already is, leaves none active; Reverse, which turns its arrows the other way as one undo step, and Export Section as DXF ([dxf-export.md](dxf-export.md)).

### SCN-009: Saved with the document
Status: approved
A document file SHALL hold the tags with their visibility, each instance's tag, the section planes, the active section plane, the scenes, and the camera when it was saved. Opening a document SHALL show it from that camera. A file of format version 1, from before these, SHALL still open, with Untagged only, no scenes or section planes, zoomed to its extents.
