# Release notes

## 0.2.0 · Change porting, approximate search and three-way comparison

- **Tools → Port changes** finds the changes between two versions in a third file, even at other addresses, then applies them one at a time.
- **Tools → Compare three documents** compares three versions at the same addresses, with their similarity rates and common blocks.
- **Ctrl+F** offers a **Similarity** threshold to find close sequences and rank them by score.

## 0.1.1 · English interface and manual

- The interface, messages, command help and built-in manual are now translated into English. Choose **English** in **Window → Window settings…**, or start HexaForge with `--language en`. French remains the default language.
- Commands that run without a window follow the saved language or the `--language` option.
- HexaForge is released under the GPL v3 license.

## 0.1.0 · First public release

This first release brings together binary file editing, structure analysis and project preparation. The built-in manual details the limits of each tool.

### Resume your work

- The new **Tools** menu groups analysis, comparison, templates, calculations and extensions. **View** is limited to views, the grid and the layout. Separators structure the menus.
- **Appearance** offers eleven themes, including four light ones and a neutral gray. The profile’s `themes` folder accepts other themes, one JSON file per theme. The magnifying glass in the toolbar also closes the search. Check boxes and sliders stay visible in all themes. A slider and buttons at the bottom right change the interface scale live.
- The editor’s right-click menu includes the commands for editing, copying by format and selecting, with icons and separators. A menu you have already customized is not changed. The menu bar shows the same icons.
- Text files open directly in text mode, unless the option is unchecked in **Files and templates → Opening**. Highlighting follows the rules of each language, including those of Markdown, HTML, CSS and YAML.
- Visual wrapping in text mode breaks lines between words.
- Thirty-three free Tree-sitter grammars are built in. They color code according to its structure, with no folder to choose, and let you fold its blocks.
- **Reset everything…**, in the general settings, returns HexaForge to a fresh state at the next startup and archives the old profile.
- Set the width of the mini-map and of the hexadecimal and ASCII columns by dragging the line that separates them.
- The inspector shows all interpretations in a single list, with a color preview. The grid selection is surrounded by a frame.
- **Tools → General settings…** (**Ctrl+Alt+G**) gathers in one window the settings that were previously spread across several dialogs.
- Saving now checks the contents of the temporary file before replacing the original. You can cancel during the read-back without losing your changes.
- The first startup presents the possible network exchanges and lets you keep the profile offline. The support section prepares a report for you to review and copy.
- The catalog prepares a local package from a chosen resource. You can check the entry and the attached file before exporting them.
- Tracking of stable versions and prereleases is optional. The notes from the last check stay available offline.

- Safe mode uses temporary preferences and turns off the automatic rerun of templates. The reset commands archive the settings concerned.
- The detailed version, the grammar check and the interface tests are available without a display. An option sets the minimum level of the window’s log.
- The detachable preview prepares a PDF of the document or the selection. On Linux, it also lets you choose a CUPS queue and send the requested pages to it.
- Simple mode shows the essential commands with their names. The **Guided tour**, offered on the home screen, opens the real tools on examples and explains each one.
- **Command source** offers a fixed-size example and flags external writes that cannot be undone. The guide describes two trials, on a 512-byte image and on a 16-byte in-memory array.
- **File → Source → GDB register monitor…** reads the registers of a paused development target on a local server. The view flags modified bytes. A frozen copy can still be viewed after disconnection.
- **File → Test process memory…** opens an `.hfproc` capture or, on Linux, memory voluntarily published by a process, by PID or by name with `--process`. Filters delimit the readable ranges to export with or without their addresses. Seven 010 functions also let you consult the map from a template or a script.
- At launch, you can create an empty tab, choose the language and scale, open a template or view a file’s information sheet in full screen.
- Help brings together the libraries, the grammars used, the resource folders, the contributors and the revisions available offline.
- The external programs window shows the resolved arguments before a manual launch. Each line forms one argument.
- On Linux, `--wayland` and `--x11` let you choose the window system. The diagnostic log shows the choice actually used. The launcher installed by `tools/installer-bureau.py` accepts several files.
- The commands without an interface evaluate expressions and compute hashes, show the bytes of a range, identify a format, decode a symbol and convert data to and from hexadecimal or Base64.
- The `--portable` mode places the profile next to the executable and finds recent documents that were moved with it.
- The home screen opens recent files and projects and offers offline tutorials.
- Projects save selections and analysis views. The explorer flags the files to relocate.
- The explorer’s sections and sort orders are adjustable. Manual mode lets you reorder sources by dragging. The XML definition editor checks changes before applying them or copying them in `.1pj` format.
- Migration of old ImHex projects creates a self-contained folder, applies the patches to the chosen copies and lists the items not carried over in a report.
- An analysis can stay in the project without its file, then be reused on another source or a local copy.
- The file manager lets you create, move and copy files or folders. The local trash stays available after you reopen the project.
- The self-contained export gathers the sources and the files of the synchronized folders with a project that uses relative paths. A filterable list lets you check the contents before copying.
- Toolbars start in icon mode. They can be customized, like the menus and shortcuts.
- **Appearance → Editor** offers a preview of the insert and overwrite cursors, two independent line spacings and text composition on Linux. The search and navigation bars can be placed at the bottom and hide after an adjustable delay.
- **Tools → General settings → Folders and services** sets the starting, include and resource folders. Preferences can be transferred as JSON, or reset by group or entirely.
- Online services start offline. A direct connection, a manual proxy or the environment variables can be tested on demand.
- The **HTTP and TCP requests** window lets you examine an HTTP response or exchange bytes between a client and a local TCP server. The source can be a copy of the selection or of the document.
- Tools such as **Decoded selection** and dialogs open by default in their own windows, which move freely between screens. **Window → Detached panels** also moves docked panels, including the inspector.
- The window settings offer an English interface with fallback to French, a random title per session, access to the palette and options for tabs and menu highlighting.
- The diagnostic log filters events by severity and by text. It shows the process’s CPU and memory use on Windows and Linux.

### Sort and read text

- The text editor inserts a date, a time or a color with a preview and a format of your choice. The insertion preserves the encoding and is undone in one step.
- The text view frames the occurrences of the selection and matches case and whole words on request.
- Formatting shows a colored preview for nine languages, keeps preferences per language and can reapply the last profile to another selection.
- Stable sorting of binary records, lines or CSV fields shows the keys and their address before it is applied.
- The text view offers 38 encodings. The grid accepts custom character tables imported or exported in CSV format.
- Template-based highlighting accepts the word, comment and string rules of `HighlightLineRealtime`. An example for measurement logs is built in.
- The syntax selector offers 47 grammars. The **Tree** panel lets you turn on trusted local Tree-sitter libraries and explore sections.

### Examine a file

- 010 and Pattern templates compute floating-point measurements. The vector examples read two values and show their length in the console.
- The Disassembly window links instructions to the selection in the grid. It covers 23 families and exports the decoded ranges as assembly.

- A matching template can be suggested on opening. You can postpone or ignore the suggestion. If there are local changes, the three-column comparison lets you resolve conflicts before an update.

- The detachable catalog offers the built-in examples, local packages and browsing of 010 Editor versions. It verifies hashes, groups updates and lets you restore the previous version.
- `.hflist` lists group the templates and scripts of a filter, with or without the files. The import preview distinguishes duplicate entries from files to keep or replace.
- The catalog can rebuild the list of local resources and keep a verified copy of a file or an HTTPS source. The daily check is turned on separately and leaves installations up to you.

- In Pattern Language templates, the Json, Bson, Cbor, Msgpack, Ubjson, Bjdata and EncodedString types link decoded values to the grid. Templates can query the target’s metadata.
- Templates can decompress a field to a computed section with zlib, bzip2, LZMA, Zstandard, LZ4, LZF or PKWARE DCL. A per-call cap limits the volume obtained and the section changes only after complete success.
- The `hexaforge-extensions` library exposes seven versioned Rust interfaces independent of egui. **Tools → Extensions → Rust extensions** lets you try a tool from each category on the active range or generate a new document.
- Pattern Language templates choose a format with `match`, recover from an optional read with `try` and `catch` and pass a list of arguments to the console. Directives set the limits, character decoding and bit order.

- Each tab has a detachable graph with typed ports, annotations, an example and a history independent of the file’s changes.
- Pattern Language templates accept integer or boolean inputs per tab. The graph can reuse their named outputs and update after each run.
- The graph can invert, extract, repeat, assemble, modify and decode buffers once or continuously. Overlays show the results in the grid while preserving the file.
- Graph calculations include statistics, bit operations, comparisons, conditions and loops with an integer accumulator.
- The 64 node types identified have an equivalent. AES decryption uses a key supplied by the user, which is excluded from graph files and their history.
- Graph nodes also show encoded or RGBA images, byte frequency, digrams and layered distribution. A double-click enlarges the view.
- Graphs and reusable nodes are saved in `.hexnode` format. An export option expands subgraphs for ImHex.
- In Structure, fields can show a gauge, a color or a button. A detachable window links the entropy curve to the field’s hexadecimal pages and to the selection in the editor.
- Numeric series offer a line chart, a scatter plot, a per-bit signal and a table of values with their addresses and bytes.
- The multimedia view decodes images and bitmaps from fields, plays PCM excerpts on request and compares timestamp formats.
- The 3D viewer combines vertices, indices, normals, colors, UV coordinates and texture. Clicking a face selects the matching bytes in the editor.
- Coordinates can be viewed offline in decimal degrees or in degrees, minutes and seconds. Address lookup goes through the browser after you confirm the pair to send.
- A file or the active tab can be split into parts of a custom or preset size. Recombining follows the displayed order and preserves existing destinations.
- The converters show the GCD, the LCM and the Bézout coefficients. The division-by-multiplication checker reports an example of an inexact result when the two calculations differ.
- **Ctrl+Shift+K** opens a detachable calculator that brings together integers, the standard, scientific and engineering modes, interactive curves, C-style expressions and float and text conversions.
- **Tools → Converters** also offers independent windows for UNIX permissions, IEEE 754 floats, byte swapping, the ASCII table, colors, regular expression replacement tests and symbol decoding.
- **Ctrl+Alt+K** offers 90 filterable calculations, including SHA-3, BLAKE2, xxHash, Murmur, SipHash and HMAC. Old profiles keep their choices. Keys stay out of profiles.
- **Ctrl+Shift+I → Magic and YARA** applies compiled databases and local rules to the document or the selection. The recognized ranges appear in the grid and in the text view.
- The grid and the text view share one history. Substitutions and block operations are undone in one step.
- Interactive maps show byte pairs and the distribution of values throughout the file, on a sample or the full range.
- The histogram accepts integers and floats, with adjustable bounds and number of bins. The summary links the byte distribution and the entropy extremes to the grid.
- The inspector decodes numbers, dates, text and colors. The frequency, entropy and comparison views let you navigate the results.
- The tab bar associates each file with an open, recent or installed template. The list offers the last choice when file remembering is on.
- **Templates → Settings** lets you choose when to open the output window, how to handle warnings and which tab to show after a manual run.
- **Templates → Environment** defines the inputs of each Pattern Language tab. The console keeps the messages emitted before an error. The debugger distinguishes global and local scopes.
- Templates can query the selection and bookmarks, produce text in the console, issue a warning or report an assertion at the line concerned.
- 010 templates read lines at a given address and can process strings, copy bytes to a local buffer or search for a pattern by regular expression.
- **Templates → Functions…** presents the 392 reference names by group. **F1** shows the limits of the 321 available functions and explains why the other 71 are refused.
- Templates can count bytes, compute a hash and search for typed data. The cursor, the bookmarks and the ten clipboards stay private during the run. Scripts also offer replacement, numeric operations and sorting in a preview you can cancel.
- The **010 Scripts** window runs a subset of `.1sc` scripts on a document or a selection. It shows the arguments, the output, the variables and the return value. Writes to the integer fields of the chosen template go through a preview and a single confirmation.
- **My templates and scripts** organizes the installed sources, saves their shortcuts and manages voluntary launches on opening, at startup or on closing. The log reports source changes. Shortcut entry now waits for the key that follows Ctrl, Shift or Alt on Wayland.
- Binary Template templates can rename, color and position their fields. Write conversions on integers are validated before modification and are undone all at once.
- The 010 preprocessor takes constants and conditional branches into account during analysis and project export. Warnings appear in the template’s console.
- Binary Template templates read UTF-8 and UTF-16 strings, DOS, Unix and Windows dates and GUIDs. `Opcode` fields show each x86 or ARM instruction with its size and address.
- Binary Template templates can check whether a field or function exists, read positions and sizes and pass a structure from the file to a read-only function.
- Binary Template declarations accept several variables per line, parameterized or local structures, references to local integers and default values.
- Binary Template templates read bit fields in both directions, with or without padding. Enumerations and flags accept a width in bits and automatic check boxes are adjustable.
- Pattern Language templates can build sections and organize virtual files. The browser shows their raw bytes and opens excerpts in memory.
- On-demand structures and paged arrays limit the fields loaded. The tree groups repeated declarations and keeps the addresses of each occurrence.
- The **Structure** panel shows the check boxes, RGB and RGBA colors and enumeration flags of `.bt` templates. It takes hidden and protected fields into account.
- The **Variables** table also shows local variables. Its columns and formats are adjustable. The detachable window links fields to the code, addresses and sectors.
- The template debugger lets you step through instructions, set breakpoints and read variables and the call stack. It evaluates integer expressions, tracks up to sixteen expressions per session and keeps the stack if a runtime error occurs. A local repository keeps copies of the templates.
- The BMP, WAV and ZIP structures are built in. Template files accept a declarative subset documented in the **Binary templates** tab.

### Before you start

The local recovery log may contain bytes in plain text. Check the file preferences before handling confidential documents. A backup copy can be turned on separately.
