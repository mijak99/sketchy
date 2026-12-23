---
capability: Search
code: SRCH
---
# Search

Purpose: the user finds a tool or command by name and runs it with Enter ([modeler-ux.md](../design/modeler-ux.md), Commands table).

Search is a small box opened with Shift+S. It lists matching tools and commands as the user types, and runs the highlighted one with Enter.

## Requirements

### SRCH-001: Opening and closing
Status: approved
Shift+S SHALL open the search box with the cursor in it and the text empty; pressing Shift+S again SHALL close it. Esc SHALL close the box and change nothing.

### SRCH-002: Matching
Status: approved
The box SHALL list every toolbar tool whose action exists, then the commands New, Open..., Save, Save As..., Import..., Undo, Redo, Select All, Select None, Delete and Delete Guides, in that order; a tool not built yet SHALL not be listed. A query SHALL match a name case-insensitively when the query appears in the name; names starting with the query SHALL come first, then the rest in list order, at most 8 rows. An empty query SHALL list nothing, and a query matching nothing SHALL show one disabled row "No match".

#### Scenario: Typing a prefix
- GIVEN the search box is open
- WHEN the user types "pu"
- THEN Push/Pull is listed first

### SRCH-003: Running
Status: approved
Up and Down SHALL move the highlight, starting with the first row. Enter or a click SHALL run the highlighted row and close the box; the command then does what its menu item or shortcut does, as one undo step where that one is.

### SRCH-004: Keys stay in the box
Status: approved
While the box is open, letters, digits and arrows SHALL go to the box and SHALL not start tools, lock inferences or start typed values.