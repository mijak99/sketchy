---
capability: Document files
code: FILE
---
# Document files

Purpose: the user keeps a document in a file, saves it without risking the previous copy, and gets back the work a crash would have lost ([modeler-ux.md](../design/modeler-ux.md), Documents).

A document is the model: every component definition with its name, group flag and mesh (vertices, edges with their hidden and soft flags and curve records, faces with their loops), the instances each places with their transforms and tags, the section planes placed in it, and the guides placed in it ([guides.md](guides.md)); the tags, the scenes, the active section plane ([tags-scenes-sections.md](tags-scenes-sections.md)), and the drawing axes ([axes.md](axes.md)). Its file is a sketchy document, `<name>.sketchy`, which also keeps the camera it was saved with.

## Requirements

### FILE-001: File commands
Status: approved
The File menu SHALL hold New (Ctrl+N), Open... (Ctrl+O), Save (Ctrl+S), Save As... (Ctrl+Shift+S), Import... ([gltf-import.md](gltf-import.md)) and Exit, and the shortcuts SHALL run the same commands (Command instead of Ctrl on macOS). New SHALL replace the document with an empty one. Open... SHALL show the system's file dialog for sketchy documents and open the file picked. Save SHALL write the document to its file, and act as Save As... for a document that has none. Save As... SHALL show the system's save dialog, add `.sketchy` to a name without an extension, and make the file written the document's file. Cancelling a dialog SHALL change nothing.

### FILE-002: Title bar
Status: approved
The window's title SHALL be the document's file name, or `Untitled` for a document never saved, followed by ` - sketchy`, with `*` after the name while the document has changes not saved. Opening a file SHALL show its name in the title at once.

### FILE-003: Unsaved changes
Status: approved
New, Open... and Exit, and closing the window, SHALL ask `Save changes to "<name>"?` with Save, Don't Save and Cancel when the document has changes not saved. Save SHALL save as Save does and go on only once the file is written; Don't Save SHALL go on without saving; Cancel, or cancelling Save's dialog, SHALL keep the document open and unchanged.

#### Scenario: Discarding changes
- GIVEN a document with a line drawn since it was saved
- WHEN the user presses Ctrl+N and answers Don't Save
- THEN the document is empty and its title is `Untitled - sketchy`

### FILE-004: Format
Status: approved
A document file SHALL start with the 8 bytes `SKETCHY\0` and the format version as a 4-byte little-endian integer, followed by the document ([ADR 0005](../adr/0005-postcard-document-format.md)). Opening a file without that header, of a format version newer than this build reads, or whose document is truncated, has bytes after it, or refers to definitions, vertices, edges, faces, curves or tags that are not there, or places a definition inside itself, SHALL fail with a message naming the file and the reason; a newer version's message SHALL name both versions and ask for a newer sketchy. A file that fails to open SHALL leave the current document open and unchanged.

### FILE-005: Round trip
Status: approved
Opening a saved document SHALL give a model equal to the one saved: the same definitions in the same order with their names, group flags and meshes, the same edges with their hidden and soft flags and curve records, the same faces and loops, the same instances with their transforms and tags, and the same section planes, guides, tags, scenes, active section plane and drawing axes, bit for bit.

### FILE-006: Atomic save
Status: approved
Saving SHALL write the whole file to a temporary file beside it, flush it to disk, and only then rename it over the file. A save that fails SHALL leave the previous file as it was, remove the temporary file, keep the document's changes unsaved, and show a message naming the file and the reason.

### FILE-007: Background reading and writing
Status: approved
Save and autosave SHALL write on another thread, so the viewport keeps responding; when a save finishes the status bar SHALL show `Saved` and the local time. Opening SHALL read on another thread, with a progress bar and the file's name in the status bar, and the model SHALL appear when read. A command that needs a file being read or written SHALL wait for it to finish first.

### FILE-008: Autosave
Status: approved
While a document that has a file has changes neither saved nor autosaved, sketchy SHALL write them every 5 minutes to a recovery copy beside the file, `AutoSave_<file name>`, in the same format and as atomically. A document never saved SHALL have no recovery copy. A save of the document, or closing it with nothing unsaved or with Don't Save, SHALL delete its recovery copy. An autosave that fails SHALL say why in the status bar and leave the document as it was.

### FILE-009: Recovery
Status: approved
Opening a document whose recovery copy is beside it, as only a crash leaves one, SHALL ask whether to open the recovery copy, naming the time it was written, with Open Recovery Copy and Open Saved File. Open Recovery Copy SHALL open the copy as the document, with the document's file and name and its changes unsaved; Open Saved File SHALL open the file. Either way the recovery copy SHALL stay until the document is saved or closed as FILE-008 says.

#### Scenario: Recovering after a crash
- GIVEN a document whose recovery copy holds a line its file does not
- WHEN the user opens the document and answers Open Recovery Copy
- THEN the model holds the line, the title shows the document's name with `*`, and saving deletes the recovery copy
