# 0008. Toolbar icons are SVGs rasterized at build time, revised
Status: Proposed
Date: 2026-12-18
Supersedes: 0007

## Context

This revises [ADR 0007](0007-icons-rasterized-at-build-time.md) after review: fewer build dependencies, a sharper choice of raster at fractional scales, and wording that matches ADR 0003.

The toolbar shows a short code on each button (modeler-ux.md); SketchUp's Large Tool Set shows an icon per tool, and the user wants icons in that spirit. ADR 0003 makes the artwork sketchy's own, so the icons are drawn fresh, following the style guide in [icons.md](../design/icons.md); they take the idea, not SketchUp's look or assets. egui 0.38 draws no SVG, and the app keeps its runtime dependencies to a minimum (ADR 0001).

## Decision

- One original SVG per tool lives in `assets/icons/`: the source of truth, and the only place an icon is edited.
- The app's `build.rs` rasterizes every SVG to PNG at 1x, 2x and 3x (20, 40 and 60 px) with **resvg**, and the results are embedded into the binary with `include_bytes!`. resvg is the only build-time dependency (default features off: no text, no bitmaps; it re-exports the usvg and tiny-skia it uses, and tiny-skia writes the PNGs). The build fails, naming the file, if an SVG does not parse or renders empty. png was already a runtime dependency (the screenshot output uses it) and decodes the rasters, so the runtime dependencies do not change.
- The app picks the smallest raster at or above the window's scale factor (1x to 3x), so it is downscaled rather than blurred; each texture is decoded and uploaded once per egui context and shows the icon at 20 pt inside its 28 pt button, with the tool's name as its alt text. egui's disabled look greys the icon, the selected tool keeps its highlight, and tooltips keep the tool's name and shortcut.
- Menus and tray stay text-only, as in SketchUp.

## Alternatives

- **An icon font**: one dependency and no build step, but monochrome glyphs cannot carry the colour accents of the style guide, and the glyphs would have to be drawn anyway.
- **Drawing icons in egui code**: no assets, but thirty hand-drawn glyph functions, no designer-editable source, and the same work at lower quality.
- **Rasterizing at runtime**: the same resvg in the runtime dependencies, paid at every start; build time pays it once.

## Consequences

- Changing an icon is an SVG edit and a rebuild.
- Icons ship inside the binary; there are no loose asset files to install.
- The build needs resvg's toolchain; it is pure Rust and builds where sketchy builds.