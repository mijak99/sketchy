---
id: TASK-2
title: App shell and viewport navigation
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T22:58:00Z'
labels:
  - feat
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Cargo workspace; winit + wgpu + egui window with menu bar, toolbar column, tray and status bar per modeler-ux.md; viewport with axes, ground plane and horizon; Orbit/Pan/Zoom (mouse + O/H/Z), Zoom Extents, standard views, perspective/parallel.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Window opens on Windows with the layout of modeler-ux.md
- [x] #2 Middle-drag orbits, Shift+middle pans, scroll zooms to cursor, double middle click recentres
- [x] #3 O, H, Z, Shift+Z and Camera menu views work
- [x] #4 cargo test and clippy pass
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Workspace crates/core (camera maths, headless tests) + crates/app (winit/egui-winit/egui-wgpu shell, wgpu background+axes renderer, egui panels, navigation input). --screenshot renders the same frame offscreen to PNG. Spec docs/specs/viewport-navigation.md NAV-001..014; architecture.md gains Code layout; modeler-ux.md notes toolbar button codes.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Spec: NAV-001..NAV-014

Implemented in c758abc. Spec NAV-001..014 (docs/specs/viewport-navigation.md); architecture.md gains Code layout; modeler-ux.md notes toolbar button codes.
- Stack: egui/egui-winit/egui-wgpu 0.38 (wgpu 30, winit 0.30), glam 0.34, pollster, png 0.18 (already in the dep tree via egui-winit). No eframe, so one frame function serves the window and `sketchy --screenshot <png>` (offscreen, verified visually: iso default, parallel Front, Zoom tool FOV readout).
- Camera in crates/core (f64, reverse-Z infinite perspective, camera-relative rendering). Navigation pivots on the ground plane or target depth; model picking and model Zoom Extents are tracked as TASK-4 AC #5.
- Judgement calls (no SketchUp to check): Iso looks from front-right above (red to lower right, green to upper right); standard views keep target and distance (no zoom-extents, no animation); orbit is grab-like (drag right turns model right, drag down views from above); scroll 0.8x per notch; gravity-off modifier is Alt per SketchUp 2024/2025 Windows cards. Please sanity-check Iso and standard-view framing against SketchUp habits.
- Tools not built yet show disabled in the tool set and Draw/Tools menus; Edit/Help hold disabled placeholders; Window > Default Tray toggles the tray; View > Axes toggles axes.
- Review: 3 blockers (deferral comments, target/ not ignored) and should-fixes (repaint delay, dropped texture deltas, pitch clamp/roll, Iso direction, Previous on Zoom Window) fixed; re-review should-fixes fixed. Left as is: a Lost surface is reconfigured rather than recreated (nit).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Cargo workspace (crates/core headless camera, crates/app binary sketchy) with a winit + egui + wgpu window laid out per modeler-ux.md: menu bar, two-column Large Tool Set, tray (Entity Info..Outliner), status bar with hint and Measurements box; viewport with red/green/blue axes (dotted negatives), sky, horizon and ground. Navigation: middle-drag orbit (gravity), Shift+middle pan, scroll zoom to cursor, double middle click recentre, O/H/Z/Space tools with Shift/Alt modifiers, Shift+Z Zoom Extents, Zoom Window, Previous, standard views, perspective/parallel, FOV in Measurements box. 27 tests name NAV-001..014; clippy and devkit check clean. Follow-up candidates: recreate a Lost wgpu surface; model picking and model extents (TASK-4 AC #5).
<!-- SECTION:FINAL_SUMMARY:END -->
