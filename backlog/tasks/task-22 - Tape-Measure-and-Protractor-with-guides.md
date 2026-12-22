---
id: TASK-22
title: 'Guides: storage, file format, inference and drawing'
status: Review
assignee: []
created_date: '2026-12-19T21:49:00Z'
updated_date: '2026-12-22T23:51:00Z'
labels:
  - feat
dependencies:
  - TASK-7
  - TASK-8
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Guides in the document: guide lines (infinite, dashed) and guide points, stored in the definition they were made in, saved in the native file (format version 3), snapped to by every tool (inference) and drawn; Edit > Delete Guides removes them all. The tools that make guides are TASK-29 (Tape Measure) and TASK-30 (Protractor). Split out of TASK-15.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Guide lines and guide points are stored in the definition they were made in, move, scale and explode with it, and are undone with the step that made them
- [x] #2 Guides are saved in the native file (format version 3); version 1 and 2 files still open with no guides
- [x] #3 Every tool snaps to guides: Guide Point, On Guide, and Intersection with edges; Inference::along gives the direction of the edge or guide under the cursor
- [x] #4 Guides are drawn dashed (points as crosses); Edit > Delete Guides, also found by search, removes all of them as one undo step
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Goal: guides in the document. A guide is a construction aid: an infinite dashed guide line or a guide point. This ticket makes them exist everywhere except in the tools that create them: stored in the Definition, saved in the file (format version 3), snapped to by every tool (inference), drawn dashed, and removed by Edit > Delete Guides. The Tape Measure (TASK-29) and the Protractor (TASK-30) create them, and depend on this ticket; here the tests put guides in App::work.guides directly. Behaviour follows SketchUp's help (help.sketchup.com/en/using-guides, read 2026-12-20). Do the steps in order and run the check at the end of each before starting the next. Do not commit until step 5 (one commit per ticket).

Mirror these, read them first:
- Section planes (TASK-11) for how a thing lives in a Definition, is moved by Definition::mapped, saved, drawn and undone: crates/core/src/section.rs, Definition::sections and Model::explode in crates/core/src/model.rs, App::section_input / draw_section and the loop that draws sections in fn viewport in crates/app/src/ui.rs, the ModelV1 mirror in crates/core/src/file.rs.
- Inference: crates/core/src/inference.rs (all of it), crates/core/tests/inference.rs, docs/specs/inference.md.
- Offset (TASK-20) for how ui.rs code and its tests are laid out: the offs_ tests.

Decisions already made (do not reopen):
D1 Names. The core type is guide::GuideItem, not Guide: inference::Guide already means "a line drawn for an inference".
  pub enum GuideItem { Line { origin: DVec3, dir: DVec3 /* unit */ }, Point(DVec3) } in new crates/core/src/guide.rs, deriving Clone, Copy, Debug, PartialEq, Serialize, Deserialize. Methods: mapped(&self, t: &DAffine3) -> GuideItem (Line: origin by transform_point3, dir by transform_vector3 then normalize; Point: transform_point3) and name(&self) -> &'static str ("Guide Line" / "Guide Point"; the tools in later tickets name their undo steps with it). Add pub mod guide; to lib.rs. Nothing else goes in guide.rs yet.
D2 Storage. Definition gets pub guides: Vec<GuideItem>, declared right after sections. Definition::mapped maps them. Model::explode moves them into the parent (mapped by the instance's transform) like sections. Every other place that builds a Definition with all fields (model.rs make, the file.rs ModelV1 conversion) gets guides: Vec::new(); let the compiler find them. Undo comes free: a commit snapshots the whole Definition.
D3 File. VERSION becomes 3. Version 3 is the new Definition layout. Version 2 files are read through private mirrors ModelV2 and DefinitionV2 in file.rs (ModelV2 fields in this order: defs: Vec<DefinitionV2>, versions: u64, tags: Vec<Tag>, scenes: Vec<Scene>, active_section: Option<SectionRef>, camera: Option<Camera>; DefinitionV2 fields in this order: name, group, mesh, instances: Vec<Instance>, sections: Vec<SectionPlane>, version) converted with guides: Vec::new(). Version 1 keeps its mirror, its conversion just gains guides: Vec::new(). The field order of a mirror must equal the order the old build wrote, or postcard misreads. No new ADR: ADR 0005 already says a serialized change bumps the version and old versions stay readable. Do not edit ADR 0005.
D4 Inference. Add Kind::GuidePoint (tooltip "Guide Point", black dot Marker::Dot with Color32::BLACK) and Kind::OnGuide (tooltip "On Guide", colour GUIDE below, no marker). Engine gets pub guides: Vec<GuideItem> (model coordinates, filled by the app every frame, empty by default so every existing test is unchanged). In Engine::infer: guide points join the point candidates with Kind::GuidePoint (same ranking as endpoints and midpoints, within RADIUS_PX, not occlusion tested); guide lines join Engine::lines() as Line { origin, dir, kind: Kind::OnGuide } even when there is no reference point (put them outside the if let Some(r) block). So they rank as one line, cross edges as Intersection, and lock with Shift or arrows like any line. In the locked branch, Kind::GuidePoint becomes Free next to Endpoint, Midpoint, Intersection, OnEdge. Inference gets pub along: Option<DVec3>: the unit direction of the edge when kind is OnEdge, of the guide line when kind is OnGuide, else None (the Tape Measure uses it); set it at the two sites that build those inferences and along: None at every other Inference literal. A shown OnGuide inference draws no inference line of its own (the guide itself is drawn): in App::draw_inference skip a g in inf.guides whose kind is Kind::OnGuide.
D5 Drawing. const GUIDE: Color32 = Color32::from_rgb(90, 90, 90). A guide line is drawn dashed, 1 px, across the viewport; a guide point as a small cross (two 8 px diagonals) in GUIDE. All guides of every shown placement are drawn and inferred: fn guides(&self) -> Vec<GuideItem> on App = self.placements.iter().flat_map(|p| self.model.defs[p.def].guides.iter().map(move |g| g.mapped(&p.transform))).collect(). Not built (ponytail, add on request): selecting, moving or erasing single guides, hide/unhide, finite guide segments.
D6 Delete Guides: Edit menu item and a search command "Delete Guides" delete every guide in the model as one undo step "Delete Guides" (SketchUp: Edit > Delete Guides, all guides).

Step 1. Docs.
 a) New docs/specs/guides.md (style of docs/specs/offset.md, capability "Guides and measuring", code GUIDE, every requirement Status: approved): GUIDE-001 Guides in the document (D1, D2; they move, scale and explode with their definition; one undo step with what made them). GUIDE-002 Saved in the file (format version 3; versions 1 and 2 still open, with no guides). GUIDE-003 Inference (D4; scenario: a guide point at (500, 500, 0) in top view, the cursor 10 mm off, snaps to it and shows Guide Point). GUIDE-004 Showing guides (D5). GUIDE-005 Delete Guides (D6). The Tape Measure and Protractor tickets append GUIDE-006 and up; do not write those.
 b) docs/specs/document-files.md: add "the guides placed in it" to the list of what a document is (after "the section planes placed in it") and to what FILE-005 says is equal after a round trip.
 c) docs/specs/inference.md: in INF-008 say a guide point ranks with endpoints and midpoints, and a guide line with the axis, parallel, perpendicular and from-point lines; add "On Guide" and "Guide Point" to the kinds INF-012 shows.
 d) docs/design/modeler-ux.md: inference table gets a row "On guide | dashed gray line | On Guide" (the Guide point row is there already); add one sentence after the Tools table paragraph: hiding guides and selecting single guides are not built.
 e) docs/design/interaction.md: a short section "Guides" after "Tags, scenes and section planes": guides live in Definition::guides like section planes, and the app passes every placement's guides, mapped, to Engine::guides each frame.
 Check: devkit check (a warning for requirements with no test is expected until step 4).

Step 2. Core: guides in the model and the file.
 a) crates/core/src/guide.rs and the model.rs and file.rs changes of D1, D2, D3.
 b) Tests. New crates/core/tests/guides.rs, GUIDE-001: mapped by translation (10, 20, 30) moves a Line's origin and keeps dir; mapped by scale 2 keeps dir unit; a Definition with a 1000 mm edge from the origin along X, a section plane and a guide point, mapped by from_scale(2), has the edge ending at (2000, 0, 0) and the plane and point doubled; Model::explode puts a group's guides in the parent, moved by the instance's transform. In crates/core/tests/file.rs: change the version assertions to 3 (bytes[8..12] == 3u32.to_le_bytes(), (MAGIC, VERSION) == (b"SKETCHY\0", 3), "version 4", "up to version 3"); GUIDE-002 test guide_002_guides_are_saved (a model with a guide line and a guide point in ROOT and one in definition 1 round-trips equal and bit for bit, as scn_009 does); GUIDE-002 test guide_002_version_2_files_still_open: in the test file define #[derive(Serialize)] mirrors ModelV2 and DefV2 with the field orders of D3 (use sketchy_core types Mesh, Instance, SectionPlane, Tag, Scene, SectionRef, Camera), build one for a model with a single edge and a section plane, write it as header MAGIC + 2u32 LE then postcard::to_extend(&v2, header), and assert decode gives a Model equal to the same model built the new way, with no guides. Build both by pushing into Model::default() directly (mesh.add_edge, defs[ROOT].sections.push(SectionPlane { id: 1, .. })), never new_id or touch, so the private counters stay 0 in both and equal the 0s you write into the mirror (a test cannot read Model::versions).
 Check: cargo test -p sketchy-core, and cargo build (the app crate must still build: only Definition struct literals can break it; add guides: Vec::new() or ..Default::default() where the compiler says).

Step 3. Core: inference.
 Implement D4 in crates/core/src/inference.rs. Order: new Kind variants and their tooltip arms; Engine.guides; points; lines(); the locked-branch Free list; Inference.along at all literals.
 Tests in crates/core/tests/inference.rs (use the top() and from() helpers; put the guides in e.guides = vec![...]; the mesh may be Mesh::new() or line()): GUIDE-003 a guide point (500, 500, 0), cursor (510, 495, 0): kind GuidePoint, point (500, 500, 0); cursor (300, 300, 0): Free. A guide line origin (0, 300, 0) dir X with no reference, cursor (700, 310, 0): kind OnGuide, point.y within 1 of 300, along parallel to X. The same guide line with an edge from (400, 0, 0) to (400, 800, 0), cursor (400, 300, 0): kind Intersection, point within 1 of (400, 300, 0). along on an edge: line(ZERO, (1000,0,0)) with the cursor (300, 20, 0): kind OnEdge and along parallel to X (cross product length < 1e-9). Add GuidePoint and OnGuide to the tooltip assertions of inf_012.
 Check: cargo test -p sketchy-core.

Step 4. App: ui.rs.
 - shown_as: GuidePoint => (Some(Marker::Dot), Color32::BLACK), OnGuide => (None, GUIDE) (cargo build names every other exhaustive match on Kind). Add Kind::GuidePoint to the three matches!(inf.kind, Kind::Endpoint | Kind::Midpoint | Kind::Intersection | Kind::OnEdge) in ui.rs (find them with: rg "Kind::OnEdge\)" crates/app/src/ui.rs).
 - fn guides (D5). In fn infer set self.engine.guides = self.guides(); before the first self.engine.infer. In fn draw_inference skip OnGuide inference lines (D4).
 - fn draw_guide(&self, painter: &egui::Painter, g: &GuideItem) (the Tape Measure uses it to preview). Point: the cross. Line: first find the parameter range [lo, hi] of origin + dir * t to draw, starting with [-1e6, 1e6]; in perspective cut it to what is in front of the camera: with f = self.camera.forward(), a = dir.dot(f), b = (origin - self.camera.eye).dot(f), the points with a*t + b > 1.0 are in front; if a > 1e-9 then lo = lo.max((1.0 - b) / a); if a < -1e-9 then hi = hi.min((1.0 - b) / a); if |a| <= 1e-9 and b <= 1.0 draw nothing. Project both ends with to_screen, clip the screen segment to self.viewport with this helper (without it a dashed line millions of pixels long makes millions of dashes), then painter.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.0, GUIDE), 6.0, 4.0)):
     fn clip_line(a: Pos2, b: Pos2, r: Rect) -> Option<[Pos2; 2]> { let (d, mut t0, mut t1) = (b - a, 0.0f32, 1.0f32); for (p, q) in [(-d.x, a.x - r.left()), (d.x, r.right() - a.x), (-d.y, a.y - r.top()), (d.y, r.bottom() - a.y)] { if p == 0.0 { if q < 0.0 { return None; } } else { let t = q / p; if p < 0.0 { t0 = t0.max(t) } else { t1 = t1.min(t) } } } (t0 <= t1).then(|| [a + d * t0, a + d * t1]) }
   Call draw_guide for every self.guides() in fn viewport next to the section drawing (before the tool's input runs, so a tool's preview is on top).
 - Delete Guides: Command::DeleteGuides, ("Delete Guides", Command::DeleteGuides) in commands(), the arm in run_command, an Edit-menu button, and
     pub fn delete_guides(&mut self) { self.cancel(); let ids: Vec<DefId> = (0..self.model.defs.len()).filter(|&d| !self.model.defs[d].guides.is_empty()).collect(); if ids.is_empty() { return; } self.steps.commit("Delete Guides", self.model.snapshot(&ids)); for &d in &ids { self.model.defs[d].guides.clear(); self.model.touch(d); } self.edits += 1; self.load(); }
 - Tests in the ui.rs tests module (read Harness, ground_rect, grouped, grp_006 first; put the requirement ID in a comment above each test; tests need the top view: ground_rect sets it, else h.app.camera.set_view(StandardView::Top)). Put guides in with h.app.work.guides.push(..) then h.app.mesh_changed(). GUIDE-003: with a guide point in work.guides the Line tool (key L, h.hover near it) has inference kind GuidePoint, and with a guide line it has OnGuide. GUIDE-004: App::guides() maps a guide in a placed group by the group's transform; clip_line clips a segment from (-1e6, 50) to (1e6, 50) to the rect's left and right edges and returns None for a segment wholly outside. GUIDE-005: with a guide line and a point in work.guides, delete_guides empties them, steps.names() == (Some("Delete Guides"), None), and undo brings both back; the search command "Delete Guides" is listed by matches("delete g"). The existing srch_ tests and layout_follows_modeler_ux must still pass unchanged.
 Check: cargo build, then cargo test.

Step 5. Verify and finish: cargo build; cargo test; cargo clippy --all-targets -- -D warnings; devkit check (no errors; GUIDE-001..005 each have a test naming them). The app cannot make a guide yet, so there is nothing to run by hand: say so in the final summary. flow:review, one commit "feat: guides in the document, inference and drawing", trailers Task: TASK-22, Req: GUIDE-001..GUIDE-005. Tick the ACs, write the final summary, push to origin.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: feat (label set). Spec required (new docs/specs/guides.md, plus edits to document-files.md, inference.md, modeler-ux.md, interaction.md, see the plan). No ADR: the file format bump follows ADR 0005. Risk: ambiguity low (decisions in the plan, from SketchUp's help pages), impact radius medium (core model, file format 2 to 3, inference engine, drawing), reversibility easy, UI impact small (dashed guides, one menu item).

Split: TASK-22 was one ticket for Tape Measure, Protractor and guides; it is now this foundation (guides in the document, file, inference, drawing, Delete Guides), TASK-29 (Tape Measure) and TASK-30 (Protractor). The old acceptance criteria are reworded accordingly. Deliberately not built (ponytail, each a follow-up if wanted): selecting, moving or erasing single guides, hide and unhide guides, finite guide segments.

Implemented per plan, with these departures:
- Guide lines are projected and clipped in f64 (App::project, clip_line on DVec2) and run 100 km each way: the f32 helper in the plan put clipped ends up to 24 px off in perspective (measured in review).
- A guide line lying along an axis, parallel or perpendicular line from the reference gives way to it (and a from-point line gives way to the guide), otherwise rounding made the inference flicker between the two.
- Engine::guides is set once per frame in fn viewport, not in fn infer, because Push/Pull and Offset call the engine directly.
- Delete Guides covers the definitions placed in the model, and leaves an operation under way alone when there are no guides.
- A guide locked with Shift is drawn thicker, as INF-010 asks of any locked line.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Guide lines and guide points exist in the document: stored per definition, moved/scaled/exploded with it, saved in format version 3 (versions 1 and 2 still open), snapped to by every tool (Guide Point, On Guide, Intersection), drawn dashed or as a cross, and removed by Edit > Delete Guides (also in search) as one undo step. Specs: GUIDE-001..005, plus INF-007/008/010/012 and FILE-005 wording. Full test suite, clippy and devkit check pass; independent review had no blockers and its findings were fixed. Not tried by hand: no tool makes a guide until TASK-29. Pre-existing, possible follow-up: opening a file checks references but not numbers, so a damaged file with a NaN or zero direction (section plane or guide) still opens.
<!-- SECTION:FINAL_SUMMARY:END -->
