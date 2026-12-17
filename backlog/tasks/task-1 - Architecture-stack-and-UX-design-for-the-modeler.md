---
id: TASK-1
title: Architecture, stack and UX design for the modeler
status: Review
assignee: []
created_date: '2026-12-17T22:26:00Z'
updated_date: '2026-12-17T22:36:00Z'
labels:
  - docs
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Write the design baseline before any code: UX design (SketchUp-compatible interaction so skills transfer), architecture (Rust + winit + wgpu + egui, half-edge mesh per group, inference engine), stack ADR, and meshar interop (scan/primitives glTF import, DXF import/export).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 docs/design/modeler-ux.md describes tools, shortcuts, inference, navigation, selection and panels
- [x] #2 docs/design/architecture.md describes components, data model and rendering
- [x] #3 ADR records the stack choice
- [x] #4 docs/design/meshar-interop.md describes glTF and DXF exchange with meshar
- [x] #5 devkit check passes
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Design docs: architecture.md (overview), interaction.md (tools, inference, Measurements box), modeler-ux.md (whole UI, SketchUp conventions), meshar-interop.md (glTF/DXF exchange).
2. ADRs 0001 stack, 0002 surface mesh per group, 0003 SketchUp interaction conventions.
3. Gate B: user signs off UX doc and ADRs; then ADRs Accepted, fresh review, commit.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: docs, no spec (specs come with each feature ticket). Risk: ambiguity low, impact radius high (baseline for everything), reversibility easy, UI impact new.

Shortcuts and modifiers verified against SketchUp's official 2026 quick reference cards (Windows and Mac). Independent review: 3 blockers (Mac modifier exceptions, Line lock key, Mac Redo), 7 should-fix and nits, all fixed; re-review clean. ADR 0003 wording corrected before first commit (user does not have SketchUp access; pinned to 2026). Decision: Line accepts Shift or Alt for inference lock (cards disagree). MVP tickets TASK-2..15 created.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Design baseline committed: architecture.md, interaction.md (tools, inference, Measurements box), modeler-ux.md (SketchUp 2026 interaction incl. full keyboard map with macOS mapping), meshar-interop.md (glTF scan/primitives, DXF in/out with meshar layers), ADRs 0001-0003 accepted. Follow-up candidates: none.
<!-- SECTION:FINAL_SUMMARY:END -->
