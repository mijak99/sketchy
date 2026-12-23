# Modeler UX

The whole of sketchy's user interface. A SketchUp user finds the same tools, shortcuts, modifier keys, inference colours, mouse navigation and panel names, and can work without relearning ([ADR 0003](../adr/0003-sketchup-interaction-conventions.md)). Icons, theme and name are sketchy's own. The mechanics behind it are in [interaction.md](interaction.md).

## Screen

```
+--------------------------------------------------------------------------------+
| File  Edit  View  Camera  Draw  Tools  Window  Help                            |
+----+---------------------------------------------------------+-----------------+
|▣ ▣ |  [Scene 1] [Scene 2] [Plan]                             | > Entity Info   |
|▣ ▣ |                                                         | > Materials     |
|▣   |                         |  (blue axis)                  | > Components    |
|▣   |                         |                               | > Tags          |
|▣ ▣ |                         +------- (red axis)             | > Scenes        |
|▣ ▣ |                        /                                | > Outliner      |
|▣ ▣ |                       / (green axis)                    |                 |
|▣ ▣ |                                                         |                 |
|... |                      viewport                          |                 |
+----+---------------------------------------------------------+-----------------+
| Select a face to push or pull. Ctrl = copy face.       | Distance | 2400 mm     |
+--------------------------------------------------------------------------------+
```

- **Menu bar**: File, Edit, View, Camera, Draw, Tools, Window, Help, holding the same commands under the same menus as SketchUp.
- **Toolbar**: a two-column tool set on the left, in SketchUp's Large Tool Set order: Select/Lasso, Paint Bucket/Eraser, Make Component, Line, Rectangle/Rotated Rectangle, Circle/Polygon, Arc/2 Point Arc, Move/Push/Pull, Rotate/Follow Me, Scale/Offset, Tape Measure/Dimensions, Protractor/Text, Axes, then Orbit/Pan, Zoom/Zoom Window, Zoom Extents/Previous and Section Plane. Tools sketchy lacks leave no gap. Each button shows its icon ([icons.md](icons.md)), and its tooltip gives the tool's name and shortcut.
- **Scene tabs**: above the viewport, one per scene; clicking a tab animates the camera to it.
- **Viewport**: red, green and blue drawing axes, for X, Y and Z until the Axes tool moves them, a horizon and a ground plane. Front faces have a light default colour and back faces blue-grey, so reversed faces stand out. Selected edges are blue and selected faces carry a blue stipple. Hidden and softened edges are not drawn.
- **Tray**: collapsible panels on the right: Entity Info, Materials, Components, Tags, Scenes, Outliner.
- **Units**: a new document is in millimetres.
- **Status bar**: on the left, the active tool's hint and modifier keys; on the right, the Measurements box with its label (Length, Distance, Angle, Dimensions…) and value.

## Keyboard

Shortcuts and modifier keys match SketchUp's 2026 defaults, so the same fingers do the same things. Shortcuts can be remapped in the preferences file. Modifiers below are named for Windows and Linux; macOS swaps them as SketchUp for Mac does:

| Windows and Linux | macOS |
|---|---|
| Ctrl (tool modifier: copy, add, toggle) | Option |
| Alt (tool modifier: auto-fold, sample, centre…) | Command |
| Shift | Shift |
| Ctrl + key (menu command) | Command + key |

Exceptions on macOS, as SketchUp for Mac has them:

- Alt becomes Option, not Command, for Rectangle's draw-from-centre, Lasso's add (Shift+Option removes) and Orbit's gravity-off.
- Eraser's unsoften is Option+Shift.
- Redo is Shift+Command+Z.
- Line's inference lock is Shift only.

### Commands

| Key | Command |
|---|---|
| Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S | New, Open, Save, Save As |
| Ctrl+Z, Ctrl+Y | Undo, Redo |
| Ctrl+X, Ctrl+C, Ctrl+V, Delete | Cut, Copy, Paste, Erase |
| Ctrl+A, Ctrl+T | Select All, Select None |
| G | Make Component |
| Shift+Z | Zoom Extents |
| K | Back Edges |
| Shift+S | Search: type a tool or command name, Enter runs it |
| Esc | Cancel the operation in progress, or leave the group being edited |

### Navigation

| Input | Does |
|---|---|
| Middle drag | Orbit |
| Shift + middle drag | Pan |
| Scroll | Zoom towards the cursor |
| Double middle click | Centre the view on the point clicked |
| O, H, Z | Orbit, Pan and Zoom tools. In Orbit, Shift pans and Alt turns off gravity-weighted orbit; in Zoom, Shift-drag changes the field of view |
| Camera menu | Standard views (Iso, Top, Front, Right, Back, Left, Bottom), Perspective, Parallel Projection, Zoom Window, Previous |

Navigation works in the middle of any tool operation without cancelling it.

### Tools

| Tool | Key | Modifiers | Typed values |
|---|---|---|---|
| Select | Space | Ctrl adds, Shift toggles, Ctrl+Shift removes. Dragging left to right selects what is fully inside (a solid box), right to left what the box crosses (a dashed box). Double-click selects a face with its edges, an edge with its faces, or enters a group. Triple-click selects everything connected. A click on empty space selects nothing. | |
| Lasso | Shift+Space | Shift toggles, Alt adds, Shift+Alt removes. A loop drawn clockwise selects what is fully inside, counter-clockwise what it touches; a click selects as Select does | |
| Line | L | Shift or Alt locks the current inference (the Windows card prints Alt, the Mac card and every other tool Shift; both work); arrows lock direction | Length |
| 2 Point Arc | A | Arrows lock direction | Bulge; `500r` radius; `12s` segments |
| Arc (centre) | | Arrows lock direction | Radius, then angle; `12s` segments |
| Rectangle | R | Alt draws from the centre | `length,width` |
| Rotated Rectangle | | Shift locks direction and plane; Alt locks the drawing plane after the first click | `width,angle` |
| Circle | C | Shift locks the current inference | Radius; `24s` segments |
| Polygon | | Shift locks the current inference | Radius; `6s` sides |
| Push/Pull | P | Ctrl pushes or pulls a copy of the face, leaving the original in place; double-click repeats the last distance | Distance |
| Follow Me | | Alt uses the face's perimeter as the path | |
| Offset | F | Alt lets the result overlap | Distance |
| Move | M | Ctrl copies (repeatedly); Shift locks the current inference; Alt auto-folds; arrows lock direction | Distance; after a copy, `5x` copies in a row or `/5` copies in between |
| Rotate | Q | Ctrl rotates a copy; arrows lock the rotation plane | Angle, or a slope such as `3:12`; after a copy, `5x` or `/5` |
| Scale | S | Ctrl scales about the centre; Shift toggles uniform | Factor (`1.5`), or a length with a unit (`10m`) |
| Tape Measure | T | Ctrl cycles Guide Line, Guide Point and Measure modes; arrows lock direction | After measuring, a length resizes the model, or the group being edited, to make that distance the typed length |
| Protractor | | Ctrl toggles making a guide; arrows lock the rotation plane | Angle |
| Dimensions | | | |
| Text | | | |
| Axes | | | |
| Section Plane | | | |
| Eraser | E | Shift hides, Ctrl softens and smooths, Alt unsoftens. Click an edge, or drag over edges to mark them and release to apply; faces are ignored | |
| Paint Bucket | B | Ctrl paints matching adjacent faces; Shift paints every face in the model that has the same material; Ctrl+Shift does so within the same object; Alt samples | |

Offset does not yet build the Alt overlap its row lists; the tool offsets a face without overlapping the result.

Hiding guides and selecting single guides are not built; Edit > Delete Guides removes them all. The Tape Measure does not measure an edge under a hovering cursor, and resizes without asking first, as Undo takes it back. The Protractor has no Alt to free it from its plane, and does not snap to steps of 15 degrees.

The Axes tool takes three clicks: the origin, a point on the red axis and a point towards the green axis. Inferences, arrow locks and the protractor then follow the axes; the ground plane, standard views, the plane shapes are drawn on, a rectangle's sides and Scale's grips do not. There is no command to reset the axes, and placing them is not undoable.

Every drawing tool closes a coplanar loop into a face. Drawing an edge across a face splits it. Pushing a face down onto a parallel face behind it cuts a hole through.

Values are typed straight away, without clicking the Measurements box, and use the document's units unless typed with a suffix (`3m`, `2'6"`). Typing after an operation completes changes that operation.

There is deliberately no Freehand, Pie, 3 Point Arc, 3D Text, Flip, Tag tool, walkthrough camera tools (Position Camera, Walk, Look Around), Solid Tools, Sandbox, Dynamic Components or Warehouse features.

## Inference

While a tool runs, the cursor snaps to the inference with the highest rank and shows it:

| Inference | Shown as | Tooltip |
|---|---|---|
| Endpoint | green dot | Endpoint |
| Midpoint | cyan dot | Midpoint |
| Intersection | black cross | Intersection |
| Circle centre | green dot | Center |
| Guide point | black dot | Guide Point |
| On edge | red square | On Edge |
| On guide | dashed gray line | On Guide |
| On face | blue diamond | On Face |
| Along an axis | line in the axis colour | On Red Axis / On Green Axis / On Blue Axis |
| Parallel or perpendicular to an edge | magenta line | Parallel to Edge / Perpendicular to Edge |
| Aligned with a point | dotted line in the axis colour | From Point |

Hovering an edge or point for a moment makes it the reference for parallel, perpendicular and from-point inferences. Holding Shift (Shift or Alt in Line) locks the current inference and thickens its line; the right, left and up arrows lock the red, green and blue axes, and the down arrow locks parallel or perpendicular to the reference edge.

## Groups and components

- G (or Edit > Make Component...) opens the Create Component dialog for the selection: a Definition name, `Component#1` and so on, then Create or Cancel. The context menu and the Edit menu also offer Make Group, which asks nothing. Either selects what it made.
- A click picks a whole group or component, and a window or crossing box picks it as it picks a face. A selected group or component shows its box, along its own axes, in blue.
- Double-click, or Edit Group / Edit Component on the context menu, opens a group or component for editing. Everything outside it fades. Esc with no operation under way, Edit > Close Group/Component, or a click outside leaves, back to the context holding what was clicked.
- Editing one instance of a component changes them all; Make Unique on the context menu splits one off. A copied group goes its own way once opened.
- Move, Rotate and Scale move a whole group or component, and keep it selected.
- Explode on the context menu puts a group's or component's contents back in the context holding it.
- The Outliner lists the nesting of groups and components, a group by its name and a component by its definition's name in angle brackets, and a click selects one. A double-click opens one for editing.
- Entity Info names the selected group, or the selected component's definition with how many instances it has.

## Tags, scenes and sections

- Tags apply to groups and components. The Tags panel lists Untagged first, then each tag with a visibility checkbox and its name, which can be edited, and an Add Tag button. Untagged always exists and is always shown. Entity Info sets the selected group's or component's tag. A hidden tag's groups and components are neither drawn, picked nor snapped to.
- A scene stores the camera, tag visibility and the active section plane. The Scenes panel adds, updates, deletes and orders scenes (+, -, Update, Up, Down). Scene tabs above the viewport go to a scene, its camera moving there over 2 seconds.
- A section plane placed on a face with the Section Plane tool cuts the model in the viewport, its arrows pointing into the face, at the part left drawn; the cut shows as thick black lines. It draws as an orange rectangle around the model with arrows when active, grey when not. Its context menu activates it, reverses it, and exports the cut as DXF.

## Context menu

Right-click selects what is under the cursor unless it is selected already, then shows the commands for the selection: Erase, Hide, Edit Group / Edit Component, Make Unique, Make Group, Make Component, Explode, Reverse Faces, Intersect Faces, Soften/Smooth Edges, Zoom Selection, Entity Info, and Export Section as DXF on a section plane.

## Documents

- **Title bar**: the document's file name, or `Untitled` before its first save, then ` - sketchy`; `*` follows the name while there are changes not saved, as in `house.sketchy* - sketchy`.
- **File menu**: New, Open..., Save, Save As..., Import..., then Exit. Open... and Save As... show the system's file dialogs for `.sketchy` documents, Import... for glTF binaries (`.glb`).
- **Unsaved changes**: New, Open..., Exit and closing the window ask `Save changes to "house.sketchy"?` with Save, Don't Save and Cancel when there are changes not saved.
- **Autosave**: every 5 minutes, changes not saved to a document that has a file go to a recovery copy beside it, `AutoSave_house.sketchy`. Saving or closing the document deletes the copy; after a crash it stays, and opening the document asks `"house.sketchy" was not closed properly. Open the recovery copy written at 14:32?` with Open Recovery Copy and Open Saved File.

## States

| State | What the user sees |
|---|---|
| Empty | A new document from the template: axes, ground plane, the Select tool, and the hint "Select objects. Shift to extend select. Drag mouse to select multiple." |
| Loading | Opening a file shows its name in the title bar at once and a progress bar in the status bar; the window stays responsive and the model appears when read. |
| Refreshing | A reference scan shows its geometry first, untextured, and its textures fill in while the user keeps working. |
| Importing | An import reads in the background with progress in the status bar; when ready, the imported groups are placed at the origin of the top level, ready to place with Move, and the status bar says how many came in and how many mesh primitives were skipped. |
| Saving | Save and autosave never block the viewport; the status bar shows the time of the last save. |
| Error | A failed operation leaves the model unchanged and explains why in the status bar. A file that fails to open shows a message naming the file and the reason; the current document stays open. |

Nothing waits on the network: the only requests are reads of local files.
