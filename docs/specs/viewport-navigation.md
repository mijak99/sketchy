---
capability: Viewport navigation
code: NAV
---
# Viewport navigation

Purpose: the user sees the model in a 3D viewport and moves the camera around it with SketchUp's mouse gestures, keys and Camera menu commands, without leaving the tool they are using.

The point under the cursor is the point that pan, zoom and recentre pivot on (NAV-016).

## Requirements

### NAV-001: Axes, horizon and ground
Status: approved
The viewport SHALL show the red, green and blue drawing axes ([axes.md](axes.md)), in a new document X, Y and Z through the model origin, solid on their positive side and dotted on their negative side, over a sky above the horizon and a ground below it.

### NAV-002: Orbit
Status: approved
Dragging with the middle button SHALL orbit the camera about its target, the target staying in place on screen. Orbiting SHALL be gravity-weighted: the camera never rolls, so vertical edges stay vertical on screen, and it never tips past looking straight down or straight up.

#### Scenario: Dragging right turns the model with the mouse
- GIVEN the Front view
- WHEN the user middle-drags to the right
- THEN the camera moves around the target towards the left, so the model turns to the right

### NAV-003: Pan
Status: approved
Dragging with the middle button while Shift is held SHALL pan the camera without turning it; the point under the cursor when the drag starts SHALL stay under the cursor.

### NAV-004: Zoom towards the cursor
Status: approved
Scrolling SHALL zoom towards the point under the cursor, which SHALL stay under the cursor; scrolling forward zooms in and backward zooms out.

### NAV-005: Recentre
Status: approved
Double-clicking the middle button SHALL pan the view so that the point clicked is at the centre of the viewport and becomes the orbit target, without turning the camera.

### NAV-006: Navigation tools
Status: approved
The keys O, H and Z SHALL activate the Orbit, Pan and Zoom tools, and Space the Select tool. With Orbit, dragging orbits, with Shift held it pans, and with Alt held it orbits without gravity, so the camera can roll. With Pan, dragging pans. With Zoom, dragging up zooms in and down zooms out towards the point where the drag started, and with Shift held dragging changes the field of view.

### NAV-007: Navigation keeps the active tool
Status: approved
Middle-button navigation and scrolling SHALL leave the active tool active.

### NAV-008: Zoom Extents
Status: approved
Zoom Extents (Shift+Z) SHALL fit the model's extents in the viewport without changing the view direction. An empty model's extents are a sphere of 2500 mm radius about the origin.

### NAV-009: Standard views
Status: approved
The Camera menu's standard views SHALL turn the camera about its target, keeping its distance, to look along these directions, with the given direction up on screen:

| View | Looks along | Up |
|---|---|---|
| Top | −Z | +Y |
| Bottom | +Z | −Y |
| Front | +Y | +Z |
| Back | −Y | +Z |
| Left | +X | +Z |
| Right | −X | +Z |
| Iso | (−1, +1, −1) | towards +Z |

### NAV-010: Perspective and parallel projection
Status: approved
The Camera menu SHALL switch between perspective and parallel projection; the switch SHALL keep the size on screen of objects at the camera target.

### NAV-011: Field of view
Status: approved
The vertical field of view SHALL default to 35° and stay within 1° to 120°. While the Zoom tool is active, the Measurements box SHALL show it, labelled Field of View.

### NAV-012: Zoom Window
Status: approved
With the Zoom Window tool, dragging a rectangle SHALL zoom so that the rectangle's contents fill the viewport, centred.

### NAV-013: Previous view
Status: approved
Camera > Previous SHALL return the camera to where it was before the last navigation, and repeating it SHALL step further back.

### NAV-014: Default view
Status: approved
A new document SHALL open in perspective, looking along the Iso direction, framing the empty model's extents.

### NAV-015: Model geometry
Status: approved
The viewport SHALL draw the model's faces, front faces in a light colour and back faces in blue-grey, and its edges as black lines in front of the faces they bound.

### NAV-016: Point under the cursor
Status: approved
The point under the cursor SHALL be the point of the nearest face the cursor's ray hits; without one, the point of an edge within 10 pixels of the cursor; without one, the ground plane where the ray meets it within 20 target distances, else the ray's point at the target's depth.
