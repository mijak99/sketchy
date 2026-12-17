---
id: TASK-1
title: Architecture, stack and UX design for the modeler
status: In Progress
assignee: []
created_date: '2026-12-17T22:26:00Z'
updated_date: '2026-12-17T22:26:00Z'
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: docs, no spec (specs come with each feature ticket). Risk: ambiguity low, impact radius high (baseline for everything), reversibility easy, UI impact new.
<!-- SECTION:NOTES:END -->
