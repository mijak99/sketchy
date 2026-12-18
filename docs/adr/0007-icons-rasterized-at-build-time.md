# 0007. Toolbar icons are SVGs rasterized at build time

Status: Superseded by 0008
Date: 2026-12-18

## Context

The toolbar shows a short code on each button (modeler-ux.md); SketchUp's Large Tool Set shows an icon per tool, and the user wants that look. ADR 0003 makes the artwork sketchy's own, so the icons are drawn fresh, following the style guide in [icons.md](../design/icons.md). egui 0.38 draws no SVG, and the app keeps its runtime dependencies to a minimum (ADR 0001).

## Decision

- One original SVG per tool lives in `assets/icons/`: the source of truth, and the only place an icon is edited.
- The app's `build.rs` rasterizes every SVG to PNG at 1x, 2x and 3x (20, 40 and 60 px) with **resvg**, and the results are embedded into the binary with `include_bytes!`. resvg is a build-time dependency; png was already a runtime dependency (the screenshot output uses it) and the build script reuses it, so the runtime dependencies do not change.
- The app picks the raster nearest the window's scale factor and shows the icon at 20 pt inside its 28 pt button. egui's disabled look greys the icon, the selected tool keeps its highlight, and tooltips keep the tool's name and shortcut.
- Menus and tray stay text-only, as in SketchUp.

## Alternatives

- **An icon font**: one dependency and no build step, but monochrome glyphs cannot carry the SketchUp look, and the glyphs would have to be drawn anyway.
- **Drawing icons in egui code**: no assets, but thirty hand-drawn glyph functions, no designer-editable source, and the same work at lower quality.
- **Rasterizing at runtime**: the same resvg in the runtime dependencies, paid at every start; build time pays it once.

## Consequences

- Changing an icon is an SVG edit and a rebuild.
- Icons ship inside the binary; there are no loose asset files to install.
- The build needs resvg's toolchain; it is pure Rust and builds where sketchy builds.