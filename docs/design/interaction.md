# Tools and inference

How tools turn pointer and keyboard input into precise model edits. What the user sees is in [modeler-ux.md](modeler-ux.md).

## Tools

Each tool is a state machine fed with pointer and key events and the inference result for the cursor. Until it commits, a tool only draws a preview and never touches the model. A commit produces one edit to one or more meshes, which is one undo step. Esc returns the tool to its start state.

The active edit context (the group or component being edited, or the top level) bounds what a tool can change: edits apply only to the mesh of the active context.

## Edit context

The document is a `model::Model` in `sketchy-core`: definitions, each owning one mesh and the instances of other definitions placed in it, with the top level as definition 0 ([ADR 0002](../adr/0002-planar-surface-mesh-per-group.md)). The edit context is a path of instance indexes from the top level (`App::path`). The app keeps the context's definition in model coordinates (`App::work`, `Definition::mapped` by the path's transform), so every tool works in model coordinates whatever the context; after each commit the app maps it back and puts it in the model, which bumps that definition's version. Commands that change definitions themselves (Make Group, Make Component, Make Unique, Explode) run on the model and load the context again.

`Model::placements` lists every definition drawn with its path and its transform to model coordinates. Picking and inference look at all of them as `inference::Placed` meshes, each with the index of its definition, rebuilt only when that definition's version changes. A pick in the context's own mesh is an edge or face; one in an instance it holds is that instance (`select::Entity::Instance`); one outside it is nothing, and a Select click there leaves the context. The renderer keeps GPU buffers per definition and draws each definition once for all its placements, instanced, fading those outside the context.

Opening a group whose definition another instance shares first gives it a copy of its own (`Model::make_unique`), so copies of groups share a definition only until one is edited, as in SketchUp.

The shape tools (Rectangle, Rotated Rectangle, Circle, Polygon, Arc, 2 Point Arc) share one state machine in the app (`shapes::ShapeTool`): the clicks so far, the normal of the face under the first click, the segment count and, for Arc, the angle swept, which follows the cursor so it can pass a half turn. Each stage names the plane its next point lies in, and the app turns the inference into a point on it: an inferred point is projected onto the plane, any other inference not in the plane gives way to where the cursor's ray meets it. The shape's geometry (rectangle corners, two-point arcs, bulge from a radius) is in `sketchy-core` (`shapes`). A typed value becomes the point the next click would have, so typing and clicking share one path; after a commit the tool keeps the mesh from before it and its state, and replays the last click with the value to amend it.

## Push/Pull

The Push/Pull tool (`pushpull::PushPullTool` in the app) starts on a press over a face and keeps the face, the pressed point and `Mesh::pull_direction`. Each frame the inference engine runs with no reference point; a point inference, or a point on a face out of the pushed face's plane, sets the distance level with it, and otherwise the distance is the point of the line through the pressed point along the direction that shows nearest the cursor (`inference::screen_nearest`). The preview is the face's outline moved by the distance and the side edges, drawn over the viewport. A click or the release of a drag commits `Mesh::push_pull`; a typed value commits or, after a commit, replays it from the mesh before it, as the other tools do. A tap of Ctrl (Option on macOS) toggles copying (see Modifier taps). A double-click is two clicks, the second ending a push that went nowhere, and then applies the last distance to the face under the cursor.

## Move, Rotate and Scale

The three tools live in the app's `transform` module (`MoveTool`, `RotateTool`, `ScaleTool`) and share one op in `sketchy-core`, `Definition::transform`, which takes what is transformed (`transform::Items`: vertices, edges, faces and instances) and one affine transform per copy: `Mesh::transform` moves the geometry, and an instance changes its transform or, copied, adds another instance of its definition. What a tool transforms is fixed when its operation starts: the selection, else what is under the cursor (`App::target`).

- **Move** keeps the items and the pressed point, runs the inference with that point as the reference (so Shift and the arrows lock as in Line), and commits the translation to the inferred point. A refused move (`transform::Bent`) stays under way and the status bar says why until the next commit or Esc.
- **Rotate** places its protractor on the face under the cursor, else the ground, or the plane an arrow key locked, turned to face the camera so a counter-clockwise turn on screen is positive. Its second and third points are projected onto that plane as a shape's points are (`App::onto_plane`); the angle is the signed angle between them about the normal.
- **Scale** shows grips on the axis-aligned box of the selection (`Mesh::bounds_of`); the factor is measured along the line from the fixed point through the pressed grip, the point of that line nearest the cursor unless a point inference sets it level.

After a commit each tool keeps the context's definition from before it, its items and its parameters; a typed value changes a parameter or, after a copy, the copy count, and replays the transform from that mesh, so the result is one undo step. An array is the list of multiples of the copy's transform: `1..=n` for `nx`, `k/n` for `/n`.

## Tags, scenes and section planes

Each instance names its tag (`Instance::tag`, an index into `Model::tags`, Untagged first). The app draws, picks and snaps to `Model::visible(path)`, the placements whose instances are all on shown tags or hold the edit context, so a hidden group drops out of the renderer, picking and the inference engine at once; the Outliner lists `Model::placements`, everything.

A section plane (`section::SectionPlane`) has an id, an origin and a normal pointing at the side kept; it lives in a definition's `sections` like an instance, so the Section Plane tool, Move, Reverse and Erase are ordinary commits on the edit context's definition, and `Entity::Section` selects one. `Model::active_section` names the active plane by the path of the placement drawing it and its id, which survives undo, moves and scenes; copies of a definition share their planes' ids and the path tells them apart, and when an edit has moved the instances on the path `Model::active_plane` falls back to the first plane with that id. The Section Plane tool takes the face under the cursor (`inference::pick_entity`) and the point hit, and places a plane facing into the face. After each model change the app recomputes the cut lines for the active plane (`App::recut`), and the renderer gets the plane as a clipping uniform.

A scene (`model::Scene`) stores a camera, the hidden tag indexes and the active section plane's path and id. Going to a scene sets the tags and the section plane at once and starts a transition, `Camera::lerp` with smoothstep over 2 seconds, advanced each frame; any navigation that records a camera for Previous ends it.

## Guides

A guide (`guide::GuideItem`, a line or a point) lives in `Definition::guides` as a section plane lives in `sections`, so it is moved, saved and undone with its definition. Each frame the app maps the guides of every placement drawn to model coordinates, draws them, and hands them to `Engine::guides`, where points join the point candidates and lines the linear ones. The Tape Measure (`guides::TapeTool` in the app) turns its clicks and typed values into a `GuideItem` or a factor to resize by, which the app commits; the Protractor (`guides::ProtractorTool`) takes its plane as Rotate does and yields a `GuideItem`.

## Modifier taps

Copy (Ctrl, Option on macOS) and Move's auto-fold (Alt, Command on macOS) toggle on a tap: the modifier pressed and released with no other key pressed in between. `ui::Tap` watches each frame's modifier state and key events, so Ctrl+Z or Ctrl+C never toggles copying; the app applies a tap to the active tool. For the Tape Measure a tap of the copy modifier goes to the next mode, and for the Protractor it toggles making a guide.

## Selection

The Select and Lasso tools only change the selection, a set of edges and faces of the active context's mesh and instances in it. Edits empty it, since they renumber entities, except Move, Rotate and Scale: `select::transformed` finds what the selected items became, the edges along their moved edges and the faces holding their moved faces' insides, or their last copies. A click picks with `inference::pick_entity`: the nearest visible edge within the inference radius, else the nearest face the cursor's ray hits. A box or lasso is a polygon in normalised device coordinates given to `select::within` in `sketchy-core`, which tests each edge and face projected by the camera (edges are clipped at the eye in perspective); the app only turns pointer input and modifiers into these calls.

## Undo

Before a commit the app clones the definitions it changes, the context's for a tool, into `undo::History` (`model::Snapshot`), named after the tool or command; Undo swaps those definitions with the last snapshot and Redo swaps back. Definitions are never removed, so a snapshot's instances always name existing ones. The history keeps the last 100 steps. Undo and Redo end the operation in progress, so a typed value can never amend a step that was undone.

## Inference engine

Input: the cursor ray, the placed meshes, the lock state and the tool's reference point (where the current line or move started).

1. **Point candidates** come from a spatial index over each mesh's edges and faces (`inference::MeshIndex`, two bounding volume hierarchies in `sketchy-core`), plus guides and the surface of reference scans. The edge index is queried with the cursor's ray widened to the pixel radius at each depth, so only edges near the cursor are looked at. Endpoints, midpoints, points on edges, intersections and circle centres in any visible group are candidates, so points snap across groups even though edits stay in one. A candidate is dropped when a ray from the eye to it meets a face first.
2. **Linear candidates** are relative to the reference point: the three drawing axes (`Model::axes`, handed to `Engine::axes` each frame), and parallel and perpendicular to the reference edge, the edge the cursor last hovered for a moment. Alignment with the axes through the point the cursor last hovered for a moment gives "from point" lines. On each line the candidate is the point that shows nearest the cursor on screen, where the line meets the plane of rays through the screen perpendicular from the cursor to the line's image.
3. **Planar candidates** are the face under the cursor, found by casting the ray through the face index.
4. The engine ranks points before lines and lines before planes, within a pixel radius: endpoints and midpoints, then a line crossing an edge, then a point on an edge, then two lines crossing, then one line, then a face. A point also aligned with a linear candidate keeps both, so the user can snap to an endpoint along an axis.
5. With no candidate, the point lies on the ground plane, or on a plane through the reference point facing the camera when the ground plane is behind it.

Holding Shift (Shift or Alt in the Line tool on Windows and Linux) locks the current linear or planar inference; the arrow keys lock an axis, or parallel/perpendicular to the last hovered edge. While locked, a point candidate under the cursor is projected onto the locked line or plane. The result carries the point, its kind and the lines to draw for it; the UX draws its colour and tooltip from the kind.

The same index answers navigation: the point pan, zoom and recentre pivot on is the nearest face the ray hits, else the nearest visible point on an edge within the radius.

The spatial index of a mesh is rebuilt when an edit to it commits, not during a tool's preview.

## Measurements box

A tool declares what a typed value means at each of its states: a length, a pair such as width and height, an angle, a segment count, or a copy count such as `5x` or `/5`. Values take a unit suffix and otherwise use the document's units.

Typing after a commit amends that commit: the tool restores the meshes as they were before it and replays it with the typed value, so the result is a single undo step.

The Measurements box takes keystrokes whenever the active tool accepts a value: a digit, `.` or `-` starts a value, and from then on every character goes to it rather than to the tool shortcuts. Lengths are parsed in `sketchy-core` (`units::parse_length`).

## Failure modes

- An op that cannot complete (a Move without auto-fold that would bend a face out of its plane, for example) cancels its commit; the tool stays in the state it was in and the status bar says why.
- A malformed typed value is ignored and the box shows it in red until the user types again.
