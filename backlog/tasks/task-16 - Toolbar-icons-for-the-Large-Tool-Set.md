---
id: TASK-16
title: Toolbar icons for the Large Tool Set
status: To Do
assignee: []
created_date: '2026-12-18T08:22:00Z'
updated_date: '2026-12-18T08:22:00Z'
labels:
  - feat
dependencies: []
---

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each toolbar button shows an icon instead of a text code, legible at default and scaled DPI.
- [ ] #2 Active-tool highlight, disabled gray-out and tooltips are unchanged.
- [ ] #3 No new runtime dependencies; cargo test passes.
- [ ] #4 modeler-ux.md and an ADR describe the icon set and pipeline.
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Design one original SVG icon per toolbar tool in SketchUp's Large Tool Set style (ADR 0003: own artwork, not SketchUp's assets). Rasterize the SVGs at build time (build.rs with resvg, 1-3 sizes for HiDPI), embed with include_bytes!, load as egui images. Add an icons module and give each TOOLBAR entry an icon id; draw icons inside the 28px buttons, keeping selectable, disabled and tooltip behaviour. Update modeler-ux.md's toolbar line and write an ADR for the icon style and pipeline. Stage by tool: infrastructure first, then the tools that work today, then the rest as they are built.
<!-- SECTION:PLAN:END -->
