# 0003. SketchUp's interaction conventions
Status: Accepted
Date: 2026-12-17

## Context

The only user has SketchUp skills that should carry over without thought: the same key starts the same tool, the same modifier does the same thing, and the inference colours mean the same.

## Decision

- sketchy follows SketchUp's interaction: its tool set and default shortcuts, modifier keys, typed values in the Measurements box, inference kinds with their colours and tooltip names, mouse navigation, selection rules, edit contexts for groups and components, and the names of menus and panels.
- Icons, theme, name and artwork are sketchy's own; it does not copy SketchUp's look or ship its assets.
- Where SketchUp has several versions of a behaviour, sketchy follows the 2026 desktop release and its quick reference cards.

## Alternatives

- **An interaction design of its own**: no reason to make the user relearn a workflow they already know.
- **Copying SketchUp's look as well**: not needed for skills to transfer, and its assets are not ours.

## Consequences

- The UX doc is a reference for SketchUp's behaviour; a SketchUp habit that sketchy breaks is a bug.
- Shortcuts are remappable, so a user's own SketchUp shortcut changes can be copied over.
