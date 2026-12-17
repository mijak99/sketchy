# Tools and inference

How tools turn pointer and keyboard input into precise model edits. What the user sees is in [modeler-ux.md](modeler-ux.md).

## Tools

Each tool is a state machine fed with pointer and key events and the inference result for the cursor. Until it commits, a tool only draws a preview and never touches the model. A commit produces one edit to one or more meshes, which is one undo step. Esc returns the tool to its start state.

The active edit context (the group or component being edited, or the top level) bounds what a tool can change: edits apply only to the mesh of the active context.

## Inference engine

Input: the cursor ray, the active context, the lock state and the tool's reference point (where the current line or move started).

1. **Point candidates** come from a spatial index over each mesh's vertices and edges, plus guides and the surface of reference scans. Endpoints, midpoints, intersections and circle centres in any visible group are candidates, so points snap across groups even though edits stay in one.
2. **Linear candidates** are relative to the reference point: the three axes, parallel and perpendicular to an edge the cursor hovered recently, and alignment with a point the cursor hovered recently ("from point").
3. **Planar candidates** are the face under the cursor.
4. The engine ranks points before lines and lines before planes, within a pixel radius. A point also aligned with a linear candidate keeps both, so the user can snap to an endpoint along an axis.
5. With no candidate, the point lies on the ground plane, or on a plane through the reference point facing the camera when the ground plane is behind it.

Holding Shift (Shift or Alt in the Line tool on Windows and Linux) locks the current linear or planar inference; the arrow keys lock an axis, or parallel/perpendicular to the last hovered edge. The result carries the point, its kind and the entity it came from; the UX draws its colour and tooltip from the kind.

The spatial index of a mesh is rebuilt when an edit to it commits, not during a tool's preview.

## Measurements box

A tool declares what a typed value means at each of its states: a length, a pair such as width and height, an angle, a segment count, or a copy count such as `5x` or `/5`. Values take a unit suffix and otherwise use the document's units.

Typing after a commit amends that commit: the engine undoes it and replays it with the typed value, so the result is a single undo step.

## Failure modes

- An op that cannot complete (a Move without auto-fold that would bend a face out of its plane, for example) cancels its commit; the tool stays in the state it was in and the status bar says why.
- A malformed typed value is ignored and the box shows it in red until the user types again.
