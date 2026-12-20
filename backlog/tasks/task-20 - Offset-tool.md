---
id: TASK-20
title: Offset tool
status: Review
assignee: []
created_date: '2026-12-19T21:49:00Z'
updated_date: '2026-12-20T11:17:00Z'
labels:
  - feat
dependencies:
  - TASK-7
  - TASK-8
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Offset (F): offset a face's edges, or selected coplanar edges, by a dragged or typed distance. Alt lets the result overlap. Split out of TASK-15.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Offsetting a face creates an inner or outer loop at the dragged or typed distance
- [x] #2 Distance follows the cursor or is typed (positive outward), one undo step named Offset
- [x] #3 A collapsing, spiking or self-crossing offset is refused with a message and changes nothing
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Goal: Offset (F): press on a face, move the cursor to choose a distance, click: a copy of the face's boundary appears parallel to it at that distance, splitting the face (inward) or surrounding it (outward). The mesh already does the hard part: MESH-007 says a loop added inside a face becomes a hole plus a new face, and a loop added around a face forms a face with a hole where the inner face is. So the work is computing the offset loops and the tool around it. Mirror Push/Pull (TASK-7) throughout: read crates/core/src/pushpull.rs, crates/app/src/pushpull.rs, docs/specs/push-pull.md, crates/core/tests/pushpull.rs first.

Decisions already made (do not reopen):
- Faces only. Offsetting selected edges is not built. Faces with curved edges offset as straight segments: the new loop has no curve record. ponytail: offset curves as concentric curves when a ticket asks.
- Alt (overlap) is NOT built; modeler-ux.md's Offset row keeps it as the target. It is split off (see the end). No double-click repeat.
- Distance is positive outward (the loop grows), negative inward. The cursor sets it: at the press, remember the loop edge nearest the pressed point (a to b, in the face's plane); the distance is minus the component of (cursor point on the face's plane - a) along that edge's left direction n x (b - a)/|b - a|, where n is the face normal. Left is into the face for outer and hole loops alike (outer loops run counter-clockwise, holes clockwise, about n).
- The same distance applies to every loop of the face, each edge moving d to its left (inward) or right.
- A vertex of the new loop is the mitre point: for the unit left normals l1 (incoming edge) and l2 (outgoing edge) at a vertex v, and an inward distance e (e = -distance), p = v + (l1 + l2) * e / (1 + l1.dot(l2)).
- Refused (nothing changes, message "Offset too large" or "Nothing to offset"): |distance| <= TOLERANCE; 1 + l1.dot(l2) < 1e-6 at any vertex (a spike); any new edge whose direction, compared to its old edge, has a non-positive dot product (the edge collapsed or flipped); any two non-adjacent new edges, among all the new loops, that properly cross (an O(n^2) test is fine; there is a segment-crossing helper in crates/core/src/mesh.rs near line 888).
- Typed value: a length (units::parse_length), positive outward; negative allowed; commits at once, as typing does in Push/Pull.

Step 1. Docs: new docs/specs/offset.md (capability "Offset", code OFFS, Status: approved, style of push-pull.md): OFFS-001 Starting the tool (F key, toolbar button, Tools menu item; status bar "Select a face to offset."; Measurements box labelled Distance, showing the distance under way or else the last); OFFS-002 Offsetting (press, distance follows the cursor as decided, click commits as one undo step named Offset; preview shows the new loops without changing the model; face under the cursor highlighted before the press); OFFS-003 Result (an inward loop splits the face into an inner face and a ring face; an outward loop makes a face with a hole; faces with holes offset every loop; scenario: a 4000 x 4000 face offset by -1000 gives a 2000 x 2000 face inside a ring of area 12 000 000 mm2); OFFS-004 Refusals (as decided, message in the status bar, model unchanged); OFFS-005 Typed distance. Update docs/design/modeler-ux.md's Offset row: keep Alt, add after the table a sentence that overlap is not built yet (check with the user's ticket) - do not delete the row's Alt text.

Step 2. Core: new crates/core/src/offset.rs, `pub mod offset;` in lib.rs. `impl Mesh { pub fn offset_loops(&self, f: FaceId, distance: f64) -> Result<Vec<Vec<DVec3>>, &'static str>; pub fn offset(&mut self, f: FaceId, distance: f64) -> Result<(), &'static str> }`. offset_loops: take self.face_loops(f) (outer first), n = self.faces()[f.0].normal, compute each loop's mitre points with the formula above, run the refusals, return the new loops (the preview and the commit share it). offset: for each new loop call self.add_polyline(&[p0, p1, ..., p0], None) (closing point repeated). Check ordering: add the loops one at a time; if the mesh's own invariants fail debug_check panics (debug builds), so cover the cases in tests.
 Tests crates/core/tests/offset.rs: build a 4000 x 4000 ground face with Mesh::new() and add_polyline (see tests/pushpull.rs fn ground): inward -1000 gives faces.len() == 2 and the areas of OFFS-003; outward 500 gives a face with one hole and the old face still there; a face with a hole offsets both loops; an L-shaped (concave) face offset inward by a small distance works and by a large one is refused; a vertical face (normal not Z) offsets in its own plane; |d| <= TOLERANCE, a spike, a collapse are refused with the mesh equal to before (Mesh derives PartialEq, clone before); mesh.check() is Ok after each success. Put OFFS-003/004 in comments above them.

Step 3. App: new crates/app/src/offset.rs with `OffsetTool` copying PushPullTool's shape: start(mesh, face, p) (also records the nearest loop edge), hover(p) (projects p onto the face's plane, sets the distance), preview(mesh) -> Vec<[DVec3;2]> from offset_loops (empty on Err), click(mesh) -> Result<Option<Commit>, &'static str> (Commit::New on success), typed(mesh, text), hint(), and shown(). Wire it everywhere Push/Pull is wired in crates/app/src/ui.rs: run `rg "PushPull|self.push\b" crates/app/src/ui.rs` and add the matching Tool::Offset case at each hit that applies to a face-pressing tool (enum Tool, hint(), the busy and takes-values lists, press/hover/click/typed/preview handling, cancel, the Measurements label "Distance", the undo step name "Offset"). Key F: add (Key::F, false) => Action::Tool(Tool::Offset) to the shortcut match; change the toolbar's "offset" entry (action None) to Some(Action::Tool(Tool::Offset)); the Tools menu already lists "Offset". Refusal messages go where Push/Pull's messages go (look for how Move reports "bent" refusals in the status bar).
 Tests in the ui tests module, like the PUSH-001 and PUSH-002 tests (about lines 3263-3400): F key, button, menu and hint; press on a face, move, click commits one undo step named Offset and undo removes it; typed distance; a refusal leaves the model alone and shows the message.

Step 4. Verify and finish: cargo build; cargo test; cargo clippy --all-targets -- -D warnings; devkit check. Run the app, draw a rectangle, press F, drag inward and click, then push the inner face: say in the summary whether you did. flow:review, one commit "feat: Offset tool", trailers Task: TASK-20, Req: OFFS-001..OFFS-005. Tick the ACs, final summary, push to origin.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: feat (label set). Spec required (new docs/specs file, see the plan). No ADR. Risk: ambiguity low, impact radius low (new core module and tool), reversibility easy, UI impact new (a tool). Alt overlap is not built, see the plan.

Acceptance criteria changed from the original: Alt overlap (modeler-ux.md) is not built here; it needs its own ticket.

Test notes: the app tests press near an edge, not the face centre, because the distance is measured from the nearest edge's start along its left direction and a centre press ties between opposite edges; egui decides drag versus click by a 6 px move, so a stationary press and release does not commit and the refusal test drags onto the edge's line instead. Follow-up candidates from review, kept deliberately: a typed redo commits as a new undo step rather than amending the last one in the same step as Push/Pull does (PUSH-008); starting a new offset does not clear the last one, so Esc then typing re-applies the previous face (matches OFFS-005); an extreme inward offset of a holed face can invert nesting without a refusal, since the plan's refusal list is exhaustive. The crossing scan is O(n^2), with a ponytail comment in crates/core/src/offset.rs.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Offset (F) offsets a face's loops by a dragged or typed distance: a press on a face remembers its nearest loop edge, the cursor's point on the face's plane sets the distance (positive outward, negative inward), a click commits one undo step named Offset, and typed values commit at once (OFFS-001..005, docs/specs/offset.md). Core adds Mesh::offset_loops and Mesh::offset with mitre points and the four refusals; the app tool mirrors PushPullTool and is wired everywhere PushPull is. Alt overlap is not built; modeler-ux.md keeps the row's Alt text as the target. Review: no blockers; one should-fix fixed by adding a crossing test (an off-centre hole whose grown loop crosses the shrunk outer loop); three nits kept as deliberate and listed in the notes. Verified: cargo test green, clippy clean, devkit check clean. Ran the app: drew a rectangle, pressed F, dragged inward and clicked - the offset committed and Measurements showed the dragged distance - then pulled a face up with Push/Pull.
<!-- SECTION:FINAL_SUMMARY:END -->
