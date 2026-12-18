---
id: TASK-16
title: Toolbar icons for the Large Tool Set
status: Review
assignee: []
created_date: '2026-12-18T08:22:00Z'
updated_date: '2026-12-18T11:33:00Z'
labels:
  - feat
dependencies: []
---

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each toolbar button shows an icon instead of a text code, legible at default and scaled DPI.
- [x] #2 Active-tool highlight, disabled gray-out and tooltips are unchanged.
- [x] #3 No new runtime dependencies; cargo test passes.
- [x] #4 modeler-ux.md and an ADR describe the icon set and pipeline.
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Design one original SVG icon per toolbar tool in SketchUp's Large Tool Set style (ADR 0003: own artwork, not SketchUp's assets). Rasterize the SVGs at build time (build.rs with resvg, 1-3 sizes for HiDPI), embed with include_bytes!, load as egui images. Add an icons module and give each TOOLBAR entry an icon id; draw icons inside the 28px buttons, keeping selectable, disabled and tooltip behaviour. Update modeler-ux.md's toolbar line and write an ADR for the icon style and pipeline. Stage by tool: infrastructure first, then the tools that work today, then the rest as they are built.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Independent review (flow:review, fresh subagent): no blockers; all four ACs met. Should-fixes applied: icons.md stroke/offset/scale descriptions reconciled with the art; ADR 0007 png wording corrected; tools/write-icons.ps1 duplicate removed; test now ties every toolbar icon name to the embedded table; decoded rasters cached per process. Minor note left as-is: the modeler-ux mockup's ambiguous-width glyph alignment is pre-existing.

Re-review: all seven should-fixes resolved, no blockers. Residual stroke-width conformance fixed: zoom handle 3 -> 2.5 pt, zoom-window lens ring 2 -> 2.5 pt, eraser divider 2 -> 1.5 pt; icons.md names the plus (2.5 pt) and eraser dividers (1.5 pt).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Thirty original SVG icons in assets/icons follow the style guide in docs/design/icons.md; build.rs rasterizes them to 1x/2x/3x with resvg and embeds them, and the toolbar shows each icon in its button at every scale factor. Selection, disabled greying and tooltips are unchanged; 97 tests pass and devkit check is clean.
<!-- SECTION:FINAL_SUMMARY:END -->
