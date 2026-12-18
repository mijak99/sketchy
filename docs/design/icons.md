# Icons

The toolbar's icons: one original SVG per tool in `assets/icons/`, sketchy's own artwork in the spirit of SketchUp's Large Tool Set ([ADR 0003](../adr/0003-sketchup-interaction-conventions.md)). The app rasterizes them at build time and shows each in its toolbar button ([ADR 0008](../adr/0008-icons-rasterized-at-build-time-revised.md)). Menus and tray stay text-only, as in SketchUp.

## Style guide

Every icon follows the same rules, so the set reads as one hand's work:

- Canvas: 32 x 32, the glyph centred inside a 2 pt margin.
- Line art: round caps and joins by default; butt caps where a stroke ends on a measured point or edge (Dimensions, Eraser, Protractor, Tape Measure, both arcs, Section Plane) and mitre joins on rectangles and boxes (Rectangle, Rotated Rectangle, Scale). Outlines and shapes take 2 pt; a single stroke that carries the whole idea of the tool — a line, an arrow, a letter, a lens ring, corner brackets, a plus — takes 2.5 pt; fine marks drawn over a fill or beside a shape (drips, degree ticks, chords, grips, extension lines, centre points, eraser dividers) take 1.5 pt.
- Fills: flat only. No gradients, shadows, or outlines inside shapes.
- Colours: a light outline `#d8d8d8` on every glyph, since the UI is dark, and one accent that says what the tool does. Marks drawn on a light or coloured fill stay dark `#2b2b2b`:
  - `#e06000` orange for motion and action (Push/Pull, Rotate, Offset, Orbit's ring);
  - the axis colours `#d91a1a`, `#1a991a`, `#1a1ad9` where an icon draws axes (Axes); Scale's grips are green `#1a991a` and orange `#e06000`;
  - a green plus `#1a991a` on Make Component; pink `#f2a3b3` on the Eraser; yellow `#ffd23f` on the Tape Measure; blue `#2b6de0` for the Paint Bucket's drip;
  - light fills: `#cfe3ff` for a face, `#e8e8e8` and `#d0d0d0` for the sides of a solid, `#ffffff` for a cursor or lens.
- One idea per icon: the glyph shows what the tool acts on, not a scene.
- Legibility: the icon reads at 20 pt in the toolbar at 1x and 2x. Check the rasterized images, not the SVG alone.

## The set

| Tool | File | Glyph |
|---|---|---|
| Select | `select.svg` | Cursor arrow |
| Lasso | `lasso.svg` | Rope loop with a tail |
| Paint Bucket | `paint-bucket.svg` | Tilted bucket, handle, blue drip |
| Eraser | `eraser.svg` | Pink eraser block |
| Make Component | `make-component.svg` | Solid with a green plus |
| Line | `line.svg` | Line segment with endpoint dots |
| Rectangle | `rectangle.svg` | Rectangle |
| Rotated Rectangle | `rotated-rectangle.svg` | Tilted rectangle |
| Circle | `circle.svg` | Circle with a centre point |
| Polygon | `polygon.svg` | Hexagon |
| Arc | `arc.svg` | Arc with its centre point |
| 2 Point Arc | `two-point-arc.svg` | Arc between two points, chord dashed |
| Move | `move.svg` | Four-way arrows |
| Push/Pull | `push-pull.svg` | Face with an orange arrow out of it |
| Rotate | `rotate.svg` | Orange circular arrow about a centre |
| Follow Me | `follow-me.svg` | Curved path with an arrowhead |
| Scale | `scale.svg` | Box with corner grips |
| Offset | `offset.svg` | Two overlapping loops, the lower-right one dashed orange |
| Tape Measure | `tape-measure.svg` | Yellow tape with a hook |
| Dimensions | `dimensions.svg` | Dimension line with extension lines |
| Protractor | `protractor.svg` | Half circle with degree ticks |
| Text | `text.svg` | Letter A |
| Axes | `axes.svg` | Three axis arrows from one point |
| Orbit | `orbit.svg` | Sphere with an orange ring |
| Pan | `pan.svg` | Open hand |
| Zoom | `zoom.svg` | Lens with an orange plus |
| Zoom Window | `zoom-window.svg` | Lens over a dashed rectangle |
| Zoom Extents | `zoom-extents.svg` | Corner brackets around a face |
| Previous | `previous.svg` | Circular arrow back |
| Section Plane | `section-plane.svg` | Plane cutting a solid, orange arrow |