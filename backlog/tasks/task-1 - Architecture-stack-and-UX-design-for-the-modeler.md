---
id: TASK-1
title: Architecture, stack and UX design for the modeler
status: In Progress
assignee: []
created_date: '2026-12-17T22:26:00Z'
updated_date: '2026-12-17T22:28:00Z'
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
- [ ] #1 docs/design/modeler-ux.md describes tools, shortcuts, inference, navigation, selection and panels
- [ ] #2 docs/design/architecture.md describes components, data model and rendering
- [ ] #3 ADR records the stack choice
- [ ] #4 docs/design/meshar-interop.md describes glTF and DXF exchange with meshar
- [ ] #5 devkit check passes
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
<!-- SECTION:NOTES:END -->
