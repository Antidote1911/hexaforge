# HexaForge · Technical manual

[Getting started](../../README.md) · [Français](../../README.technical.md) · [Building](#running-hexaforge) · [Terminal options](#terminal-options) · [Validation](#validation)

A native hex editor written in Rust and egui, with a dark grid, tabs, search and an editable inspector. The reference indexes (in French) list the features of [010 Editor](../010-editor.md) and [ImHex](../imhex.md).

## Running HexaForge

Use stable Rust 1.95 or later, Cargo and a C++20 compiler for the [compatibility computations](../../crates/core/native/README.md). The Linux version uses OpenGL, X11 or Wayland. Building the audio player also requires `pkg-config` and the ALSA headers (`alsa-lib` on Arch). Run the commands from the project root.

```sh
cargo run --release --locked
cargo run --release --locked -- fichier.bin archive.zip
```

The compiled binary is in `target/release/hexaforge`. Each file opens in a tab. Without arguments, the home screen appears by default. The first hexadecimal input in an empty session opens the grid directly.

### Terminal options

`hexaforge --help` and `hexaforge --version` work without a display. An unknown or incomplete option returns code 2. The position and length are physical. The base only changes the displayed addresses. Settings apply to the files that follow, until `--reset`. The `--records` option applies only to the next file.

```sh
target/release/hexaforge --read-only --offset 0x40 --length 16 donnees.bin
target/release/hexaforge --base 0x400000 module.bin --reset autre.bin
target/release/hexaforge --single-instance archive.zip
target/release/hexaforge --single-instance -o 0x6B -l 4 archive.zip
target/release/hexaforge --wayland --text examples/formatting/capteurs.cpp
target/release/hexaforge --wayland --line 3:8 --length 7 examples/formatting/capteurs.cpp
target/release/hexaforge --import c examples/formatting/mesure.c -select:3:2 -startaddress:0x1000
target/release/hexaforge --project atelier.hfproj
```

`--text` and `--hex` choose the view at launch. `--line L[:C]` turns on the text view and places the cursor once the text is indexed. Lines and columns start at 1. The column takes tabs and character width into account. Visual wrapping does not create new logical lines. The length is still expressed in bytes. The example above selects `Capteur`. A new `--offset` option replaces the position without changing the view. `--hex` cancels a pending jump to a line.

The 010 variants `-line:4`, `-goto:0x20`, `-select:16:4`, `-select::4`, `-startaddress:0x1000` and `-readonly` apply to the preceding document. Here, `-goto:` expects an absolute physical offset. `-select::4` keeps the requested position. Use `--read-only-all` or `-readonlyall` to lock all the documents named in the command, even on both sides of `--reset`. Other tabs in an existing window are not affected.

- `--project PATH` or `-project:PATH` recognizes `.hfproj` projects, `.hexproj` migrations, `.1pj` and `.1wk` exchange files, and `.hexlyt` layouts.
- `--import FORMAT PATH` decodes a text source of up to 32 MiB in memory with `hex`, `decimal`, `binary`, `utf8`, `base64`, `uu`, `c` or `java`. The result has no save path linked to the original text. `records` goes through the Intel HEX or Motorola S-Record import, with its address map. `--import auto PATH` and `-import:PATH` choose the format from the extension. A `.hex` file goes through the `records` import. For a series of hexadecimal bytes, specify `--import hex`.
- `--process PID|NAME|FILE` or `-process:VALUE` opens a [test memory snapshot](#test-process-memory). On Linux, the PID or name refers to a program that publishes its data. `.hfproc` files can be used on every system. Positions and selections are local to the snapshot.
- `--drive ID` or `-drive:ID` opens a [listed device](#disks-and-volumes) as read-only. Use its name, its system path, `UUID=identifier` or `LABEL=label`. On Windows, a letter refers to a volume and a number refers to the matching physical disk. An ambiguous identifier, a missing device or insufficient permissions stop the opening.

On Unix, each launch with `--single-instance` sends the absolute paths and positions to the window of this mode, if there is one. The local channel is in a private folder of the user account. Without this option, or with `--new-instance`, the application starts separately. The `--` separator lets you open a name that starts with a dash.

### Safe mode and reset

To check that windows open with fresh settings on Wayland, run the following command. Select the bytes with **Ctrl+A**, then open *Decoded selection* with **Ctrl+Shift+T**.

```sh
target/release/hexaforge --safe-mode --wayland examples/formatting/capteurs.cpp
```

**Safe mode.** `--safe-mode` starts a new window with temporary preferences. The saved session and the configured programs are not loaded. Automatic template execution is disabled. Manual execution, document editing and recovery logs remain available. The temporary preferences disappear when the window closes normally.

**Warnings.** `--no-warnings` hides the startup notices recorded in the log and the informational `#warning` directives of templates. Warnings treated as errors, read or execution errors and permission requests remain active. These two launch options are used without `--single-instance` or `--file-info`.

**No display.** `--no-ui` or `--headless` before a terminal command prevents any window from opening. For example, `hexaforge --no-ui --file-info capture.bin` shows the path, size and type of the file in the terminal. An action that needs the editor returns code 2.

**Permanent reset.** Close the windows that use the profile before you reset it. Each command below archives the files concerned in a new `avant-reinitialisation-…` subfolder of the profile, shows its path, then exits. The next start uses the default values. To restore a setting, copy its file back from this archive while the editor is closed.

- `hexaforge --reset-layout` archives only the workspaces and their layout in `workspaces.json`.
- `hexaforge --reset-settings` archives the preference groups, custom character tables, calculation profiles, last used folders and the saved session. Documents, bookmarks, breakpoints, favorites, installed templates and recovery logs stay in place.
- `hexaforge --reset-all` archives the whole profile: preferences, bookmarks, breakpoints, favorites, permissions, extensions, themes and installed templates. The same choice is in **Tools → General settings → Folders and services → Transfer and reset → Reset everything…**. It applies at the next start and can be canceled until then. Documents and recovery logs stay in place.
- Add `--portable` to target the profile located next to the executable. The `--reset` command alone keeps its role of resetting the opening options for the files that follow.

### Diagnostics for the installed version

```sh
target/release/hexaforge --version-long
target/release/hexaforge --ui-test
target/release/hexaforge --list-extensions /chemin/vers/tree-sitter
target/release/hexaforge --validate-extension /chemin/vers/tree-sitter cpp
target/release/hexaforge --inspect-native examples/models/prototypes.bt
target/release/hexaforge --wayland --log-level info examples/formatting/capteurs.cpp
```

**Version and tests.** `--version-long` or `--version --long` shows the architecture, system, build mode, latest documented revision and accepted Tree-sitter interface versions. `--ui-test` runs, without a display, the shortcuts of the text view, the selection and the closing of a secondary egui window. The temporary profile is deleted at the end. To test real movement across three virtual Wayland outputs, run `tools/test-fenetres-packarch.sh` with PackArch available.

**010 prototypes.** `--inspect-native SOURCE` produces a JSON report of the [`#link` declarations and their platform constraints](../010-editor.md#fonctions-natives) for a standalone `.bt` or `.1sc` file. This inspection does not run any statement from the source and does not look for any library.

**Extensions.** The grammar folder is chosen for the session, so specify its path. `--list-extensions` lists the libraries that match known names without loading them. The columns give the key, language and path. **Only use a trusted grammar with `--validate-extension`**. Validation loads native code in a child process and checks that Tree-sitter accepts its interface and can start a parse. The child process keeps the permissions of the user account. Any notices about highlighting rules are shown separately.

**Log.** `--log-level` sets the minimum level recorded by the new editing window. The values are `debug` (default), `info`, `warning` and `error`. The log filters then apply to the entries that were kept. This setting is incompatible with `--single-instance` and `--file-info`.

### Command-line templates and save files

```sh
target/release/hexaforge --pl run examples/models/mesures-json.hexpat examples/models/mesures.json
target/release/hexaforge --pl run examples/models/rapport.hexpat examples/catalogue/thermo.hfm --extract export/mesure.txt
target/release/hexaforge --pl format examples/models/sauvegarde.hexpat examples/models/station.sav -f json
target/release/hexaforge --pl info -P examples/models -I examples/models
target/release/hexaforge --pl docs examples/models/sauvegarde.hexpat
target/release/hexaforge --wayland --save-editor file examples/models/sauvegarde.hexpat --save-file examples/models/station.sav
```

The [four terminal commands](templates.md#pattern-language-without-a-window) work without a display. The last line opens the [save file editor](templates.md#save-editor) on Wayland. Try setting **Niveau** to 12, click **Apply**, then use **Save as…** with a new name to keep the example intact.

### Batch processing

The `--batch` command chains the steps without a display, without a profile and without running the opening rules. This example swaps two measurements in memory, checks the four expected bytes, then creates a copy.

```sh
D=$(mktemp -d)
printf '\011\000\005\000' > "$D/attendu.bin"
target/release/hexaforge --batch examples/scripts/paire.bin \
  --template examples/models/paire.bt \
  --script examples/scripts/permuter.1sc --arg station \
  --compare "$D/attendu.bin" --require-equal \
  --save-as "$D/resultat.bin" --close --exit-no-errors
```

- Give a path or `--open PATH` to make a file active, `--read-only PATH` to lock it, or `--new` to create an empty document. `--use 1` makes the first document that is still open active again. The number changes if you close an earlier document.
- After opening, `--text` turns on the line functions of 010 templates and scripts for this document. The encoding is detected at each run from the data in memory. `--hex` restores the initial hexadecimal mode. The [example on a C++ file](templates.md#lines-and-columns-in-text-view) finds the name of the structure from its line and column.
- `--template` runs a standalone `.bt`, `.pat` or `.hexpat` template. `--script` runs a 010 script on the version in memory. Each `--arg TEXT` follows the 010 template or script it belongs to. `RunTemplate` only has access to the last `.bt` template run on this document, or to the file given by `--with-template PATH` after the script. External includes, native calls and cross-tab writes with `FPrintf` are disabled in batches.
- `--replace BEFORE AFTER` replaces exact UTF-8 occurrences, from left to right and without overlap. `--replace-hex 0D0A 0A` converts CRLF line endings to LF. An empty replacement value deletes the occurrences. Place `--all-files` right after the replacement to apply it to the open documents.
- `--compare PATH` compares the active document with the file on disk, even if both paths are identical. `--compare-files A B` uses the in-memory versions of the open documents. The report gives the number of differences and the first sixteen ranges. `--require-equal` stops the batch with an error if there is a difference. After an edit, run the comparison again.
- `--save` saves in place, `--save-as PATH` creates a separate file and `--save-all` processes the modified documents in the order they were opened. The destinations of the group are checked before the first write. Each replacement is atomic at the level of one file. Completed saves are kept if another one fails.
- `--close` refuses unsaved changes. `--discard` closes and abandons them. `--exit-if` accepts `equal` or `different` after a comparison, `zero` or `nonzero` after a script, and `changed` or `unchanged` for the active document. A condition that is met ends the batch immediately with success and abandons the changes still in memory.
- An error, a negative script return value or an implicit end with pending changes gives code 2. The batch stops at the first error. `--exit` and `--exit-no-errors` therefore both give code 0 when they are reached, and abandon pending changes. A script can return a positive value, which is shown in the batch log.

In `--batch` only, the 010 variants `-template:fichier.bt:(arg1,arg2)`, `-script:fichier.1sc:(arg1,arg2)`, `-replace:before:after`, `-compare:A::B`, `-save`, `-save:copy`, `-saveall`, `-close`, `-exit` and `-exitnoerrors` are also recognized. Protect these arguments from shell interpretation with single quotes. The 010 replacement ignores ASCII case by default. It accepts `,h` for bytes, `\m` to match case, `\w` for whole words, `\p` to pad with zeros, `\a` for all files, `\*` for any byte represented by `?`, and `\:` for a literal colon. The comparison options accepted after a second `::` are `\b`, `\i`, `\xN`, `\nN`, `\qN`, `\saN`, `\sbN`, `\zaN` and `\zbN`. See also `--batch --help`.

The `--list-directory FOLDER` option provides the first-level names to the `--template` or `--script` command that precedes it. The [inventory script](../../examples/scripts/inventaire.1sc) shows the C and C++ sources without opening the files. The [virtual folder](templates.md#virtual-folder-for-010-templates) disappears at the end of this call.

```sh
target/release/hexaforge --batch --script examples/scripts/inventaire.1sc \
  --list-directory examples/formatting --arg "*.c;*.cpp" --exit
```

### Documents and templates at startup

```sh
target/release/hexaforge --new --language fr --scaling 125%
target/release/hexaforge donnees.bin --pattern 'u8 premier @ 0;'
target/release/hexaforge donnees.bin --pattern-file examples/models/mesures.hexpat
target/release/hexaforge --wayland --file-info examples/formatting/capteurs.cpp
```

Each `--new` reserves an empty tab, even before a file path. To link a template to a document, place the document before `--pattern`. The editor opens the code and waits for a request to run it. A file that is already open keeps its changes. A template given as text becomes a draft to save.

`--pattern` recognizes existing files and names ending in `.hexpat`, `.pat` or `.bt`. Use `--pattern-text` to force Pattern Language text and `--pattern-file` to require a file. The limit is 1 MiB. On Unix, the message sent to an existing instance must fit in 64 KiB, including paths and text.

`--language fr` or `--language en` chooses the language of the window. `--scaling` accepts a factor between `0.75` and `2` or a percentage between `75%` and `200%`, in addition to the display scale. Launching alone does not change the saved preferences. These two options and `--file-info` require a new instance.

`--file-info` opens a single file as read-only, without adding a document to the recent files. The information page shows the size, MIME type, signatures and compatible templates, then the first 256 bytes. Identification covers at most the first 256 KiB, and local rules can read their own positions. No template is run. **F11** switches between windowed and full screen. **Esc** closes the page.

### Tools without an interface

Use only one command per launch, in first position. It runs without a display and without loading a profile. File operations open the source as read-only. Errors are written to standard error and return code 2.

```sh
target/release/hexaforge --calc "(1 KiB - 0x10) / 4"
target/release/hexaforge --hexdump examples/formatting/capteurs.cpp 0x10 32
target/release/hexaforge --identify examples/formatting/capteurs.cpp
target/release/hexaforge --magic mime examples/formatting/capteurs.cpp
target/release/hexaforge --demangle "_ZN7atelier5totalEii"
target/release/hexaforge --hash-list
target/release/hexaforge --hash sha256 examples/formatting/capteurs.cpp
target/release/hexaforge --encode hex "été"
printf 'abc' | target/release/hexaforge --encode base64 -
target/release/hexaforge --decode base64 "YWJj"
```

`--calc` uses the [calculator](#palette-and-calculator) without an active document. `--hexdump` takes the physical offset and the number of bytes. The range must fit in the file. `--identify` shows the description and MIME type detected in the first 256 KiB. `--magic desc` or `--magic mime` limits the answer to one field. The built-in signatures remain available if `file` is missing. `--demangle` uses the [symbol decoder](#converters).

`--hash-list` lists the fixed profiles that need no key. `--hash` reads the whole file and prints only the result. Seeded algorithms use zero. Names accept several spellings, such as `SHA-256` and `sha256`. The size limits of methods that keep the whole input still apply.

`--encode` and `--decode` accept `hex` or `base64` and a UTF-8 argument, or `-` to read standard input, up to 32 MiB. Encoding produces one line. Decoding writes the raw bytes, without an added line break. For binary data, redirect the output to a file or another program.

### Wayland and Linux launcher

On PackArch, run `target/release/hexaforge --wayland`. Select some bytes and press **Ctrl+Shift+T** to open [Decoded selection on another screen](#detached-windows). The **Desktop** line in **Window → Diagnostic log** shows the window system in use. Without an option, the choice is automatic. `--x11` forces X11, including through XWayland. The automatic mode and each of the two explicit modes have their own single-instance channel.

To add HexaForge to the menu of the user account, install the `desktop-file-utils` and `shared-mime-info` tools, then run the following commands from the project root.

```sh
cargo build --locked --release -p hexaforge
python3 tools/installer-bureau.py --wayland
```

The launcher also offers the **Open on Wayland** and **Open on X11** actions. It registers HexaForge as a choice for opening binaries, `.hfproj` projects, `.hexlyt` layouts and `.hexpat` templates, without changing the preferred applications. If a step fails, fix the error and run the command again. It keeps identical files, protects customized files that it does not manage, and updates the indexes. For another executable, specify `--binary /chemin/vers/hexaforge`. The launcher uses an absolute path and must be updated after a move.

### Linux x86-64 AppImage

After building in release mode, run `packaging/linux/appimage.sh` from the repository root. The script uses `curl`, `sha256sum`, `strip` and `desktop-file-validate`. It checks the hashes of the downloaded AppImage tools, tests the packaged executable, and writes the AppImage and its `.sha256` file to `target/appimage/`.

Pushing a tag in the format `vMAJOR.MINOR.PATCH` triggers the [Linux AppImage workflow](../../.github/workflows/linux-appimage.yml). The version must match the one in `[workspace.package]` in `Cargo.toml`. GitHub publishes both files after the version, interface and integrity checks.

### Windows Explorer menu

From the folder that contains the Windows executable, run the command you want in PowerShell.

```powershell
.\hexaforge.exe --context-menu status
.\hexaforge.exe --context-menu install
.\hexaforge.exe --context-menu remove
```

**install** adds **Ouvrir avec HexaForge** to the [file context menu](https://learn.microsoft.com/en-us/windows/win32/shell/context) of the current account. **status** shows the state and the command. **remove** removes the entry for this executable. If you move the program, remove the entry before the move, then install it at the new location. The key used is `HKEY_CURRENT_USER\Software\Classes\*\shell\HexaForge.Open`. The program leaves the default associations in place and refuses to change a different or customized entry.

On Linux, after the debug build for `x86_64-pc-windows-gnu`, `python3 tools/test-explorateur.py` checks registration and removal in a temporary Wine profile under Xvfb.

### Portable profile

Run `hexaforge --portable` from a copy placed in a writable folder. The program keeps the settings, the recovery data and, on Unix, the instance channel in `hexaforge-data` next to the executable. The launcher also accepts `--portable` when you install it. Close the application before you move the whole folder.

The internal paths of recent files, of the last template, of the documents and project of the previous session, and of the working, include, resource, backup, cache and dialog folders are saved relative to the folder of the executable. External paths stay absolute. Relative terminal arguments start from the current folder. This mode does not rewrite the paths contained in documents and does not prevent the use of the system's temporary files.

## Home and startup

The home screen lets you open, create or drop files and projects. **Esc** returns to the grid. The *Help* menu takes you back to the home screen from a tab. **F1** opens the manual, which you can read offline, with a chapter filter, [exercises](tutorials.md), the [template documentation](templates.md) and the [release notes](versions.md).

**Guided tour**, on the home screen or in the **Help** menu, presents the application in 36 steps and seven chapters: reading a file, editing it, searching, analyzing, tools and sources, organization. Each step opens the real tool on a small example: two files compared, a program disassembled, a template applied to an image, bytes visualized, a script run. An arrow points to the area and a bubble explains it. **Next** and **Previous** are always available. **Contents** takes you directly to a topic. The suggested trials are optional.

The examples stay in memory and each step starts from fresh examples. During the tour, the tools appear in the main window instead of opening a window on the desktop. **Leave the tour** or **Esc** closes the examples, returns to the previous document and puts the tools and panels back as they were. The local file `guide-progress.json` contains only the choice of simple mode.

**Help → Simple mode** replaces the toolbar with the essential commands and their names. The menus remain available. **Full toolbar** brings back the customized layout.

**Help → Updates** compares the installed version with the project's releases. After you turn on the [online services](#online-services), choose **Check now**. The **Check daily** option allows a check every 24 hours while you use the application. It is off by default, independent of the catalog and suspended offline.

The **Stable** channel leaves out prereleases. **Development** includes them. **Return to stable channel** restores the filter and lets you get back to the latest stable version, even if it is older than the installed prerelease. The links open the chosen release in the browser. HexaForge leaves the installation to you or to your package manager.

The check reads up to 100 releases through the [GitHub releases API](https://docs.github.com/en/rest/releases/releases#list-releases). It sorts semantic version tags such as `v1.2.3` and `1.3.0-beta.2`, and ignores drafts. The last valid response can still be read offline. Remote notes are shown as plain text. **Help → Release notes** keeps the notes supplied with this build.

**Help → Get help** prepares a report offline. Enter the steps, the expected result and the actual result. The preview shows exactly what **Copy report** places on the clipboard. The HexaForge version, the system and the architecture are optional. No document, path or log is attached. The draft stays in memory until you close the help.

After you review it, you can paste the text into a [HexaForge issue](https://github.com/Antidote1911/hexaforge/issues). The [GitHub forum](https://github.com/orgs/community/discussions) answers questions about using GitHub. You can copy the links offline. Online, **Open in browser** sends only the displayed address. Publishing takes place in the browser.

**Help → About** groups five sections that you can read offline.

- **Libraries** filters the packages by name, version and license. The file `docs/licences.tsv` is produced by `python3 tools/licences.py` from the Cargo metadata of the local target and the reference of the embedded C++ sources.
- **Extensions** separates the Tree-sitter grammars detected in the active folder from those used during the session. The name, path and binary interface (ABI) version come from successful parses, including nested languages. The libraries are loaded in temporary processes. Viewing this list does not start any parse.
- **Folders** shows the paths of the configuration, templates, grammars, includes and resources. Each **Copy** button copies the displayed path.
- **Contributors** and **Revisions** show the authors of the repository and up to the last 100 commits. `python3 tools/revisions.py` renews both lists before a build, without collecting email addresses. Changes not committed in Git stay out of this history.

In *Help → Startup*, choose the home screen, session restore, a new document or an empty interface. Paths given at launch take priority. The options for the initial logo, the local news and the return to the home screen after the last file closes are independent.

Session restore is optional. This mode writes the paths and states of named tabs to `previous-session.json` on normal exit, independently of the recent files list. The file is deleted when you leave this mode. Modified bytes and tabs without a path are handled by the recovery log.

## Projects and explorer

**Ctrl+Shift+N** turns the session into a `.hfproj` project. **Ctrl+Shift+O** reopens a project. You can also pass its path as an argument or drop it on the window. The *Project → Open folder as project* menu uses `hexaforge.hfproj` in the chosen folder and creates this file if it is missing. Closing a project keeps the tabs open. Documents without a path and subrange views remain temporary.

**Ctrl+Alt+P** shows the explorer. Its drop-down list groups the open tabs, favorites, projects, recent or annotated files and the browsing of a folder. Sorting by date uses the last modification of the file. Right-click to place a source in a virtual group, add it to the favorites or relocate it. *Add → Synchronized folder* offers `*.bin;*.dat` masks, the inclusion of subfolders and a refresh on demand. Symbolic links are ignored while browsing. The list stops at 20,000 files or 100,000 examined entries.

The project stores in JSON the paths, the active tab, positions and selections, bounds, base, byte order, locking, import and text options, frequency analyses and built-in structures. Results are recalculated when you view them. A linked external template waits for **F5**. Tabs that are already modified keep their data and position. Internal paths are relative by default. *Organize* lets you make them absolute.

The project's automatic save follows changes after 750 ms of inactivity. It contains no bytes from the document. **Ctrl+S** is still needed to write binary changes. If there is a conflict on disk, the explorer lets you try again, save under a new name, or close the project and abandon the metadata changes. Creating a project requires a new name. The limits are 16 MiB per project, 8,192 sources and 128 files reopened at the same time. Paths, group names and aliases are readable in the file.

### Organize the explorer

In **Project → Explorer settings…**, choose the visible sections and the sort order of each one. Recent lists offer **Access** to show the last opened files or projects first. **Date** sorts them by last modification on disk. You can also set the highlighting of headers and modified tabs, the favorite stars and the display of paths. These preferences stay local.

In **Project contents**, select **Manual**, then drag a line above or below another one. The source joins the group of the target line. You can also right-click and use **Move to** to choose an empty group or the root. The project remembers the manual order and the links between sources. These moves leave the files where they are on disk.

### Edit the XML definition

**Project → Edit XML definition…** opens the project definition in `.1pj` format. For a 010 Editor project without pending changes, the text comes from the open file. In other cases, the definition is generated from the current project. Relative paths are resolved from its folder.

**Review** shows the sources that were added, removed or not found. **Apply to project** takes over the list, groups, synchronized folders and recognized options. Removed files stay on disk and their tabs stay open. The views of the kept sources and the detached analyses follow the new organization. When you apply to a native project, its automatic save setting is respected.

**Save a .1pj copy…** writes the reviewed text under a new name, without generating or loading a `.1wk` file. Check the relative paths if you change folders. Unknown XML elements and comments are kept in this text copy. Only recognized data is integrated into the native project.

### Project files

**Project → Manage files…** opens the folder that contains the project. The same command is under **Organize** in the explorer. Double-click to open a file or go into a folder. The columns show the project sources, the open tabs and the synchronized folders. **Add to project** adds the selected file to the explicit sources.

Create an empty file or a folder, rename an entry, or use **Copy** or **Cut**, then **Paste** in the folder you want. You can change the name before pasting. The clipboard of this window is separate from the system clipboard. Close the tabs concerned before a move or a deletion. For a copy, save their changes. A folder copy keeps empty folders and stops if it meets a link, a special file or a protected entry. The limit is 100,000 entries. Moves require the same file system.

**Delete** asks for confirmation and moves the entry to `.hexaforge-corbeille`, next to the project. The files stay on the disk. Synchronized browsing, recursive search and standalone export ignore this folder. **Restore** offers the last deletion of this project, even after you reopen it. If the name has been reused, free it before you try again. Earlier deletions become available again in reverse order. **Remove from project** in the explorer keeps the file in place.

### Reuse an analysis

In the explorer, first open a source so that the project saves its view. Right-clicking its name then offers three actions.

- **Detach and keep analysis** removes the reference to the file from the project. The tabs stay open and the file stays in place. The analysis keeps its name, its group, the position, the selection, the address base, the byte order, markers A and B, the text and analysis options and, if there is one, the reference to the other member of the template and target pair. It contains no bytes from the file.
- **Apply analysis to…** uses this view on another source of the project or on a file chosen on disk. An outside file can first be copied into the project folder. Positions are limited to the size of the target. Results are recalculated on the new bytes. Check the external template before you run it with **F5**.
- **Copy file into project…** adds an independent copy next to the manifest. The name must be free. First save the binary changes and stop live follow. The project also keeps its reference to the original file.

**Project → Detached analyses…** lets you choose an analysis and link it to a target again. Check **Also keep the detached analysis for reuse** to apply it to several files. The target receives the view after it opens successfully. If you cancel, if the file is missing or if changes are pending, the detached analysis stays available. Native projects and standalone copies keep these analyses. The 010 Editor export only includes the linked sources.

### Standalone copy

*Project → Export standalone copy…* lists the project sources and the files matched by the masks of the synchronized folders. Also check the paths outside the project. Hover over a line to see its path in the copy. The filter only changes the displayed list.

Save the current changes and reload the files that have changed on disk. A missing file, an incomplete scan or a change detected during the copy stops the export. The files included by the linked template must already be among the sources or in a synchronized folder. The inventory respects the scan limits per folder and accepts 100,000 distinct files in total.

Choose an **empty folder**, outside the synchronized folders. To move the copy, take `hexaforge.hfproj` and the `sources-…` folder next to it together. Open this new project to find the groups, views, selections and link between the template and its target. The paths in the copy are relative. The current session stays on the originals.

### Migrate a legacy ImHex project

Open a `.hexproj` file or choose **Project → Migrate a legacy ImHex project…**. The preview shows the paths declared by the archive. Relative paths start from the folder of the archive. Check only the files you want to copy from the disk. **Locate…** lets you point to a file that has moved. First save the changes you want to find in the copy.

Choose an **empty folder**. HexaForge creates `hexaforge.hfproj` and a `sources-…` folder, to be moved together. Ordinary files are copied separately for each source. Valid patches are applied to the copies according to the ImHex base address. The original list stays in `patches.json`. The `migration.txt` report lists the sources that were skipped or inaccessible and the patches that were not carried over. **Open migrated project** shows the first available copy. The other files are accessible in the explorer.

Recognized bookmarks, processing graphs, character tables, highlighting rules, information, templates, checksum lists and YARA rules are kept as attachments in their original format, without automatic import of their settings and without execution. Virtual sources, views, Base64 files and symbolic links are listed in the report. The migration accepts an uncompressed tar archive of up to 64 MiB, 8,192 entries and 512 sources. The index and each descriptor are limited to 64 KiB. A patch list that is unreadable, ambiguous or larger than 2 MiB stays available without being applied.

### Exchange with 010 Editor

HexaForge also opens [010 Editor projects and workspaces](https://www.sweetscape.com/010editor/manual/Project.htm) in XML 1.0. A `.1pj` can reference a neighboring `.1wk` with the same name. A standalone workspace opens its files with their cursors, linear selections and locks. Window groups become a single list of tabs. 010 Editor layouts, scroll positions and column selections are not carried over.

*Project → Export to 010 Editor* creates a project alone, a project with its workspace, or a standalone workspace from the open tabs. The two files of a pair require available names. The masks, recursion, virtual folders and path mode follow the project. A workspace uses absolute paths. Imported Intel HEX and Motorola images must be converted to binary for this exchange.

The XML originals stay intact. *Save project as* creates a native copy for the rest of your work. The *Organize* menu sets the paths and automatic saving. In manual mode, explicitly save or close the project before you quit. Cross tests with 010 Editor 17.0.3 confirmed that an eight-byte selection at position 37 is restored.

## Toolbar

By default, the buttons show only their icon. Hover over them to read their name and shortcut. The grid icon sets the number of bytes per row and the groups. Commands that do not fit in the width of the window move to the three-dot menu.

Right-click a toolbar, or use the settings icon on the right or **Tools → General settings → Toolbars and menus** to open the preferences. **New** creates a toolbar without commands and **Duplicate** copies those of the current toolbar. Name each toolbar and choose its position, its icon size and whether to show labels. Filter the commands, check the buttons and move them with the handles or arrows. The **View** menu lets you bring back a hidden toolbar.

Right-clicking in the editor gives access to direct copy in twenty formats, resizing, insertion, deletion and filling. It also lets you search for occurrences of the selection. **Follow selection** reads 1 to 8 bytes as an LE or BE address, shows it and goes to it.

In **Menus and right-click**, change the contents of the context menus of the editor and tabs. A new menu can also join the menu bar or one of the main menus. Enter the same submenu name to group several commands in it. **Add… → Separator** places a line between two groups. **Apply** saves the toolbars and menus in `hexaforge/toolbar.json`. Configuration files from versions with a single toolbar can still be read.

**Tools → General settings → Keyboard shortcuts** filters the commands by name or by combination. The **+** button adds a shortcut to a command. Grid assignments are inactive in input fields. Conflicts are reported before you confirm. The cross removes a combination and Esc cancels the capture. **Modified** shows the customized commands, marked in orange. Reset one command or the whole list. The settings are kept in `shortcuts.json`. Tooltips and the palette show the additional combinations. The shortcuts given here are those of the first launch.

## Palette and calculator

**Ctrl+P** finds a command or a view by its name. Use the arrows and Enter, or click a line. Type `@mes` to filter the tabs, `>0x1B0` to go to an address or `=1.5 MiB + 0x200` to calculate a size. **Ctrl+Shift+K** opens the calculator in a separate window. It can stay on another screen while you select bytes in the document.

### Web address or system command

In **Ctrl+P**, open **Web** or type `/web https://example.org/`. An address starting with `https://` or `http://` also selects this mode. **Enter** or **Review** shows the normalized address. Check the domain, then click **Open in browser**. Offline mode prevents this. Other protocols and addresses that contain credentials are refused. The browser uses its own network settings.

In **System**, enter an absolute path or the name of an executable available in the absolute folders of `PATH`. On Windows, only `.exe` programs are accepted. You can also put `$` before the command in the palette, for example `$ notepad.exe "C:\Mes notes\mesure.txt"` on Windows. Single or double quotes keep the words of an argument together. Backslashes stay literal. Shell variables, redirections and the codes of [external programs](#external-programs) are not expanded.

**Review** shows the chosen path and each argument separately. Any change cancels the validation. The **Run program** button starts the executable with your permissions. The palette keeps no history of these commands and does not show terminal output. **Esc** abandons the action.

### Programmer and quick calculation

Expressions accept binary, octal, decimal and hexadecimal integers, parentheses and the operators `+ - * / % << >> & | ^ ~`. Operations use 128-bit signed integers with overflow checking. Separate units from the number with a space. Decimal multiples go from kB to TB and binary multiples from KiB to TiB. A fraction must give a whole number of bytes.

The variables `offset`, `address`, `size` and `selection` follow the active document. Enter stores the result in the history of the last 32 calculations of the session. Reuse it with `ans + 32 KiB`. Click a conversion to copy it. The 8, 16, 32 and 64-bit widths represent negative values in two's complement and flag out-of-range values.

### Real-number calculations and function plotting

**Standard**, **Scientific** and **Engineering** share the input and their history. Type `1 / 47000` and switch to engineering mode to read `21.27660e-6` with seven significant digits. In engineering mode, the exponent is a multiple of three. Use a decimal point and separate the arguments with commas. Angles are in radians. The functions include `sin`, `cos`, `tan`, `rad`, `deg`, `exp`, `log` in base ten, `ln`, `sqrt`, `min`, `max`, `hypot` and `pow`. Powers are written `**`.

**Plot** draws this same expression as a function of `x`. Click **Example** to plot `sin(3*x) * exp(-abs(x)/4)`. The mouse wheel zooms under the pointer. Drag to move the curve. Turn off **Fit Y** to move or enlarge both axes together. Click to set an x value and find its result in the other modes. Click the coordinates to copy them. The plot samples 1,537 points, leaves out values that are outside the domain or greater than 10¹⁴ in absolute value, and breaks segments with a strong discontinuity. Details finer than the sampling may stay invisible.

### C block and conversion

**C block** accepts a numeric subset of C syntax. Click **Example block** to try a function and two variables. The result is `352`. The values of the variables are shown below the result. **Ctrl+Enter** stores the calculation.

```c
int doubler(int n) { return n * 2; }
int base = 0x120;
int tailleBloc = doubler(32);
return base + tailleBloc;
```

Declarations accept `int`, `long`, `int64`, `int128`, `float`, `double`, `bool` and `auto`. Calculations use 128-bit signed integers and 64-bit real numbers. Between integers, `7 / 2` is `3` in this mode. Comparisons, shifts, logical operators and `?:` conditions are available. Each function contains one return expression and can call the functions defined before it. A calculation is limited to 4,096 bytes, 64 assignments, 16 functions with up to four arguments and 2,048 operations. Variables stay local to the calculation. There is no file access and no native code execution.

**Conversion** interprets a value or a series of bytes in base 2, 8, 10 or 16. Choose Float 32 or 64, ASCII, EBCDIC 037, UTF-8, UTF-16 or UTF-32. The LE or BE order applies to floats, UTF-16 and UTF-32. **Reuse** takes the chosen line as input. Invalid sequences are reported. The conversion covers 256 bytes at most.

### Rust extensions

**Tools → Extensions → Rust extensions** opens the seven tools of the built-in module. The window can move to another screen. With [mesures.json](../../examples/models/mesures.json) open, choose **Longest run**, **Run**, then **Select in grid**. The four spaces before the first key are selected. **Rust array** turns the range into text and can decode it back. **Open in new tab** leaves the original document intact.

The inspector reads two bytes at the cursor. The calculation, rendering, conversion and viewing tools read the continuous selection or, if there is none, the whole document, up to 1 MiB. The bit plane accepts up to 64 KiB. **Ramp from 00 to FF** generates an independent document of 256 bytes by default. The [Rust interface guide](../../crates/extensions/README.md) explains how to add a module at build time and test it without a display.

### Managing extensions and .NET scripts

**Tools → Extensions → Manage extensions…** shows the active modules and the number of tools registered in the session. **Apply** updates the profile in `extensions.json`. **Reset** abandons pending changes. Safe mode uses the seven standard Rust tools and disables the experimental options and the external loader.

To add a view to the `hexaforge.atelier` module, check **Experimental feature · Frequent byte pairs**, then **Apply → Open tools**. The view ranks the sixteen most frequent pairs in the selection, including overlaps. For example, `41 41 41` contains the pair `41 41` twice.

The .NET loader is off by default. **Enable the .NET script loader** only remembers that the tool is available. You still start each program manually. The scripts are compiled .NET console applications. The program and its dependencies run in a separate process with your permissions, including possible access to files and the network. Only use trusted programs.

To try the [demonstration program](../../examples/dotnet/Program.cs), use the .NET 11 SDK and run the [build](https://learn.microsoft.com/en-us/dotnet/core/tools/dotnet-build) from the repository.

```sh
dotnet build examples/dotnet/Station.csproj -c Release -o target/station
```

1. Turn on the loader, click **Apply**, then open **.NET scripts** and choose `target/station/Station.dll`. Keep the `.runtimeconfig.json` and `.deps.json` files produced by the build in the same folder.
2. In **Interactive** mode, choose **Review program…**. Check the path of the DLL, its hash and the path of [dotnet exec](https://learn.microsoft.com/en-us/dotnet/core/tools/dotnet). Click **Confirm launch**, then send `215` and `-54` on two lines. The console shows `21.5 °C`, then `-5.4 °C`. Send `fin` or close the input to end this example. Closing the manager stops the interactive session.
3. In **Background** mode, the program receives the `--background` argument and its standard input is closed. It continues if you close the manager. Reopen the manager to follow the output or click **Stop**. The example produces five readings. Quitting HexaForge stops the program if it is still being tracked.

Before launch, HexaForge checks again the path of the runtime and the hashes of the application, its configuration and the dependency manifest, if there is one. This check does not certify the origin or the behavior of the loaded libraries. The working folder is that of the DLL. No editor document is passed to the program. Inputs are limited to 4,096 bytes per line. The console keeps the last 64 KiB of each of the two output streams.

### Wikipedia

**Tools → Wikipedia…** or **Ctrl+P** then `wiki` opens a detachable window. Choose the language of the article, enter its title, for example `Hexadécimal`, then press **Enter**. The language choice stays valid until you close HexaForge. Closing the tool erases the title and the extract.

This tool requires the [online services](#online-services). The search requests the introduction of an article from the chosen edition through [MediaWiki TextExtracts](https://www.mediawiki.org/wiki/Extension:TextExtracts). Only the title you enter is used for the search. Missing articles and empty introductions are reported. No link or media included in the response is loaded.

**Copy with source** adds the title, the edition, the link to the article, the credit to the contributors and the [CC BY-SA 4.0 license](https://creativecommons.org/licenses/by-sa/4.0/). **Read article** opens the browser on request.

### HTTP and TCP requests

Open **Tools → HTTP and TCP requests…** or search for `http` in **Ctrl+P**. Turn on the [online services](#online-services) to send a request or establish a connection. The window contains three independent panes. A dot shows that an activity is in progress, even when another pane is displayed.

**Choose the bytes to send.** Enter UTF-8 text or hexadecimal pairs such as `48 46 00 FF`, up to 64 KiB of input. **Copy from a tab** offers the selection or the whole document, up to 1 MiB. Check the name, offset, size and first bytes. The copy includes the current changes and stays fixed if you then change the document or selection. Only **Send** transmits the data.

**HTTP.** Choose the method and enter an HTTP or HTTPS address without credentials or a fragment. Enter one header per line, for example `Content-Type: application/json`. The client handles the host and the body length itself. Headers are limited to 16 KiB. The `POST`, `PUT`, `PATCH`, `DELETE` and `OPTIONS` methods accept a body. `GET` and `HEAD` are sent without a body.

The request uses the configured proxy and a ten-second timeout. With plain HTTP, the data travels unencrypted. The result shows the status, the headers and a preview of the body, including for HTTP errors. Redirects are not followed. **Open read-only** copies the full body into an independent tab. A response that is interrupted or larger than 8 MiB is refused.

**Try both sides of a TCP exchange on this machine**

1. In **TCP server**, keep `127.0.0.1` and port `0`, then click **Start server**. The system assigns a free port. The server accepts a single loopback connection per start.
2. In **TCP client**, click **Use local server**, then **Connect**. To reach another test service, enter its IPv4 or IPv6 address and its port. The TCP connection is direct, without a proxy or encryption.
3. Send `48 46 00 FF` in **Hexadecimal** mode. In **TCP server**, find the four bytes in the history, then reply with text. Double-click a line to open the bytes of the block as read-only.

Each history keeps at most 512 blocks and 8 MiB, with the UTC time and the direction of the exchange. TCP carries a continuous stream. One send can arrive in several reads, and one read can combine several sends. **Stop** keeps the history. Going back offline interrupts the exchanges. Closing the window also erases the inputs, copies and histories.

### Converters

**Tools → Converters** opens nine independent tools, also available from **Ctrl+P**. Each one keeps its values during the session. The read buttons and the conversions leave the document and the file permissions intact.

- **UNIX permissions** accepts three or four octal digits, or nine letters and dashes. Change a checkbox, the code or the letters to see the other representations. For example, `4755` gives `rwsr-xr-x` and `4644` gives `rwSr--r--`. The capital letter shows that the special bit is set while execution is disabled.
- **IEEE 754 floating point** interprets a decimal value or its bits in hexadecimal, over 16, 32 or 64 bits. **Read from document** takes this number of bits at the start of the selection or at the cursor, in little-endian (**LE**) or big-endian (**BE**) order. **Details** shows the sign, the raw exponent, the fraction of the mantissa and the calculation of the value. Click a bit or change the fields. Switching to another width converts the value, with the rounding specific to the chosen width. To examine the bits of a NaN, keep its width and use the hexadecimal input.
- **Byte swap** reverses each group of 16, 32, 64 or 128 bits, or the whole block. Enter the bytes in hexadecimal, read a group at the cursor or use a selection of up to 256 bytes. An incomplete group triggers a warning. **Reuse** takes the output as input.
- **ASCII table** brings together the 128 codes, from NUL to DEL. Click a character or read a byte from the document. Check **Octal** to show base 8 as well. Click a value at the top of the table to copy it.
- **Color picker** accepts a CSS color, such as `cornflowerblue` or `#6495ED`, and RGB or RGBA vectors, such as `[1, 0, 0.5, 1]` or `[100%, 0%, 50%, 100%]`. The **RGB** and **RGBA** buttons take three or four bytes from the document. The CSS name appears only for a color that matches exactly.
- **Regex replacement tester** uses the search syntax on a sample text or a UTF-8 selection. **Test** shows the count and the result to copy. For example, `([a-z]+)=(\d+)` and `$1[$2]` turn `alpha=12` into `alpha[12]`. The input is limited to 16 KiB, the output to 64 KiB and the number of matches to 512.
- **Demangle a symbol** accepts a typed name or a UTF-8 selection of up to 4,096 bytes. The automatic mode recognizes Itanium C++, MSVC C++, Rust and D. Choose a family to resolve an ambiguity, especially between legacy Rust names and Itanium C++. The example buttons show the same function in the four formats. The result gives the name and the types available in the symbol. For D, qualified names and common signatures are supported, with simple types, pointers and arrays. Templates and back references are not supported.
- **GCD, LCM and Bézout** accepts two integer expressions, positive or negative, whose absolute value fits in 64 bits. For `240` and `46`, the GCD is `2`, the LCM is `5520` and the displayed identity is `240 × (-9) + 46 × 47 = 2`. If the LCM overflows, the other results stay available. By convention, two zero inputs give zero for all four results.
- **Division by multiplication** compares the unsigned integer division `X / d` with the calculation `(X × M) >> k`. Choose the width of X, from 1 to 64 bits. The automatic mode looks for the first exact shift with a 64-bit multiplier and a full 128-bit product. In manual mode, set the shift or start from a known multiplier. If the results differ over the range, the tool gives a value of X that proves it. It does not model additive corrections or a truncated product.

## Editing

In text view (**Ctrl+E**), **Edit → Insert date, time or color…** shows a preview. The insertion replaces the selection or shifts the text at the cursor, even in overwrite mode. It keeps the document’s encoding and can be undone with **Ctrl+Z**. The command requires a resizable document with a linear selection.

Choose local time or UTC, then an example or a format such as `%d/%m/%Y à %H:%M`. **Refresh** sets the preview clock to the current time. The **Color** tab uses the value from the [color picker](#converters). Choose hexadecimal output, a vector, percentages or the exact CSS name. The format you confirm stays available for the session.

| Command | Effect |
|---|---|
| Ctrl+N, Ctrl+O | Create a document or open files |
| Ctrl+S, Ctrl+Shift+S | Save, or choose a new destination for the active document |
| Ctrl+Alt+S, Ctrl+Shift+W | Save all modified tabs or close all tabs |
| Alt+Enter | Show the document properties and the available dates in UTC |
| Ctrl+W, Ctrl+Q | Close the tab or quit, with confirmation if there are changes |
| Tab, Insert | Switch between hexadecimal and ASCII, and between overwrite and insert with Insert |
| Arrows, Ctrl+← or Ctrl+→ | Move by byte, line or group |
| Home, End, Ctrl+Home, Ctrl+End | Go to the start or end of the line or document |
| Shift + movement, drag, Ctrl+A | Extend the selection or select all |
| Ctrl+R | Insert, overwrite or resize a range or the document |
| Ctrl+Shift+B | Set the base address or the displayed address of a byte |
| Ctrl+G | Go to an address or define a range by length or inclusive end |
| Ctrl+J | Repeat the last relative move |
| Alt+← or Alt+→ | Go back or forward through jumps between tabs |
| Alt+Page Up or Page Down | Go to the start of the previous or next sector |
| Ctrl+↑ or Ctrl+↓ | Go to the first different byte above or below |
| Ctrl+D, Ctrl+L | Select the 16-bit word or the line |
| Alt+Shift+← or Alt+Shift+→ | Shift the selection by its length |
| Ctrl+F, F3, Shift+F3 | Search the file or the selection, then browse the results |
| Ctrl+H | Find and replace an occurrence |
| Ctrl+C, Ctrl+X, Ctrl+V | Copy, cut or paste bytes, with priority given to the binary format |
| Ctrl+Alt+C, Ctrl+Alt+V | Preview a copy or do a special paste |
| Ctrl+Alt+Shift+V | Transfer a range between two tabs |
| Ctrl+Shift+V | Paste the text representation as UTF-8 |
| Ctrl+Z, Ctrl+Y | Undo or redo in the active tab |

The first hexadecimal digit stays pending. The second one confirms the byte. Esc discards an incomplete entry. The ASCII column shows printable bytes and encodes typed text as UTF-8. Pasting replaces the active selection. Without a selection, it follows the mode shown at the bottom of the window.

## Rectangular selection

**Alt + drag** selects columns. If the window manager intercepts Alt, turn on **Edit → Rectangular selection** with **Ctrl+Alt+R**, then drag the mouse. This command can also use the two ends of an existing selection as the corners of the rectangle. Use **Shift + arrows** to adjust the second corner and **Esc** to exit.

**Ctrl+C** copies the lines separated by line breaks. In the grid, each byte is represented by two hexadecimal digits. **Ctrl+V** replaces each portion with the matching line or repeats a single line. **Ctrl+Shift+V** accepts UTF-8 text in the grid. If the number of lines does not match, the operation is canceled. A paste and a cut each form a single history step.

Typing in the grid fills the chosen columns in byte order. In text, it replaces the rectangle, then continues on all lines. Visual wraps count as lines. Tabs and wide characters stay whole. On a line that is too short, typing adds the missing spaces. This mode works on one page at a time, up to 16,384 lines, with a 16 MiB limit for the data produced and the text examined.

## Navigation

**Grid → Scrolling** sets the wheel speed, the animation and the horizontal speed for the grid and the text view. **Shift + wheel** scrolls horizontally. A middle click places a marker. Movement speeds up with the distance from the marker and stops when you return to the center, at the next click or at the next key press. **Esc** stops scrolling and keeps the visible position. On Linux, pasting the primary selection takes precedence if it is enabled. Drivers may send several scroll steps per mechanical notch.

In **Go to**, enter `1024` or `0x400` for an absolute position, `+32` or `-0x20` to move from the cursor, or `<16` to reach the last sixteen bytes. The end bound shown is inclusive.

The prefixes `0b`, `0o`, `0d`, `0x` and the suffixes `b`, `o`, `d`, `h` specify the base. Lines, columns, sectors and words are numbered from zero. The initial sector size is 512 bytes. The bar remembers twenty positions per tab. **Keep focus** lets you make several jumps in a row.

**Search → Jump history** shows up to 256 positions from the open tabs with pattern, line and an updated preview. Going back restores both ends of the selection. A new jump replaces the forward branch. **Search → Navigation** also lets you read the selection as an LE or BE address, find a template field or its parent, and set two selection bounds. Bounds A and B follow insertions, deletions and undo during the session.

## Inspector

The inspector reads from the start of the selection or from the cursor. Click a value to copy it, double-click to edit it, or click a bit to flip it. The byte order choice is specific to the tab. A dash indicates an unavailable value.

**All** gathers numbers, formats, text and dates in a single list. The drop-down list lets you keep only part of it, or switch to instructions and template fields. The encoding, date and fixed-point settings are then in **Options**. The **«**, **‹**, **›** and **»** buttons move the selection by a block of the same size.

**Numbers** offers bases 10, 16 and 8 and adds 24-bit and 48-bit integers. Right-click to hide, move or copy a row, or to follow a valid address or sector number. **Options** restores the rows, filters sizes according to the selection and can complement each byte or reverse its bits. When you edit an interpretation transformed this way, the inverse transformation is applied before writing.

**Dates** distinguishes the [DOS date and time](https://learn.microsoft.com/en-us/windows/win32/sysinfo/ms-dos-date-and-time), signed 32-bit or 64-bit Unix seconds, [FILETIME](https://learn.microsoft.com/en-us/windows/win32/sysinfo/file-times) and [OLETIME](https://learn.microsoft.com/en-us/dotnet/api/system.datetime.fromoadate). Unix and FILETIME instants are expressed in UTC. The format field accepts, for example, `%d/%m/%Y %H:%M:%S`.

**Text** shows the first character with its code point, then the string, in UTF-8, UTF-16 and UTF-32. The two byte orders, LE and BE, each have their own row. The last field accepts an encoding name such as `windows-1252` or `shift_jis`. The preview reads up to 96 contiguous bytes.

**Formats** shows GUIDs, booleans, LEB128, bfloat16, FP24 with a seven-bit exponent, [ten-byte x87 long double](https://docs.oracle.com/cd/E19957-01/806-3568/ncg_math.html), configurable fixed point, RGB565 and RGBA8. Extended values that do not fit in the short decimal display use an exact hexadecimal mantissa and binary exponent.

**Instruction** uses [Capstone](https://docs.rs/capstone/0.14.0/capstone/struct.Capstone.html) to read an instruction at the displayed address. The rows show 32-bit and 64-bit x86, 32-bit ARM, Thumb and 64-bit ARM. Choose Intel or AT&T notation for x86. The byte order setting applies to ARM and Thumb. An invalid or incomplete instruction shows a dash. Right-clicking selects the bytes of the instruction. Decoding does not choose the architecture automatically.

For a custom template, **Source** in the inspector or the tree finds the template’s tab and can reopen the file if it was closed. If an evaluation error occurs, **Line** selects the text at fault. When an allowed include is involved, the command opens the included file at its own line. It does not run the template again.

**Template** replaces the generic interpretations with the fields of the structure at the cursor. The template choice is shared with the tree. Template fields use the bytes of the document directly. Inspector settings stay specific to the tab during the session.

## Disassembly

Open [somme.bin](../../examples/instructions/somme.bin), then **Tools → Disassembly…** or press **Ctrl+P** and type `desass`. You can move this window to a second screen. The file contains the 14 bytes of the loop in [somme.s](../../examples/instructions/somme.s), which adds the integers from 1 to 5. The disassembler reads the bytes without running the program.

1. Keep **x86**, **64-bit**, **Intel**. The window shows the file offset, the load address, the size in bytes, the bytes and the instruction. To read the syntax of the source file, choose **AT&T**.
2. Enter `0x1000` in **Load address** and click **Apply**. The addresses follow the formula `load address + file offset − image start`. For an image preceded by a header, select its bytes, then enter the offset of the start of the image.
3. Click the `jne 0x1007` line. The grid selects the bytes `75 FA`. Click the target `↑ 0x1007` to find the addition and **Back** to return to the jump. In the other direction, click the fourth byte of the file. The window highlights the instruction that contains it.
4. **Selection** sets a new range. **Entire document** starts again from the first byte. The list advances in pages of 2,048 lines or 64 KiB. Undecoded or incomplete bytes stay visible as `.byte`. **Export .asm…** writes the entire range, with addresses and offsets as comments. The export is a listing meant for reading and may need changes before it can be reassembled.

The available families are x86, ARM, AArch64, MIPS, PowerPC, SPARC, SystemZ, XCore, M68K, TMS320C64x, M680X, EVM, WebAssembly, RISC-V, MOS 65xx, BPF, SuperH and TriCore. The modes offered depend on the built-in engine. For the 65816, only the M, X and MX variants are available. The five families Alpha, HPPA, LoongArch, Xtensa and ARC are also available, thanks to the [built-in subset of Capstone 6.0.0-alpha10](../../crates/editor/native/README.md), which also decodes WebAssembly. The **Target** column recognizes some direct jumps and calls in x86, ARM, AArch64, MIPS and PowerPC. A destination computed by the program stays undetermined.

To read an instruction from a template or a script, see [Instructions as fields](templates.md#instructions-as-fields).

### JSON architecture

Open [station.bin](../../examples/instructions/station.bin), then **Tools → Disassembly… → JSON architecture…**. Select [station.json](../../examples/instructions/station.json) with **Browse…**, or type its path and confirm with **Enter**. The “Station 8” description gives seven lines. The bytes `40 D7` indicate an air measurement of 215 tenths. The link on the `REPRISE` line goes to address `0x01`.

The window and the export use the same copy of the rules. Reload the JSON to pick up its changes, or choose **Return to built-in architectures**. An incorrect definition leaves the previous view intact. The diagnostic points to the property at fault with indexes starting at zero.

The reader accepts a declarative subset of the format used by ImHex’s Disassembler module.

- A JSON file of 1 MiB at most contains `name`, `opcodes` and optionally `tables`. Each rule gives `mnemonic`, `mask` and `format`. The first complete rule that matches wins. If there is no rule, one byte is displayed with `.byte`.
- A mask describes 1 to 32 bytes, most significant bit first. Spaces and apostrophes separate groups. The digits `0` and `1` require those bits. ASCII letters gather the other bits into unsigned fields of up to 64 bits, in their order of appearance.
- Formats accept a field such as `{A}`, a table such as `{canal[C]}` or an integer such as `{A:04X}`. The allowed bases are `d`, `x`, `X`, `b` and `o`, with zero padding up to 64 characters. Expressions combine constants, fields and the displayed address `offset` by addition or multiplication. The `jump` and `data` metadata distinguish a declared destination from a data item.
- The reader accepts up to 4,096 rules and 256 candidates per first byte. It reports non-empty prefixes, includes, options and settings, `if` conditions, `sizeof` dynamic sizes and unknown constructs. It does not run any code supplied by the description.

## Views and tab groups

The **Window** menu lists the views by group. **Ctrl+Alt+T** duplicates the active view, **Ctrl+F7** splits it to the right and **Ctrl+F8** below. **Ctrl+F6** cycles through the views in tab order and **Ctrl+Shift+F6** goes back up the list. One view can show text with **Ctrl+E** while another shows the bytes. Views have their own cursor, selection and scrolling. Changes, history, bookmarks and the file stay shared.

Drag a tab in front of another one or onto an editor to move it. **Ctrl+Alt+X** detaches it. Drag the divider with the mouse, or double-click it to restore two equal panes. *Synchronize scrolling* aligns the visible panes on the first displayed byte, within the limits of their lines and sizes. **Ctrl+F10** merges the groups and keeps all views.

**Ctrl+W** or a middle click closes a view. Closing the last view of a modified document asks for confirmation. The session accepts up to 64 additional views, with two docked groups and several floating groups. Additional views are temporary.

### Language, title and tabs

**Window → Window settings** offers **Français** and **English**. The dialog shows a preview in the chosen language. **Apply** changes the language without a restart. The English translation covers the interface, messages, command help and the built-in manual. Revision history and sample files remain in French. The palette also accepts French names when in English. The language changes neither files nor saved shortcuts.

**Random title** shows a name chosen at launch and keeps it in all windows during the session. The title hides the path and keeps the asterisk that marks changes. Turn on **Show the command palette in the title bar** to open the palette from the top strip, to the right of the menus. The button shrinks to its icon when space is short.

Tabs are always visible by default. If you clear this option, each group hides its bar when it has only one view. The bar comes back during a drag to accept a drop. **Highlight the menu when using a keyboard shortcut** briefly indicates the command’s menu without opening it.

### Detached windows

Tools and dialogs open in desktop windows by default. For example, select some bytes, then use **Ctrl+Shift+T** or **View → Decoded selection**. Drag this window’s title bar to a second or third screen. The view updates when the selection changes. On Wayland, the compositor chooses the starting position.

Each window moves freely by its title bar, including outside the editor, and closes with its close button. If the system does not allow other windows to be opened, the tools appear inside the editor.

For the inspector, choose **Window → Detached panels → Inspector and structure** directly. This submenu lists the visible panels. Uncheck the panel to return it to its edge. Closing its window hides it.

The **Diagnostic log**, for example, can stay open on the side while you work. Dialogs such as **Format text** always wait for your answer. During that time, the editor is dimmed. If the dialog is hidden by another window, find it with the taskbar or your desktop’s window switcher. Closing a confirmation dialog with the close button does not approve any change.

To take a document view out, use **Window → Detach view** or drop its tab outside the tab bars and editors, for example on the toolbar. The close button of a floating group returns its views to the main group.

The rules in `windows.json` apply the next time files are opened. They accept several name masks, for example `*.bt;*.hexpat`, and ignore case. The first matching mask determines the group. A second pane requires a first document to be open. Placement and visibility in the taskbar are subject to the window manager. On X11, a window hidden from the taskbar is declared as a utility window. Wayland may ignore these requests.

## Workspaces

**Ctrl+Alt+W** opens the layout editor. The panel order goes from the outer edge toward the grid. The explorer and the inspector can dock on the left or right. The template and identification strips, comparison, change porting, analysis, searches, bookmarks and history dock at the top or bottom. To move a visible panel to another screen, check it in **Window → Detached panels**. Uncheck it to put it back in place. This operation keeps the saved layout, even for a docked panel. If space runs short, a panel may float temporarily to keep the grid accessible.

Create or duplicate a workspace, set its name, its dimensions and the visible panels, then choose *Apply*. The *View → Switch workspace* menu switches between layouts. *Reset* restores the starting values. Locking freezes the saved layout. You can still show a tool temporarily. The *Minimal* workspace comes locked. The window geometry and the layouts are stored in `workspaces.json`. The desktop may ignore the position requested at launch.

Importing `.hexlyt` shows a preview of the settings before they are applied. You can also drop the file onto the window. The exchange with ImHex covers the common views and translates the available docking positions. ImHex tab groups and the tools specific to each editor do not all have an equivalent. ImHex may dock a floating window again. An additional section in the export keeps all the workspace settings for the return to HexaForge.

## File profiles

**Ctrl+Alt+E** or **View → Edit as** chooses the profile for this tab and the one for the next new documents. The two supplied examples have no mask. In automatic mode, the first mask that matches the file name wins, regardless of case. Separate several masks with a semicolon, for example `*.hexpat ; *.pat`. **Up** and **Down** set the priority. **Use here** forces the profile being edited.

A profile inherits from its parent section by section. The settings cover the grid, the mini-map, the text, its ruler, its encoding, syntax, colors and font. The base address, byte order, insert mode and read-only state apply on opening or creation. The base of an imported image is kept. Changing the profile does not convert any bytes.

In **Memory and associations**, every option is initially off. The checked options, and the paths and positions of up to the last 256 files, are stored in plain text in `profiles.json` on closing. The selection keeps its direction, even if the cursor alone is not remembered. An explicit position from the command line or a project keeps priority. Turning off an option deletes its saved values. Links to a project, a template or a script open on request. A script opens as text and a template waits to be run manually.

## General settings

**Ctrl+Alt+G** or **Tools → General settings…** gathers six pages in one window: **Interface and windows**, **Appearance**, **Toolbars and menus**, **Keyboard shortcuts**, **Files and templates** and **Folders and services**. **Apply** saves the page and leaves the window open. After a change, the page list stays inactive until you choose **Apply** or **Cancel**. The last page viewed comes back the next time you open the window during the session. Shortcuts specific to a page, such as **Shift+F11** for appearance, open it directly.

The **View** menu contains the views, panels, grid, colors and layout. Comparison, change porting, analysis, templates, calculations, network and extensions are in **Tools**.

### Folders and services

In **Tools → General settings → Folders and services**, the **Folders** tab groups the backup copies, the temporary cache and the working folder. The first two settings are shared with the file preferences. The working folder is also used for multi-file search when no document is on disk.

Add up to 16 [template include](templates.md#access-to-included-files) folders and 16 resource folders. The arrows change the priority. **Remove** deletes the path from the list and leaves the files in place. Detection examines the main template folder, then each resource folder and its `models` subfolder. Directories already scanned are ignored. The overall list accepts up to 2,048 templates.

**Dialogs** filters the commands by name and lets you choose the starting folder for each one. **Automatic** follows the command’s suggestion, then the working folder. You can give preference to the active document, the active project, the working folder, a fixed folder or the last folder used by that command. If this choice is unavailable, HexaForge tries the working folder, then the command’s suggestion. **System choice** leaves the decision to the native picker. Only **Last used folder** remembers a path after confirmation.

In **Transfer and reset**, check one or more groups, or select all. **Export** creates a new JSON file. **Import** lets you review the groups present and uncheck those you want to keep locally. Resetting asks for confirmation. The chosen groups are checked together before writing. If this fails, HexaForge tries to restore the previous files and reports any restore error.

The preferences file is limited to 16 MiB and may contain folder paths, fonts and external program definitions. Use a file you trust. Histories, per-document associations, bookmarks, file favorites and recovery logs stay local. Turning off remembering clears the lists of recent files and projects. New file profiles take effect the next time files are opened.

### Online services

On first launch with a new profile, the **Offline** banner lets you view **Preview and settings…** or choose **Stay offline**. Closing the preview without confirming keeps offline mode. The banner comes back until a choice is saved. Quiet mode and safe mode hide it without changing the usual profile.

HexaForge does not collect usage statistics and does not send crash reports. The preview distinguishes version and catalog checks, explicit loading of a Gist, SSH or SFTP reading, UDP listening, [HTTP and TCP exchanges](#http-and-tcp-requests), Wikipedia search, the connection test and opening the map. Opening this preview does not trigger any request.

**Tools → General settings → Folders and services → Online services** starts in **Offline** mode. The direct connection ignores the environment’s proxies. **Environment** uses the first valid proxy among `ALL_PROXY`, `HTTPS_PROXY` and `HTTP_PROXY`, with their lowercase variants and the `NO_PROXY` exceptions. Without a valid proxy, the request fails.

**Manual proxy** accepts HTTP, HTTPS, SOCKS5 or SOCKS5H addresses with an explicit port, for example `socks5h://localhost:1080`. SOCKS5H leaves name resolution to the proxy. Credentials are refused in the manual field. The manual address is part of the **Online services** group in the JSON. Environment values stay local.

**Test connection** tries the displayed settings with an HTTPS `HEAD` request to `github.com`, without any document or file path, without following redirects and with a ten-second timeout. [Catalog tracking](#tracking-updates) uses these settings to read an HTTPS address of your choice. Going back online lets a daily check that is due resume. The browser and external programs keep their own settings.

## Appearance

**Shift+F11** or **View → Appearance** opens the choice of eleven themes, twelve editable colors and a preview of the grid. The dark themes are Graphite, Abyss, Aubergine, Amber, Charcoal (neutral gray), Black and Fir. The light themes are Paper (neutral white), Mist, Sand and Sage. On a light background, code highlighting and markers are darkened to stay readable. **Export** and **Import** exchange colors, control density, corner rounding and sizes as JSON, without the paths of local fonts.

#### Themes in files

Each `.json` file in the profile’s `themes` folder adds a theme to the **Files** row. **Open the themes folder** shows this location, `~/.config/hexaforge/themes` by default on Linux. Enter a name, then choose **Add to my themes** to create a file from the displayed colors, without replacing an existing file. The list is read again every two seconds while the page is open. Select the theme again after a change, then choose **Apply**.

A file can start from a built-in theme and change only a few colors:

```json
{
  "name": "Papier rouge",
  "base": "Papier",
  "colors": { "accent": "#a3123a", "selection": "#f6cfd8" }
}
```

`base` accepts the English or the French name of a built-in theme. Without it, all twelve colors are required: `background`, `panel`, `surface`, `border`, `text`, `muted`, `accent`, `selection`, `warning`, `value`, `row` and `zero`, in palette order. An invalid theme appears grayed out and its tooltip shows the error. The `corners`, `compact` and `sizes` options are read by **Import**. In the **Files** row, only the colors are used. Resource folders can also contain a `themes` subfolder. Copy [ardoise.json](../../examples/themes/ardoise.json) or [papier-rouge.json](../../examples/themes/papier-rouge.json) to get started.

The **Interface**, **Values**, **Grid** and **Text** areas each have their own size and TTF or OTF font, up to 32 MiB per file. The last three require fixed width for ASCII characters. If a font is missing at startup, the built-in font takes over. The **Window** tab sets the zoom from 75 to 200%, native decorations and always-on-top, depending on what the system supports. The slider at the bottom right of the window also changes this scale as you drag and saves it when you release. The **−** and **+** buttons change it in 5% steps, and **100%** restores it. **Show the scale slider in the bottom right corner** lets you hide it. **F11** toggles full screen. **Apply** saves the preferences in `appearance.json`.

Smoothing applies to the outlines of shapes. Pixel alignment applies to text, rectangles and lines. The maximum rate of 30 to 240 frames per second limits refreshes during activity. *Auto* leaves the pace to the system. An animated cursor keeps refreshing when idle.

On Linux with X11, the *Share menus with the desktop* option publishes 59 commands in nine menus through the [AppMenu registrar](https://github.com/KDE/plasma-workspace/blob/master/appmenu/com.canonical.AppMenu.Registrar.xml) on the session bus. The desktop must provide this service. The internal menus stay accessible and keep the specific commands, including the file and tab lists. Only command labels and their availability are transmitted. Sharing is off by default.

### Cursors and search bars

In **Appearance → Editor**, choose the cursor shape and its animation separately for insert and overwrite. The preview shows both modes and the optional outline for inactive views. **Automatic** follows the grid’s **Highlight cursor** setting and uses a bar in text view. The cursor is steady by default. Blinking and fading accept a cycle of 300 to 3,000 ms.

Line spacing is set independently for the grid and the text, from 0 to 24 points. **Reset these settings** returns only this tab to its initial values. Confirm with **Apply**.

The **Find** (**Ctrl+F**), **Replace** (**Ctrl+H**) and **Go to** (**Ctrl+G**) bars can appear at the top or bottom. Automatic hiding is optional. Its delay of 1 to 600 seconds starts after you leave the bar. Hovering, typing and a search in progress suspend hiding. **Keep focus** keeps the navigation bar open. Matches stay available after hiding. **Ctrl+F** brings back the pattern.

On Linux, **Allow the Linux input method (IME)** turns on composition in text view and in editable character columns. This option is off by default. The text being composed appears at the cursor. Only confirmation changes the document, using the chosen encoding or character table. **Esc** cancels the composition.

## Grid

**Grid → Ruler and addresses** sets the visibility of the headers, the first column number and the interval between tick marks. The margin can show an address in bytes with its base, or a physical line, 16-bit word or sector number, starting from zero. In sector mode, the number after `+` is the offset within the sector. The number base, minimum width and digit grouping are adjustable. Horizontal divisions and sector boundaries are independent. A boundary in the middle of a line marks the first byte of the new sector. A size entered in **Go to** has priority for that tab.

**Grid → Input and characters** can report, for four seconds, the number of bytes added to the document. This notice is on by default. You can also disable **Delete** and **Backspace** in overwrite mode, including for rectangles. Backspace can still correct a digit being entered. The UTF-8 decoding column can widen automatically when a wide character is visible.

The grid icon and **View → Grid** set each area independently. The available modes are Hex, ASCII, Binary, Octal, Decimal and HexII. The right area can be hidden. Tab switches between the two visible areas. Entering a byte takes two digits in hexadecimal, three in decimal or octal and eight in binary. The numeric modes also accept pasted values separated by spaces.

The UTF-8 decoding column shows the character at the start of the sequence. The display options set the letter case, separators, control codes, gray zeros and highlights. In little endian, the visual reversal of groups applies on the left. Addresses, the selection and the clipboard contents keep the physical order. Grid settings are saved in `grid.json`.

**Grid → Cells** adds a column of values to the visible bytes. Hexadecimal, signed and unsigned integers accept 8, 16, 32 and 64 bits, and floats 16, 32 and 64 bits. Choose LE or BE in the inspector. **RGBA8** keeps the physical order red, green, blue, alpha. A click selects the cell. Double-click to edit its value or use the color picker, with a preview of the bytes that will be written. An incomplete cell cannot be edited as a whole.

**View → Grid pagination** limits the view to one page. Enter a length in bytes, then choose **Apply**. Pages are numbered from 1. The arrows, direct entry or navigation to an address choose the page. Search, selection and operations stay relative to the whole document.

**Ctrl+Shift+E** opens the selection in a read-only tab. The view keeps the displayed addresses and the fixed bookmarks that are entirely contained in it. It shares the bytes of the initial revision with the source, even if the source is later modified or closed. **Show in source** finds the range if the revision still matches. On a continuous range, **Save as** creates an independent, editable document.

## Minimap

**Ctrl+Shift+M** toggles the map next to the grid. Click to jump to a position, drag to move the visible frame, and use the wheel to set the zoom. Blue lines show the cursor and the selection. Colored bands on the edges mark bookmarks and search results.

Drag the edge between the map and the grid to change the map's width. Double-click this edge to restore the original width. In the same way, you can move the line between the bytes and the ASCII column to widen either one, without changing the number of bytes per line.

The **Map** button and the right-click menu open the settings. Choose the side, the width, the number of columns and its step, the contrast or the brightness. Byte class, value, entropy, zeros, zero and ASCII density, RGB565, RGBA8 and highlights are available. The quantitative indicators offer six palettes, including a customizable gradient. RGB565 follows the tab's byte order.

The background calculation preserves unmapped gaps. In a reduced view, a point represents a sample of the range shown on hover. Entropy and densities use local blocks of 128 to 256 bytes, shorter at region boundaries. For an exhaustive measurement, use **Ctrl+I**. The map and its settings are remembered with the grid.

## Ranges and addresses

**Ctrl+R** uses the selection as the initial range. You can enter the address and the length or the inclusive end, repeat a pattern, generate random bytes or import the contents of a file. Overwriting stays within the document's bounds. You resize a selection by its end, and the file by its last byte. Shrinking removes the excess, and growing uses the chosen fill. Each operation forms a single history entry.

A repeated pattern is stored only once, including in the journal. The cache for inserted files and random blocks is shared between the tabs and the history. In **Files and templates → Cache**, you can set the default 64 MiB budget in MiB or as a percentage of RAM if its size is available. Blocks that exceed the budget are prepared in a private temporary file, in the chosen folder. The recovery journal has its own limits.

**Ctrl+Shift+B** adjusts the base or sets the address displayed for the first chosen byte. The grid, templates and lists follow this setting. In **Go to** or **Edit range**, `@0x10` always means physical offset 16. Exports and alignments use physical offsets. Click the base in the status bar to return to zero.

## Numeric operations

**Ctrl+M** applies an operation to the selection or the entire document. Choose a width from 8 to 64 bits for signed or unsigned integers, or from 16 to 64 bits for floats. The byte order is independent of the grid setting. Integers accept four bases. The increment is added to the operand after each value. The skip leaves the bytes between two groups intact.

The preview highlights the modified bytes among the first 64 bytes. By default, an out-of-range value or an incomplete group stops the operation. **Wrap** keeps the low-order bits of integer results. **Keep incomplete group** leaves the last bytes intact. Division by zero and non-finite floating-point results are rejected. Block shifts treat the range as a bit stream, with the most significant bit of the first byte at the front. Rotations bring the outgoing bits back in at the other end.

The full calculation uses the edit cache. An error past the preview or a cancellation leaves the source intact. You can undo a successful operation with **Ctrl+Z**.

## Binary, text and CSV sorting

**Edit → Sort** computes the keys of the continuous selection or of the document and shows the first four after sorting, with their original address. The selection sets the exact read and write limits. The sort is stable in both directions. **Ctrl+Z** restores the initial contents in one step. Saving to disk remains manual.

- **Binary records** uses a fixed size and a key offset counted from zero. Integer and floating-point keys accept both byte orders. Strings are compared by byte or by 16-bit unit, over a fixed length or up to the null terminator. An out-of-range key, a missing terminator or an incomplete last record prevents you from applying the sort.
- **Text lines** compares the characters starting at the chosen column, numbered from 1. Numeric sorting reads the decimal prefix, with an optional sign, point and exponent. Keys without a number come before numbers in ascending order. Removing duplicates keeps the first line for each key. The BOM, the optional header and the bytes of the lines kept remain intact. Line endings keep their order, and the last line keeps its original ending.
- **CSV** applies these options to a field, numbered from 1. A missing field gives an empty key. The separator can be a comma, a semicolon, a tab, a vertical bar, a space or a custom string. Quoted fields can contain a separator, doubled quotes or several lines.

Sorting accepts up to 500,000 records and 64 MiB of keys. The size of a line or a CSV record decoded to UTF-8 is limited to 4 MiB, as is the size of a binary key. You can cancel the preview and the preparation of the output. The output uses the edit cache.

## Text view

**Ctrl+E** switches between the grid and the text of the same document. The address and the selection stay the same. The text view chooses the encoding indicated by the BOM or, failing that, UTF-8. The selector changes how the data is interpreted without converting it. The filter field searches for a name, a language or a page number. The stars pin favorites ahead of the five recent choices, stored in `encodings.json`. A replacement character marks an invalid unit. System fonts supply missing glyphs if they are available.

The 38 encodings include ASCII, ISO-8859-1, UTF-8, UTF-16 and UTF-32 in both byte orders, ANSI (Windows-1252), OEM 437 and 850, EBCDIC 037, Macintosh, the other Windows-1250 to 1258 pages, the ISO-8859-2, 4, 5, 6, 7, 8, 9 and 13 variants, KOI8-R and U, GB18030, GBK, Big5, Shift_JIS, EUC-JP, EUC-KR, TIS-620 and Windows-874. The Asian pages use the mappings from `encoding_rs`. The decoder cannot represent sequences that produce several code points at once, notably four Big5 combinations. A write that is ambiguous or has no faithful mapping is rejected.

You can set the ruler, the numbering, the tab size and the maximum length in **View** above the text. **Word wrap** fits the width to the window and wraps between words. A word longer than the line is split. **Whitespace** makes spaces, tabs and line endings visible. None of these options changes the bytes. The **Line** field goes to a logical line. In the text view, the **Line** mode of **Ctrl+G** counts lines and columns from 1. The grid keeps its zero-based indexes.

Typing starts in insert mode if the source allows it. **Insert** switches to overwrite. Enter uses the most common line ending, unless another ending is set in the status bar. The arrows, deletion and selection take the width of characters into account. Double-click a word to select it. **Ctrl+C** places the decoded selection and its bytes on the clipboard. **Ctrl+V** writes the text in the chosen encoding. Discontinuous documents keep the grid.

In both views, **Ctrl+L** selects a line and **Ctrl+Alt+J** duplicates the exact selection or the current line. **Alt+Up** and **Alt+Down** move the lines touched by the selection. In the text view, a logical line can span several rows. The **Edit → Lines and text** menu groups these commands.

The text view also gives access to **Edit → Transform text**. The case commands apply to the exact selection or the word under the cursor. Indentation and line comments act on the selected lines or the current line. Cleanup of spaces, blank lines and tabs applies to the selected lines, or to the entire document if there is no selection. You can undo each transformation.

### Occurrences of the selection

Select a word or a number in the text. A blue outline shows its other visible occurrences and follows scrolling. The **View → Highlight occurrences of the selection**, **Match case** and **Whole word** options are on initially. This highlighting is independent of the search results. It recognizes Unicode characters and wrapped lines. A selection that is rectangular, empty, entirely blank, spread over several logical lines or larger than 1,024 bytes does not trigger any calculation.

### Formatting with preview

To reproduce the C++ screenshot, open [capteurs.cpp](../../examples/formatting/capteurs.cpp) with **Ctrl+O**. If you see hexadecimal bytes, use **Ctrl+E** or **View → Text view**. Check that the status bar shows **C / C++**. The text view displays the contents of a source file. It does not reconstruct the C++ of a compiled program.

In the text view, open **Edit → Format text**. The continuous selection takes priority. Choose **Document** to process everything. The suggested language follows the tab's syntax. Change the indentation, the braces or the width, and check the colored result and its size before you click **Format**. **Ctrl+Z** undoes the entire operation. **Edit → Reapply formatting** uses the last language and its settings on the new selection or the document, without reopening the preview. These two commands are available in the palette, the shortcuts and the custom toolbars.

- C, C++, C#, Java, JavaScript and Objective-C use the local `clang-format` executable available in the `PATH`. The engine passes it the text through standard input with the explicit settings of the profile. The maximum time is eight seconds. If this tool is missing, the three other formats remain available.
- JSON accepts a single complete value. Compact mode and indentation preserve repeated keys, their order, escape sequences and number notation.
- XML requires a well-formed document without a DTD. HTML expects explicitly paired tags, except for void elements such as `img` or `br`. The engine preserves mixed content, preformatted blocks, scripts and elements marked `xml:space`. Avoid reformatting documents in which the spaces between elements have a special meaning.
- The input is limited to 1 MiB and the output to 8 MiB. A partial preview shows up to 2,000 lines of 512 characters. Processing preserves the BOM and the encoding, rejects invalid bytes and uses the first line ending found for new line breaks. A fixed-size source rejects length changes.

**Export** writes the profiles of the nine languages to JSON. **Import** reads this file back or adapts an `.astylerc` file to the chosen code language. The translation covers in particular the Allman, Java, K&R, Linux, Stroustrup, Whitesmith and GNU styles, indentation, width, short blocks and spaces after conditions. Options with no equivalent are reported. **Reset** only affects the displayed language. The profiles and the last language applied are saved in `formatting.json` when you confirm.

### Grammars and syntax tree

In the text view, the status bar offers the [47 grammars of the local catalog](../010-editor.md#catalogue), plain text and Pattern. **Automatic** takes into account the file name, its extensions and certain masks. If there is no match, the first 4 KiB are used to recognize, among others, scripts with an interpreter line, XML and HTML documents and certain sources without an extension. For a `.m` file, the contents help tell MATLAB and Objective-C apart.

HexaForge includes 33 free grammars: Ada, assembly, Bash, C and C++, C#, CSS, Dart, Elixir, Fortran, GLSL, Go, Haskell, HTML, Java, JavaScript, JSON, LLVM, Lua, Makefile, Objective-C, PHP, PowerShell, Python, R, Ruby, Rust, Scala, Scheme, Swift, TypeScript, XML, YAML and Zig. They apply without any setup to files up to 1 MiB, in a separate process, with block folding and the syntax tree. The JavaScript and CSS of an HTML page are also parsed. While you type, the colors follow the text until the next parse. The other languages, including Markdown and SQL, keep simple highlighting. In the **Tree** panel, clear **Use the built-in grammar** to return to it in the current view. The licenses are listed in **Help → About**.

**Tree → Grammars…** replaces these grammars with those from a folder of Tree-sitter libraries, for example `Data/tree-sitter` in a compatible local installation. Only enable a folder you trust. The libraries run native code with your permissions in a separate process. The choice lasts for the session. The grammar files stay in their original location. **Disable** returns to the built-in grammars.

- Each grammar uses its `.syntax010` or `.scm` description placed in the folder, or the `.syntax010` file in the neighboring ZIP archive with the same name. The queries cover color, foldable blocks, tag pairs and up to 16 single-level injections if the language is given by a fixed property.
- In the tree, click a node to select its bytes. **Expand** selects the parent that encloses the selection. **Sections** filters declarations, functions and structures. The search field accepts a node type or a name. **At cursor** recenters the list. The addresses in the tree are physical and start at zero, even if characters take up several bytes.
- The commands for folding and for navigating between pairs are those of the **Code** menu. The blocks identified by the grammar contribute to indentation when you type a line break. Templates keep their built-in semantic analysis for navigating declarations.
- The cache keeps one analysis per view, invalidated when the text, the syntax or the line layout changes. Native analysis is limited to 1 MiB of source, 2 MiB after decoding, 50,000 nodes, 100,000 captures and eight seconds per calculation. Beyond that, the view still has lexical highlighting of the visible lines.

### Template highlighting

**Tree → Template highlighting** enables a syntax for the current view. Try **Example · log** or load the [journal.bt](../../examples/syntax/journal.bt) file and adapt its keywords. **Reload** loads the changes from disk. **Remove** disables this highlighting. It is layered over the built-in or Tree-sitter highlighting. Choose **Plain text** to show only the template's colors.

The [highlighting profile](templates.md) accepts a subset of `HighlightLineRealtime`. The rules work in the background on the logical lines of the decoded text, even if the display folds a block or wraps a line. They do not change any bytes.

### Navigating templates

In a template tab, the icons to the right of **Code** run the current template, open the local repository, start the debugger or toggle a breakpoint. **Ctrl+F5** starts paused. **Shift+F9** adds or removes a breakpoint on the current line. The [template guide](templates.md) explains stepping and the conditions under which breakpoints are kept.

You can keep the debugger on another screen and watch up to sixteen integer expressions there. In a Pattern Language template, **Environment…** sets the values specific to the tab and **Console** shows the messages from the run. The [annotated example](templates.md#environment-and-console) uses a number of measurements and a batch name.

The **Pattern** and **Binary Template** syntaxes add the **Code** menu. Types, fields, functions, variables and namespaces get distinct colors. **F12** goes to the recognized local declaration under the cursor. The analysis follows the names in the current document, without resolving includes or all field types. It is limited to 1 MiB and 131,072 items. Beyond that, lexical highlighting remains available.

Place the cursor on a delimiter or just after it to find its partner. **Ctrl+Alt+B** goes to the other end. **F9** or a click on the chevron in the margin folds and unfolds a block. **Shift+click** also acts on nested blocks. **Ctrl+F9** folds everything and **Ctrl+Shift+F9** unfolds everything. The **Line** field and searches reveal a hidden destination. Folded lines are still part of the document and of the selections that cross them. Editing the document reopens the blocks.

In **Tools → General settings → Files and templates → Templates**, choose the result limit, whether indentation is carried over and the width of tabs converted to spaces. Searching in a template starts in text mode. Optionally, saving can remove trailing spaces and tabs, terminate the last line and enforce LF, CRLF or CR. Cleanup is off by default. It only applies from the text view of a template of 1 MiB or less, and you can undo it in one step. An invalid encoding stops this processing before any change is made.

## Character tables

**View → Character tables** defines the mapping between a byte and a symbol in the grid's character columns. Start from a simple page or duplicate a saved table. Click one of the 256 cells, enter a symbol, a code such as `U+03A9` or a decimal number such as `937,d`, then click **Change**. You can set the font, the size, the status bar indicator and whether bytes above 127 are hidden.

**Save and apply** stores the table in `character-sets.json` and activates it for the document in this session. Favorites and the last four tables appear at the top of the list. The indicator in the status bar reopens the editor. **Restore ASCII** disables the table. In the character area, typing and pasting text reject a character that is missing or mapped to several bytes. Binary copy preserves the original bytes.

CSV import and export exchange the 256 Unicode code points, in byte order from 00 to FF. The values are decimal or hexadecimal with the `0x` prefix, separated by a comma or by whitespace. On import, `-1` keeps the symbol from the current table. The display attributes stay in the local catalog.

## Decoding the selection

**Ctrl+Shift+T** shows a window that follows the selection or, if there is no selection, the bytes starting at the cursor. Page navigation keeps multibyte characters whole. **Copy page** copies the representation as displayed.

**Ctrl+Alt+L** loads a standalone Thingy table, `.tbl`, in UTF-8. Write one mapping per line, for example `41=A`, `4142=Ω`, `20= ` or `00=\u000A`. The longest sequence wins, and the first definition of a given key is kept. Unknown bytes appear in angle brackets. The reader accepts a name and a description, without following includes or aliases. A table is limited to 8 MiB and a key to 256 bytes.

## Text conversion

**Edit → Convert text** or **Ctrl+Shift+U** acts on the selection or on the document. The BOM at the start of the range determines the initial encoding. Failing that, the conversion uses the encoding of the active text view, or UTF-8 in the hex view. The source and the destination use the same selector as the text view. You can add, keep or remove the BOM and standardize line endings to LF, CRLF, CR or NEL.

A first pass checks the entire range, counts the line endings and calculates the exact size. The preview shows the first characters with escaped separators and the first 32 bytes of output. An invalid source sequence blocks the conversion and reports its offset. For destinations without a BOM, you can choose a replacement character for values that cannot be represented. You can undo the conversion in one step.

## Binary comparison

**Ctrl+Shift+D** opens or closes the comparison. When it opens, A is the previous tab and B is the active tab. Choose two sources, possibly the same tab, and for each one the entire document, a range or the current selection. Physical offsets start from zero. **Compare** runs the calculation again after a parameter change.

**By position** compares the bytes at an equal distance from the start of each range. **Myers** realigns the blocks in windows of 64 to 8,192 bytes. The alignment is local and can differ from a calculation over the entire file. Set the minimum length of internal matches and the threshold for quickly accepting an offset. Zero disables this shortcut. The calculation stops with a warning past the row limit, 250,000 by default, matches included. Missing addresses are distinct from zeros.

**Graph and views** places the files side by side or one above the other. Click a colored area to go to a difference, or a neutral area to select a byte. **Templates** shows the fields and their values with the color of the differences. For a source template, run it in each tab first. Scroll synchronization is set separately for bytes and fields. It follows the aligned ranges for files and the field paths for templates, falling back to the position in the list if a path is missing.

- **Alt+F8** and **Alt+Shift+F8** step through the differences and synchronize the two selections. Click in a column to show the corresponding tab. In a single document, the click chooses the visible range.
- **A to B** or **B to A** replaces the selected difference, including additions and deletions. **Ctrl+Z** undoes the merge in the target tab. After a change, the table is recalculated in the background.
- **Matches** includes the equal ranges in the list and in the CSV, TSV or JSON exports. Right-click to copy the inclusive bounds. The exports give the start and the length of each range.

## Change porting

**Ctrl+Alt+M** opens change porting. It finds in a file C the changes between an original A and its modified version B, even when the addresses differ. When it opens, C is the active tab, and A and B are the two tabs before it. The lists let you choose others and **A ⇄ B** swaps the references. **Try with an example** appears until three different tabs are chosen.

**Bytes** places the three files side by side, each at its own addresses. In C, an orange byte differs from A although B does not change it. **Changes** lists the differences from A to B with the best position found. **Positions in C** lists up to twelve locations for the displayed change. **F6** and **Shift+F6** step through the changes, **F4** and **Shift+F4** through the positions.

- **Apply to C** applies the displayed change, even if it adds or removes bytes. A and B are not modified. **Ctrl+Z** undoes it in tab C and the positions are recalculated. The file on disk only changes when you save.
- A confirmation is required if the value differs, if the location is ambiguous, uncertain, secondary or chosen by hand, or if the size of C changes.
- To set an address yourself, click a byte in pane C, or place the cursor in tab C and click **At the C cursor**.
- **Context ±** sets the number of neighboring bytes examined, from 4 to 128. Increase it to tell repeated passages apart. Reduce it if the surroundings have changed a lot in C.

| State | Meaning |
|---|---|
| Matches A | C contains the bytes from A and the context matches |
| Already changed | C already contains the bytes from B |
| Different value | The context matches, but the bytes differ from A and B |
| Ambiguous | The two best scores are five points apart or less |
| To check | The context is short or the score is below 85% |
| Not located | No convincing location |

Neighbors unchanged between A and B count for 80 points, and the exact presence of the bytes from A or B for 20. A score of 100% does not guarantee that the change will have the same effect: lengths, pointers and checksums are not recalculated. Each document is limited to 512 MiB and must be fully mapped. The list stops at 100,000 changes. Beyond 64 KiB, the search relies on short exact runs and can miss an approximate match.

## Three-way comparison

**Tools → Compare three documents** compares A, B and C at the same addresses, without realignment. The same panel is used for change porting: the first two buttons switch modes and keep the sources. Documents are read in blocks, with no size limit.

**Bytes** colors the versions that differ from the other two, or all three if there is no majority. `--` marks a missing byte. **Differences** and **Common blocks** list the ranges, up to 100,000 each. **F6** and **Shift+F6** step through the differences, **F4** and **Shift+F4** through the common blocks, and the range is selected in all three tabs. **Common blocks from** sets their minimum length.

Each A/B, A/C or B/C rate relates the bytes that are identical at the same address to the size of the larger document of the pair, rounded down. **Copy the difference** replaces the range in one version with the one from another, at the same address and without changing the size. **Ctrl+Z** undoes it in the modified tab. For shifted versions, use change porting or the binary comparison.

## Binary patches

In **File → Binary patches**, **Ctrl+Alt+I** prepares an [IPS](https://ipsy.readthedocs.io/en/latest/index.html) or [IPS32](https://pkg.go.dev/github.com/olsonb97/RomPatcher.go) patch. **Ctrl+Alt+D** compares a modified file of the same size with the active document and prepares only the ranges that differ. Check the destination name, the bytes before and after, and the change in size. The IPS format contains no hash that could authenticate the original file.

**Apply** modifies the document in memory. **Ctrl+Z** undoes all the ranges in one step. The file on disk only changes when you save. To share your current changes, export a patch before you save the document. The starting point is its last saved version, or the initial contents for an unnamed document.

The reader checks the signatures, addresses, lengths and end marker. It accepts repeats, successive writes to the same range and an optional final size. Extensions are padded with zeros. The data must be continuous. Records are limited to the first 16 MiB in IPS and the first 4 GiB in IPS32. The limit is 250,000 records or imported ranges. An error or a cancellation stops the preparation without changing the document.

## Checksums and hashes

**Ctrl+Alt+K** opens the calculations on the document, the selection, a region with inclusive bounds or UTF-8 text. **Exclude** accepts, for example, `0x10..0x13, 64, @82`. Addresses follow the displayed base, and the `@` prefix denotes a physical offset. The remaining bytes are read in order, skipping gaps and without counting nested exclusions twice. A single pass feeds all the checked calculations. You can cancel the read, then copy a result or the tab-separated table.

**Algorithms** groups 90 choices covering the [74 entries of the ImHex catalog](../imhex.md#analyse). Type a name or a family, for example `SHA-3`, `BLAKE2` or `Murmur`. **All** and **None** apply to the visible rows. **Common** restores the five initial choices. Modern checksums, CRCs and hashes sit alongside historical variants so that you can compare files with old references.

- **Seed** accepts a decimal or hexadecimal integer for xxHash, Jenkins3 and Murmur. Each variant uses the low-order bits that match its seed width.
- **SipHash-2-4** accepts 16 hexadecimal bytes. An empty field uses the public test key `00 01 … 0F`.
- **HMAC** offers SHA-256, SHA-384, SHA-512 and SHA3-256. Enter the key in UTF-8 or in hexadecimal. Keys are masked and excluded from profiles. **Clear**, loading a profile and closing the window all empty the fields.
- DEK, SuperFast, Jenkins3 and the two Murmur2 variants, marked ¹, keep the entire input in memory. For these five calculations, the limit is 16 MiB after exclusions. The other calculations process the data in blocks.

In **Parameters**, choose the precision of the sums, their initial value and the folding of carries. An incomplete last word is padded with zeros on the right in the stream, before the byte order is taken into account, as in [010 Editor](https://www.sweetscape.com/010editor/manual/CheckSum.htm). The additional CRC includes 15 profiles from the [RevEng CRC catalog](https://reveng.sourceforge.io/crc-catalogue/all.htm). You can change the parameters from 1 to 64 bits. Enter the direct polynomial without its highest-degree term, for example `0x1021` for CCITT.

**Remember** saves a named profile in `checksums.json` with the calculations, parameters, scope and exclusions. The contents of the free text and the results stay in memory. A change in the data or the parameters invalidates the table.

## Result tables

Frequencies and extracted strings share the same commands. Click a header to change the sort. **Columns** sets the order, width, visibility, number bases and precision of percentages. The **Rows** or **Cells** choice determines how you select with Shift and the arrows. Home, End and the page keys move the selection. **Ctrl+A** selects the visible table, **Ctrl+C** copies the values separated by tabs.

Right-click to copy a cell, a row, a column, the selection or the table. **Copy / CSV → Export as CSV** writes the displayed columns and the sorted rows in UTF-8 to a new file. The limit is 64 MiB. The text columns of extracted strings contain the previews as displayed.

**Import bookmarks** accepts CSV search results with `offset` and `length` as physical positions. For extracted strings, keep **Address** and **Bytes**. The address takes the target document's base into account, and the text of the **Preview** column provides the bookmark name. The import limit is 16 MiB and 50,000 bookmarks. An invalid range cancels the entire import.

## Frequency and entropy

**Ctrl+I** or **Tools → Frequency and entropy** opens the analysis of the active tab. You can recalculate on the selection and cancel without changing the document. An edit invalidates the statistics of the previous revision. In discontinuous images, only mapped bytes are counted.

The table sorts the values by byte or by frequency. Click a histogram bar to find its row. Click a row to go to the first matching byte. Hover over the Shannon curve to see the interval, the entropy and the proportions of zeros and printable ASCII. Click or drag to select the block in the grid.

**Settings** chooses the type of values and the inclusive bounds. **Per byte** restores the 256 values from 0 to 255. To analyze measurements, choose a signed or unsigned integer of 8, 16, 32 or 64 bits, or a float of 32 or 64 bits. Multibyte types offer both byte orders, with the tab's order as the default. Integer bounds also accept the `0x` prefix. For floats, the initial range goes from −1 to 1.

The histogram distributes the values into 1 to 4,096 bins. Floating-point intervals include their lower bound, and the last one also includes its upper bound. Values are read one after another without overlap, from the start of the selection or of each mapped region. The percentage is based on the values kept. Hover over the summary line to see out-of-range values, non-finite floats and incomplete bytes. **Recalculate on the same range** keeps the initial range after you move through the results.

The entropy and the **Summary** always cover the mapped bytes of the entire range. A block size of zero chooses the size automatically, starting from 64 bytes. The maximum of 1 to 262,144 blocks can increase the effective size. Each region requires at least one block. Projects keep the settings and the chosen view.

The summary distinguishes seven categories and gives the share of printable ASCII, from space to `~`. The markers show the minimum, the maximum and up to six local peaks and six local dips, ordered on screen by address. Marker selection favors the largest differences from the two direct neighbors. A plateau counts once, and comparisons stop at gaps. Click a marker to select its block. High entropy can come from compressed data or noise, among other causes, and is not enough to identify encryption.

### Byte maps

In **Ctrl+I → Maps**, the horizontal axis goes from `00` to `FF` on both maps. On **Byte pairs**, the vertical axis gives the next byte. On **Layered distribution**, it shows the position in the mapped data, divided from top to bottom into 256 slices. The lighter a cell is, the more frequent it is on the map. Hover over a point to read the number of occurrences and the address of the first example observed. Click to select the pair or the byte in the grid.

By default, the maps sample up to 65,536 positions in groups spread over the range. Each pair comes from two neighboring bytes in the same region. **All → Apply** uses the entire range, even if its size exceeds the limit. The linear filter smooths the display. **Nearest** keeps the pixels distinct. You can set the brightness and the filter without reading the source again. The counts remain those of the chosen sample.

## Status bar

Click the address to open **Go to**. In the text view, click the line or the column to enter coordinates starting from 1. Click the size of the document or of the selection to copy the number of bytes. Right-click for other number bases. The base address, the byte order, the grid format, markers A and B and the journal status are also interactive.

The text view gives access to the encoding, the tab width, the syntax and the line endings. Choosing **CRLF**, **LF**, **CR** or **NEL** affects what you type next. **Convert existing text** lets you transform the data already present. The syntax menu lets you correct the automatic detection. The built-in lexical highlighting remains available without a native grammar. It applies the rules of each language: in Markdown, headings, bold text, links, addresses, quotes and code blocks; in HTML and XML, tags and their attributes; elsewhere, keywords, types, constants, functions, strings and comments. To stay responsive, it examines the visible lines and a context limited to 1,024 visual lines and 262,144 columns. A very long comment that starts outside this context may be colored incorrectly.

## Printing and preview

**File → Print and preview…** opens a detachable window. It keeps a logical copy of the document, the selection, the base address and the date, including changes in memory. Switching tabs or continuing to edit leaves this preview intact. **Refresh from active tab** updates it. The printed grid shows the addresses, the bytes and the ASCII characters. Gaps are shown as `??`.

- In **Page setup**, choose the document or the selection, the A3, A4, Letter or Legal format, then the orientation. Set the Courier font from 5 to 24 points, in bold or italic, the bytes per line and the four margins in millimeters or inches. A message reports lines that are too wide.
- In **Header and footer**, use `{file}`, `{path}`, `{address}`, `{page}`, `{pages}`, `{date}` and `{time}`. Click a field to copy its code. An empty field frees the corresponding space on the page. Text that is too long is shortened in the middle. Characters missing from Windows-1252 are represented by their numeric reference in the preview and the PDF.
- The arrows and the page number let you browse the preview without loading the whole document. **Fit page** shows the entire page. The other zoom levels let you move around it with the mouse. **Pages** limits the output to an inclusive interval. The number in the footer remains that of the page in the document or the selection.
- **Copies** goes from 1 to 99. **Collate** gives, for example, pages 1, 2, 1, 2 for two copies of two pages. Without this option, the order is 1, 1, 2, 2. The limit per job is 4,096 pages, copies included, and 64 MiB of PDF.

**Save PDF…** saves a new file without overwriting. On Linux, **List printers** queries the configured CUPS service through `libcups.so.2`. Choose the queue, then click **Print** to send it the PDF. You can still cancel while the pages are being prepared. Once sent, the job is managed by CUPS. On Windows and on computers without CUPS, open the PDF in a reader to print it.

## External programs

**Tools → External programs…** opens the list in a detachable window. Click **New**, give the program a name and choose the absolute path of its executable. On Windows, choose an `.exe` file. The working folder is optional. Without one, the program inherits HexaForge's current folder.

Enter **one argument per line**. A path with spaces remains a single argument. Any quotes you type are passed literally. The buttons below the text add a code on a new line.

| Code | Value passed |
|---|---|
| `%f` | Path of the file associated with the active tab, empty for a document without a file. |
| `%c` | Cursor position. |
| `%s` | Start of the continuous selection, empty if there is no selection. |
| `%z` | Length of the selection in bytes, zero if there is no selection. |
| `%%` | Literal `%` sign. |

Positions are physical by default. **Add the base address to offsets** uses the displayed address for `%c` and `%s`. **Hexadecimal values** adds the `0x` prefix to positions and lengths. For example, to pass a path and two options, enter three lines.

```text
%f
--offset=%s
--length=%z
```

Check the executable and the preview before you click **Run**. HexaForge uses the chosen program directly and passes it the arguments shown. The external application reads the file on disk, and changes in memory stay in HexaForge. **Save** keeps the list in `programs.json`. **Restore list** discards unsaved configuration changes. Opening the window and importing preferences do not run any program.

## Splitting and combining

**File → Split and combine…** opens an independent window. In **Split**, choose the active tab to include changes in memory, or a file on disk to use its saved bytes. The source must be continuous and not empty.

Choose a preset or enter a size in bytes, for example `512 KiB`, `1.5 MiB` or `4 GiB - 1`. The preview shows the number of parts and the size of the last one. The output folder must be new. The files are numbered in order, starting from `part.001`, with more digits if necessary. An operation accepts up to 10,000 parts.

**Load these parts for combining** fills the list with the result of the split. You can also use **Combine → Add…** with other files. Select a row, then **Move up** or **Move down** to change the order. **Remove** and **Clear** only change the list. Specify a new destination file and click **Combine**.

Writes take place in the background in blocks of up to 1 MiB. The result appears once the operation is finished. A cancellation or an error discards the temporary copy. An existing destination is rejected.

## Overwriting and deleting a file

On Linux and Windows, first close the tabs that use the file. Open **File → Overwrite and delete a file…** and choose a regular, writable file. The tool starts with an empty path. It rejects folders, symbolic links and files that have several names on the disk.

Click **Check file…**. Check the path, the size and the mode, then type the exact name, including the extension. **Back** still lets you change the file. **Erase permanently** starts an irreversible operation, with no trash and no undo. The file stays open between the check and the confirmation. If another program modifies or replaces it, start the check again.

HexaForge fills the file with zeros, synchronizes the writes and reads each block back before deleting it. **Quick mode** skips the verification. If the verification fails, the file stays on the disk, but its contents have already been overwritten. On Linux, the lock is advisory. Close any other software that might write to the file during the operation.

**Important limitation** — The verification checks the bytes visible to the system. Copies may remain on an SSD, in blocks retained by the file system, in snapshots or in backups. The [GNU Coreutils manual on the limits of overwriting](https://www.gnu.org/software/coreutils/manual/coreutils.pdf#page=141) describes these cases in detail.

## Transfers and formats

In the status bar, **System** opens the same selector as **Edit → Clipboard**. The editor's copy, cut, paste, formatted copy and paste special commands use the chosen slot. Small input fields keep the system clipboard. At startup, the selection returns to **System**. Only the settings are kept in `clipboard.json`.

- The nine internal slots keep the bytes by reference. **Ctrl+C** then **Ctrl+V** in the grid lets you move several GiB without converting them to text. You are notified if the source is closed or modified. An external write to a file that is still referenced can prevent pasting or saving.
- Text conversions of the internal slots are limited to 32 MiB of input and of output. The text view re-encodes pasted content to the destination encoding.
- On Linux, the **Primary selection and middle click** option makes the text selected with the mouse available to other applications. It is off by default. A middle click interprets the text in the column you target, independently of the active slot.

**Edit → Copy as** and **File → Export → Export to format** share a 384-byte preview. Choose the selection, the active byte or the entire document. The export processes the source in blocks and keeps the previous file if you cancel. The start of the views can be a custom address. The width, spacing, case and LF or CRLF line endings are remembered per format in `transfer.json`.

- Copy offers the address, the bytes in hexadecimal, decimal or binary, printable ASCII, an escaped string, UTF-8, UTF-16 LE or BE text and Latin-1. Decoding replaces invalid sequences. A null character requires an escaped copy or an export.
- The text, HTML and RTF views place addresses, values and characters side by side. The byte arrays cover C, C++, Java, Python, C#, JavaScript, Rust, Lua, Go, Crystal, Swift and Pascal.
- **File → Import text data** opens the decoded bytes in a new editable tab. Import and paste special detect a C or Java array and show the bytes before you confirm. They accept a single byte array declaration, with or without comments, or values in braces with a manual choice of language. The values range from −128 to 255. Expressions, and declared sizes that differ from the number of values, are rejected. These two commands also read hexadecimal, decimal, binary, UTF-8 text, [Base64](https://www.rfc-editor.org/rfc/rfc4648.html) and [UUencode](https://linux.die.net/man/5/uuencode). The maximum size of the input text or of the formatted copy is 32 MiB. Text output to a file does not have this limit.
- **Paste special → Limit to selection** overwrites only the bytes that fit in the range. If the data is shorter, the last bytes stay in place. For a single byte, choose to apply it once or to fill the selection. The choice can be remembered and changed in this dialog.
- **Edit → Transfer range** lets you choose two tabs, swap their roles and adjust the ranges independently. Insertion goes before or after the destination range. Replacement can change its size. Overwriting starts at its first byte and stays within the document. A single undo in the destination is enough, even after the source is closed.

## String extraction

**Ctrl+Shift+F** opens the **Strings** panel. Choose the encoding and the minimum length in characters, then **Extract**. **NUL-terminated** requires a null terminator without including it in the selection. **Classes** sets letters and accents, numbers, punctuation marks, symbols, spaces, tabs and line breaks. Disjoint regions are examined separately. For the UTF-16 and UTF-32 encodings, the first unit starts at the beginning of the range or of the region.

The filter is a regular expression applied to the entire string. For example, `Capteur .*` selects the names that start with this prefix. The analysis keeps 10,000 rows by default, 100,000 at most, and counts the results that follow. With a filter, strings larger than 1 MiB once decoded to UTF-8 are reported and ignored.

Click the address or the text to select the string in the document. **Copy entire string** reads the full text again, up to 16 MiB. **Copy demangled symbol** uses the [symbol decoder](#converters) for Itanium and MSVC C++, Rust and D names of up to 4,096 bytes. A change to the document invalidates the results.

## Regular expressions

**Ctrl+Alt+F** or the `.*` button in the search bar offers a binary **Bytes** mode and seven encodings. **From selection** escapes the selected content so that you can search for it literally. Binary mode accepts arbitrary bytes with `\xFF`. For character captures and Unicode conversions, choose an encoding that matches the data. The options control case, line anchors and whether the dot matches line breaks.

**Replace** turns on the preview. The pattern `(?P<name>Sensor) ([0-9]+)` and the replacement `\U${name}\E-$2` turn `Sensor 02` into `SENSOR-02`. The replacement template accepts `$0`, `$1`, `\1`, `${name}`, `$$`, `\n`, `\r`, `\t`, `\x00`, `\U…\E`, `\L…\E`, `\u` and `\l`. An empty replacement value deletes the match. Clicking a result, **F3** and **Shift+F3** move the selection. All substitutions in a batch share the same undo operation.

The engine works on a contiguous range of up to 64 MiB, before and after decoding. The replacement values are limited to 64 MiB in total. Beyond 100,000 results, **Replace all** is disabled to avoid partial processing. You can still search larger ranges with the standard block-based search.

**Wildcards** treats `?` as one byte in binary mode and one character in text mode. `*` covers from zero up to the configured limit, between 1 and 4,096 units. For the literal characters, use `\?` and `\*`. For example, the pattern `Sensor ?? - P*re` finds `Sensor 04 - Pressure`.

## Search and replace

Results from standard replacement and from regular expressions have check boxes. Choose the matches one by one or with **Select all**, **Uncheck all** and **Invert**. Filtering happens before overlaps are resolved. Running a search again resets this choice. You cannot run a batch replacement from a truncated list.


**Options** can allow 010 Editor type suffixes. By default, `453f,h` stands for two bytes, `0x100,i32` for a signed integer, `42,ui16` for an unsigned integer, `2.5,f` for a single-precision float and `2.5,lf` for a double. Integers accept 8, 16, 32 and 64 bits. The suffixes `,a`, `,u`, `,e` and `,s` select Latin-1, UTF-16 in the document's byte order, EBCDIC IBM 037 or the current encoding. Turn suffixes off to search for one of these string endings literally.

The preview shows the first 32 bytes of converted patterns of up to 4,096 UTF-8 bytes, along with nibble wildcards. For floats, **Tolerance** defines an inclusive absolute interval. Zero requires an exact bit match.

- **Hex** accepts `DE AD ?? ?F 3?`, sequences without spaces and mixed expressions such as `"PK" 03 04 u16le(20)`. Each `?` replaces one nibble. The types `u8`, `i16`, `u32`, `i64` and their signed or unsigned variants, as well as `f16`, `f32` and `f64`, accept the suffixes `be` and `le`.
- **Text** supports UTF-8, UTF-16 LE or BE, Latin-1 and the 31 code pages of the text view. Direct search compares the encoded bytes. Expressions in text mode enforce character boundaries. The options let you ignore ASCII case or reuse the selected bytes as the pattern.
- **Options** offers search as you type after a pause of 220 ms. Choose the direction and whether to start at the cursor or at the end of the scope. Turn off wrapping to stop navigation at the first or last result. The original selection stays fixed until you turn it off or the document is modified.
- **Similarity** also finds approximate matches, from 50 to 100% identical bytes, in hexadecimal and in text. Full wildcards do not count and a partly masked byte counts as one. A match has the length of the pattern: an internal insertion is not realigned. **By score** ranks the 4,096 best results, which **F3** steps through in that order from the best one. **By address** shows the whole list. At 100%, only the exact pattern is found. The setting also applies to the search in several files, where batch replacement requires 100%.
- **Whole words** treats Unicode letters and digits and the underscore as word characters. This option takes neighboring characters into account, even outside the selection.
- **Count only** computes the total without keeping a list of addresses. The optional limit keeps the first rows in file order, shows the total and also applies to the export. A full search remains the initial setting.
- **Number** searches for the exact representation or an inclusive interval such as `-100..42`. Integers cover 8 to 64 bits, floats 32 and 64 bits. The byte order is shared with the inspector. Alignment is measured from address zero, even within a selection.
- **Replace** uses the same format, without wildcards or intervals. An empty value deletes the match. The modified range is selected and the edit can be undone. **Then previous** and **Then next** replace the active match and search again in the chosen direction. **Pad with zeros** keeps the width of the pattern and rejects data that is too long.
- **Replace all** processes the checked rows of the complete list for the document or the original selection. If matches overlap, the direction chosen in **Options** determines which ones are kept. A panel compares the old and new addresses and values. A click goes to the resulting range and **Ctrl+Z** undoes the whole batch. If a list is truncated, search again without a limit before this operation.
- **Export** writes all pages as CSV, TSV or JSON, with the rank, the decimal address, the hexadecimal address and the length in bytes. The hexadecimal address is a string so that it stays exact beyond 53 bits.

### Groups and history

In the **Ctrl+F** bar, **History** runs a query again with its options and byte order. A remembered replacement still has to be confirmed. The cross forgets an entry and **Clear history** empties the list. The last 32 distinct queries of each document stay in memory, within a combined limit of 8 MiB.

In **Occurrences**, **Keep** creates a group. **Groups** lets you compare up to eight lists, choose their colors, hide a highlight or collapse a map. The bars represent the number of match starts per portion of the document. The white line marks the current match. Click the map to go to the nearest result. Click the pattern to restore its list, position and checked boxes without reading the file again. Any change to the document removes the groups and releases the original selection of the remembered queries.

### Actions on results

The **Actions** menu offers three commands for standard searches, regular expressions and variable-length wildcards. They take the whole list into account, even rows unchecked for a replacement.

- **Create a highlight rule** keeps the pattern active in the grid and in the text view. The rule is recomputed after changes, across the document or between the physical addresses of the original selection. **Ctrl+F → Options → Highlight rules** lets you name, color, disable or remove the rules of the tab, up to 16. They stay in memory.
- **Create a bookmark per result** uses the ranges of the displayed list across all pages. A bookmark cannot be empty. If the total would exceed 50,000 bookmarks, none is added. The saved names show the rank and the address.
- **Delete lines…** keeps either the lines with a result or the lines without one, as you choose. The command requires a complete list and valid text in the indicated encoding. A match that spans several lines marks them all. Filtering respects the limits of the original selection, the CR, LF, CRLF and NEL separators, and the byte order mark. The operation is limited to 100,000 deletion blocks and can be undone with **Ctrl+Z**.

### Searching in a template

In **Structure** (**Ctrl+T**), the filter covers names, paths, values, types and comments. As you type, choose one of these categories or keep **All**. **Aa** makes the search case-sensitive. In **All** mode, `Largeur=16` or `BMP.DIB.Largeur=16` requires the exact name or path and the exact displayed value. To search for an equals sign literally, choose a category. **Enter**, **Prev.** and **Next** select the bytes of the field and change pages if necessary.

### Searching in several files

**Search → Find in files** accepts hexadecimal patterns, text and numeric values. Choose the open tabs, the active project or a folder. Open tabs are read with their changes, even when they are also part of a folder. Masks such as `*.bin;*.dat;!copy*` apply to the name and ignore case. `?` replaces one character, `*` a run of characters and `!` excludes a mask.

Recursion and link following are independent. Links are not followed by default. Project folders keep their own masks and recursion limits. The scan refuses to go beyond 100,000 entries and 20,000 files. The list keeps up to one million addresses in total. **Count only** computes the totals without an address index. Unreadable files are reported, even if files without results are hidden.

The left column groups the results by file. Click an address on the right to open the document at the match. The CSV contains the absolute paths, the totals, the decimal physical addresses, the size and the errors for each file. An imported CSV lets you navigate to these addresses without running a new search. Paths are opened only on request. Results from a tab without a path cannot be used to reopen it from a CSV.

**Replace → Preview batch…** shows the first location, the bytes before and after, the number of non-overlapping replacements and the size change for each file. An empty value deletes the matches. The batch requires a complete search performed in this window. It accepts up to 128 files with results, excluding mapped images. Uncheck the files you want to exclude before applying.

Applying the batch prepares a single undoable operation per tab and leaves the files on disk intact until you save. The summary reports skipped operations, for example if a file has changed since the search. **Restore batch** undoes each replacement that is still active in its tab. A later change or closing the tab prevents this restoration. If the file has already been saved, save it again after restoring to bring back its content on disk. Closing the summary leaves the individual histories accessible with **Ctrl+Z**.

### Color rules

**View → Color rules** lets you name, enable and order rules. Each pattern has its own color. The first condition that is met wins. The presets cover zeros, control characters, non-ASCII, alphanumerics and line endings.

- An **Expression** evaluates the byte `value` and its physical address `offset`. For example, `value >= 0x80 && (offset & 1) == 0` colors non-ASCII bytes at even addresses. Integers, comparisons, logical operators and bitwise operations are available. An invalid calculation skips the byte.
- The other patterns cover byte sequences with wildcards, 16-bit LE or BE words, inclusive byte intervals, UTF-8 text and byte regular expressions. These patterns are re-evaluated in the background. Regexes have the same limits of 64 MiB and 100,000 results. Each set accepts 24 rules and 48 patterns in total, of which 16 can require a search.
- **This tab** keeps the settings in memory. **This file** writes the path and the rules to `profiles.json`. **Inherit from profile** removes this customization. In the profiles (**Ctrl+Alt+E**), enable **Color rules** to define the settings inherited according to name masks.

### Text minimap and visualization

**Ctrl+Shift+M** also shows a minimap in the text view. It shows the visible area, the syntax highlighting and the color rules. Click or drag to move the cursor. The preview samples long documents over at most 512 lines. Folded lines remain represented.

**Tools → Visualize bytes** opens a view that is independent of the minimap. Adjust the columns, the color mode, the palette, the contrast and the brightness. The wheel scrolls the view. Auto-scrolling accepts a positive or negative speed in rows per second. The view opens in its own window. Click a point to select its bytes, including RGB565 and RGBA8 groups.

### Constant catalogs

**Search → Find constants** recognizes the headers collected in [the built-in catalog](../../examples/constantes/formats.json). **Catalogs…** lets you choose several JSON files. Each one contains a group or a list of groups. Here is an example of a group.

```json
{"name":"Measurements","values":[{"name":"Speed","value":"u16le(513) 3?","desc":"Value followed by an indicator"}]}
```

The pattern accepts hexadecimal bytes, wildcards, quoted text and typed values. The `desc` field is optional. Alignment starts at physical address zero. The checked selection stays fixed while you navigate. Filter by group, name, description or bytes actually read, then click a row to select the range. The export contains the filtered rows.

Catalogs are limited to 4 MiB and 4,096 patterns in total. The panel reports any partial list at the limit of 100,000 results or 8 MiB of recognized bytes.

## Diagnostic log

**Window → Diagnostic log** shows the last 512 events of the session, most recent first. Each line shows the time since launch, the severity, the component and the message. The log includes file openings, commands, notifications and task results, among others. It is separate from the document recovery journal.

Click **Error** to isolate errors, then **Warning** to include warnings as well. **All** turns the four levels back on. The search filters components and messages and ignores case. Click a line to read its details and copy it. A message is limited to 4,096 bytes. The history may contain local paths. It stays in memory and **Clear log** empties it for all levels.

On Windows and Linux, the banner shows the resident memory of the process and its peak. CPU usage appears after two measurements, as a percentage of the capacity of the processors available to HexaForge. The window refreshes the counters once per second as long as it stays open. A dash means that a value is unavailable.

## Background tasks

**Ctrl+Shift+J**, **Window → Background tasks** or the **Tasks** button in the status bar shows the running jobs and the last 32 results of the session. The list shows the duration, the progress and the cancellation requests. Hover over a failure to read the diagnostic. A long operation reports its completion in the status bar. Clearing the results keeps the running jobs. This history stays in memory.

Closing waits for writes, the project save and the preparation of changes in progress. A read-only search or analysis can be interrupted when you quit.

## Markdown report

**File → Export → Markdown report** writes a `.md` file from the active revision. The full path is optional. You can include the visible bookmarks with their notes, the fields and diagnostics of an up-to-date template, the mapped regions of an import or the differences since the last save. The background export can be canceled.

The before/after comparison covers the same physical offsets. An insertion can therefore make differences appear all the way to the end of the file. The report shows 1 to 64 bytes per range, the first 10,000 ranges and the total. Values are written in plain text. The text of bookmarks and fields is escaped so that it does not become links or tags.

## Disks and volumes

**File → Disks and volumes…** or **Ctrl+P** then `disks` opens a detachable window. You can place it on another screen and keep the grid on the first one.

**Active document** lets you create a raw image of the file, the selection or a range. **Entire document** and **Selection** fill in both fields. Enter the start and length in bytes or in sectors, counting from zero. The preview shows the physical addresses of the first and last bytes included. When a range does not fall on whole sectors, switching to sectors requires you to enter its bounds again.

To try this without opening a device, open an image file, enter `1` and `3` in **Sectors** mode, choose a new name, then click **Create image**. With 512-byte sectors, the resulting file contains 1,536 bytes, from `0x200` to `0x7FF` inclusive. The image keeps the version of the document displayed when the copy starts, including changes in memory. The copy runs in the background. An existing file, a gap, a read error or a cancellation prevents the destination from being published. The image contains no added header and no session metadata.

**Devices → List devices** queries the system data on request. The permissions remain those of the session. On Linux, HexaForge uses [lsblk](https://man7.org/linux/man-pages/man8/lsblk.8.html) with support for `--properties-by udev`. On Windows, it uses the PowerShell commands [Get-Disk](https://learn.microsoft.com/en-us/powershell/module/storage/get-disk), [Get-Partition](https://learn.microsoft.com/en-us/powershell/module/storage/get-partition) and [Get-Volume](https://learn.microsoft.com/en-us/powershell/module/storage/get-volume). A Windows partition is read at its offset on the physical disk. Actual access is checked when the device is opened.

**Access rights** explains what direct reading requires on the current system. On Linux, the window distinguishes the effective user from `root` and checks the [effective read permission](https://man7.org/linux/man-pages/man2/access.2.html) of each identified device. On Windows, it shows the [process elevation](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-token_elevation). Opening the [physical disk](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew#physical-disks-and-volumes) requires administrator rights, including for a partition read through that disk. The mention of [Restart as Administrator in 010 Editor](https://www.sweetscape.com/010editor/manual/EditingDrives.htm) is a reference point for users of that editor. HexaForge does not request any elevation.

**Read access denied** indicates a permissions problem. **Device unavailable** means that the device is missing or that its identity could not be confirmed. Use **Refresh** after a change, or open an image that you have access to.

**Open read-only** checks the selected device again, then opens a tab with no writing and no saving in place. Navigation uses the logical sector of the device. For a consistent image, use a stable source and choose a separate destination device. Live reading does not freeze the changes of a mounted disk. Errors from unreadable sectors are kept in the grid.

The panel shows the available information about the file system, the volume identifier, the disk serial number, the size and the geometry. For recognized [FAT](https://wiki.osdev.org/FAT), [exFAT](https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification) and [NTFS](https://wiki.osdev.org/NTFS) boot sectors, it adds the cluster size and the volume serial number. The tracks and cylinders derived from the boot sector fields describe the geometry declared by the formatting.

## Test process memory

**File → Test process memory…** opens the map of the regions published by a test program. Each read creates a read-only snapshot. The map shows the PID, the system, the architecture, the modules, the sizes and the declared permissions. Even if the region has the `w` permission, no change goes back to the program.

### Trying a snapshot

In the window, click **Open snapshot…** and choose [station.hfproc](../../examples/sources/station.hfproc). The following command opens the same map and selects the fifteen bytes of the measurements.

```sh
./target/release/hexaforge --process examples/sources/station.hfproc -select:43:15
```

1. The six regions contain 59 readable bytes. **Heap** leaves two rows. Access to the reserved area is denied. Check **Readable** to keep only **Mesures**.
2. Click **Mesures**. The process address `0x100002000` corresponds to the local position `0x2B`. Local positions start at zero. One unmapped byte separates two distant regions. The grid distinguishes this gap, a read error and a denied read from a byte whose value is zero.
3. Choose **Local** and enter `0x2B` and `0x2F`. The end is included. The module filter accepts part of the name and ignores case. The filters limit the list and the exports. The grid keeps its positions.
4. **Filtered snapshot…** keeps the properties and process addresses of the five selected bytes. When you reopen it, the local positions are recomputed. **Raw image…** concatenates the readable ranges in ascending address order, with no header or padding. Both exports require a new file and exclude unreadable ranges.

The [regions.bt](../../examples/models/regions.bt) template displays the mappings in the console. [The 010 functions](templates.md#test-memory-regions) are limited to the analysis range.

### Publishing on Linux

In a first terminal, start the [demonstration program](../../crates/app/examples/processus.rs) with `cargo run --locked -p hexaforge --example processus -- --publish`. In a second one, run `./target/release/hexaforge --process 'Station 01'` or use the PID shown. A second instance of the program can be reached by its own PID. **New snapshot** opens a new tab. The Enter key in the first terminal stops the publication, which expires after five minutes. Snapshots that are already open remain available.

The program chooses the only regions that it transmits. HexaForge checks the account and PID of its peer on a private Unix socket. The program receives no address to read. An application that does not publish remains inaccessible. On all systems, the command `cargo run --locked -p hexaforge --example processus -- --output essai.hfproc` creates an offline example. **Reload file** loads the snapshot from disk again.

### Snapshot format

A UTF-8 JSON line terminated by LF describes the `hexaforge-process-1` format, the PID, the name, the system, the architecture and the regions sorted by ascending address. Each region has a name, an optional module, a type (`heap`, `module`, `stack` or `data`), an address, a positive size, permissions in `rwx` format with dashes for missing permissions, and a state. Only regions in the `data` state provide bytes after the line, in map order. The `denied` and `error` states reserve their place in the grid. The limits are 1 MiB for the line, 4,096 regions, 32 MiB of data and 256 MiB of local positions, separators included. Overlaps, address overflows and missing or excess data abort the opening.

## Remote files

**File → Remote file over SSH / SFTP…** or **Ctrl+P** then `sftp` opens a detachable window. Turn on [online services](#online-services) and enter a host already verified in [OpenSSH](https://man.openbsd.org/ssh). You can also enter an alias from your [SSH configuration](https://man.openbsd.org/ssh_config). Leave the user and port fields empty to keep its values. The `ssh` client must be available on the system and able to connect without a prompt. HexaForge does not ask for any password. The connection uses the system's SSH settings, independently of the application's HTTP proxy.

- **Browse with SFTP** opens the folder you entered, or your remote home directory if the field is empty. Click **Browse**, filter the names, then double-click a folder or a file. **Open copy** reads the selected file. Names must be in UTF-8. The list accepts up to 10,000 entries and 8 MiB of responses. The client uses [SFTP v3](https://www.openssh.org/txt/draft-ietf-secsh-filexfer-02.txt) and checks the size, the type and the modification date when it is provided.
- **Direct SSH read** accepts an exact path on a POSIX server that has `wc` and `cat`. Special characters in the path stay literal. The transfer must provide exactly the announced number of bytes. A content change that keeps the same size can go unnoticed.

Each operation opens a connection on demand. Only regular files of up to 512 MiB are accepted. Symbolic links shown in the list are disabled. After 30 seconds without progress, on an error or if you cancel, the incomplete copy is discarded. Beyond 8 MiB, the transfer uses a local temporary file. The tab shows the file name and the host as read-only. **Save as…** creates a local copy. HexaForge does not send any changes back to the server.

## GDB Server

**File → Source → GDB register monitor…** shows the general registers of an authorized development target that is already stopped on a local GDB server. **Offline** mode blocks the connection. The server must be dedicated to this test. **Depending on the server configuration, disconnecting may terminate the target program.**

1. To try it with synthetic data, run `python3 examples/sources/registres.py` in the repository. The [station](../../examples/sources/registres.py) shows its local port. It does not start any other program.
2. Enter this port and click **Connect**. The window shows the time of the read, the stop signal and the size of the block. The first four bytes of the example are `48 46 53 54`.
3. Click **Read registers again** or check **Every second**. Bytes that changed since the previous read change color. The counter in the example advances at position 4.
4. Click **Freeze in a tab**. The read-only copy keeps the chosen read. **Save as…** lets you create a complete file without writing to the target. If the server declares unavailable registers, their bytes appear as `??`. The copy keeps these errors and raw export is disabled.
5. **Disconnect** stops the monitoring and leaves the last read marked as such. Closing the window or going offline also cuts the link. Stop the station with **Ctrl+C** in the terminal.

The TCP connection is limited to `127.0.0.1` and the port you enter. The client uses the `?` and `g` packets of the GDB remote protocol in all-stop mode with acknowledgments. It verifies the checksum and reads up to 64 KiB of registers in the target's byte order. Positions correspond to the transmitted register block. HexaForge neither starts nor resumes execution, and sends no command to modify or read the process memory.

## UDP reception

**File → Source → Receive UDP…** or **Ctrl+P** then `udp` opens the detachable window. Turn on [online services](#online-services), then click **Listen**. The suggested address, `127.0.0.1`, receives only messages from this machine. Port `0` asks the system to choose a free port. The assigned number appears at the top of the window.

For another interface, enter its local IPv4 or IPv6 address and confirm reception from other machines. Wildcard addresses are rejected. HexaForge does not reply to datagrams. Their delivery and order are not guaranteed.

The list keeps the last 512 messages within a limit of 8 MiB. Each row shows the UTC time of reception, the size and the source address. The counter shows the number of messages kept out of the number received since the start or the last clearing. Click to see the first bytes. A double-click opens an independent read-only copy, even for an empty message.

**Stop** or going offline releases the port and keeps the list. Listening again or closing the window clears the list. Copies already open in the editor remain available.

## Serial console

Open **File → Source → Serial console…** or type `serial console` in **Ctrl+P**. The window can move to another screen. No port is opened at startup.

1. To try the console without hardware, keep **Local loopback** (`loop`) and click **Connect**. Everything you send comes back unchanged. The simulation uses no device and simulates neither timing nor transmission errors.
2. Enter a line of UTF-8 text, or check **Hex input** and enter `48 46 00 FF`. If needed, choose **LF**, **CR** or **CRLF**. **Enter** or **Send** transmits the message, limited to 4,096 bytes including the line ending. The **EOT**, **ETX** and **SUB** buttons each send a single byte directly: `04`, `03` and `1A` respectively.
3. The **TX** lines show the data sent, the **RX** lines the data received. **Hexadecimal** changes only the display. Turn off **Auto-scroll** to read back through the exchanges. The history keeps the last 512 KiB within a limit of 4,096 lines. A counter shows the volume removed. **Clear** empties the history and resets the counters to zero.
4. **Open received bytes** creates a copy of the RX bytes still present in a read-only tab. Disconnecting and clearing the console leave the copy intact.

For real hardware, click **Detect ports** then **Choose…**, or enter the local name, for example `COM12` on Windows or `/dev/ttyUSB0` on Linux. Set the baud rate, the 5 to 8 data bits, the parity, the stop bits and the **RTS/CTS** flow control before you click **Connect**. The initial setting is 115,200 baud, 8 bits, no parity, one stop bit. With 5 data bits, the choices are 1 or 1.5 stop bits. With 6 to 8 bits, choose 1 or 2. The modes depend on the [Windows](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-dcb) or [Linux](https://man7.org/linux/man-pages/man3/termios.3.html) driver.

Opening the port can reset some devices. Messages are sent in order and the queue accepts 32 messages. **Disconnect** and closing the window interrupt the exchanges. Pending bytes may be lost. A successful connection starts a new history. On Linux, `python3 tools/test-serie-wine.py` checks the Windows path with a pseudo-terminal connected to a temporary COM port in an isolated Wine profile.

## Command source

**File → Source → Command source…** opens a local copy of data provided by programs of your choice. The programs run with your permissions and their behavior depends on their own code. Check the path of each executable and its arguments. The commands of this tab are neither saved in the profile nor restored at startup.

To try it with five bytes, go to the root of the repository and create a new demonstration folder. The command refuses to reuse an existing folder.

```sh
python3 examples/sources/station.py essai-station init
./target/release/hexaforge --wayland
```

1. Enter `Station` as the name and `python3 examples/sources/station.py essai-station` as the **Shared program**. Relative paths in the arguments start from the folder where HexaForge was launched. If necessary, use absolute paths in quotes. On Windows, enter the path of `python.exe`.
2. Click **Sample commands**. For viewing only, clear the three optional lines. Click **Review commands…** then **Read into a new tab**. You should see `48 46 01 D7 00`.
3. If you kept the five commands, replace `D7` with `E1` at address 3. **Ctrl+S** opens the summary. Only **Confirm write** transmits the changes. After the data is read back, `essai-station/station.hfm` contains `48 46 01 E1 00`.

| Line | Sample command | Contract |
|---|---|---|
| Size | `size` | Return the decimal number of bytes on standard output. |
| Read | `read {address} {size}` | Return exactly the requested bytes on standard output. |
| Write | `write {address} {size}` | Read the raw bytes from standard input. Without this command, the tab stays read-only. |
| Resize | `resize {size}` | Adjust the total length. Without this command, the size stays fixed. |
| Save | `save` | Commit the changes after the last block if the program requires it. |

Leave **Shared program** empty to enter independent commands. Quotes group arguments. HexaForge starts the executable directly, without interpreting shell redirections or variables. Addresses start at zero. Both values are decimal. Each command must finish with exit code zero within 12 seconds. Only the size and read commands return data on standard output.

HexaForge limits the copy to 64 MiB and blocks to 1 MiB. It reads the source again before sending and refuses to write if the source has changed. It first enlarges the source if necessary, writes the modified ranges, reduces the size last, runs the save command if there is one, then verifies the entire result. Another program can still interfere during this operation. **An interruption or an error can leave partial changes on the external source.** Reopen it to check its state. **Ctrl+Z** and **Ctrl+Y** act only on the copy in the editor.

**Save as…** creates a regular file and detaches the commands from this tab. Saving all tabs and closing also offer a local destination if the copy has changed. They do not trigger the write commands.

### Fixed-size writes

The two tests below use **Command source**. Choose a new folder for each one. Devices opened with **Disks and volumes** and snapshots from **Test process memory** remain read-only. The device test uses a regular image. The in-memory test program modifies only its own measurement array.

| Target | Setup from the repository | Shared program | Byte to test |
|---|---|---|---|
| [Fixed image](../../examples/sources/station.py) of 512 bytes | `python3 examples/sources/station.py essai-image init-fixed` | `python3 examples/sources/station.py essai-image fixed` | `0x1FF` in `station.img` |
| [In-memory array](../../examples/sources/memoire.py) of 16 bytes on Unix | `python3 examples/sources/memoire.py essai-ram serve --write` in another terminal | `python3 examples/sources/memoire.py essai-ram` | `0x0F` in the array |

Enter a name and the shared program, then click **Fixed-size example**. The form fills in only the size, read and overwrite commands. Review the commands, then open the copy. Insertions and deletions are not allowed. Replace the last byte with `E1`. **Ctrl+S** presents the write for you to confirm. Both programs protect their first four bytes and refuse out-of-bounds or incomplete writes.

**The external write cannot be undone.** After confirmation and read-back, **Ctrl+Z** restores the last byte in the editor. Reopen the source in a new tab to find `E1` there. The image file persists. The array disappears when you press Enter in the program's terminal or after five minutes. Without `--write`, the in-memory program refuses all writes, even if a write command is configured. For a read-only copy, also leave the **Write** line empty.

## Receiving templates locally

Open `examples/catalogue/thermo.hfm`, then **File → Source → Local interface…** or search for `local interface` with **Ctrl+P**. **Offline** mode blocks activation. If you choose another mode in **Service settings…**, reception stays off until you click **Enable for this session**.

Click **Copy connection** and run the supplied Python client from the repository.

```sh
python3 tools/envoyer-modele.py examples/models/transfert.hexpat
```

Paste the connection at the hidden prompt. It contains a temporary port on `127.0.0.1` and a session token. Keep this value private, including in the clipboard history. Without a file, the client simply shows the available commands.

Check the received text in the window. **Deny** makes room for the next proposal. **Open without running** places the text in a new unsaved Pattern tab and turns off **Auto**. Check the target `thermo.hfm` and press **F5** to read the measurement. The console shows `Température · 21.5 °C`. **Stop**, closing the window or going offline deletes any pending proposal and revokes the connection. Tabs that are already open remain available.

## Command-line MCP server

The server starts only with `--mcp`, with no graphical interface and no network port. The client communicates through standard input and output. Standard error shows the name and version announced by the client, the protocol selected and the number of shared sources. Close the input to end the session.

```sh
hexaforge --mcp --share-read examples/catalogue/thermo.hfm \
  --allow-patterns examples/catalogue/thermo.hfm < examples/mcp/station.jsonl
```

This example session reads five bytes, applies the `transfert.hexpat` template included in the request and returns the raw measurement `215` and its conversion to degrees. Remove `--allow-patterns` and its path to check that reading is still possible and that execution is refused.

By default, no source is shared. Repeat `--share-read PATH` to open up to 16 regular files as read-only. The first source is active. Each `--allow-patterns PATH` must repeat exactly a path that is already shared. This permission allows the client to submit its own standalone Pattern templates on that file only, without further confirmation. The templates have no access to the other sources, included files, network services or native functions. Results stay separate for each source. See the [seven tools and their limits](../imhex.md#interfaces).

## Files and history

**Ctrl+Alt+Y** or **File → Source → Follow file changes** monitors a local file as read-only. The size, the modification date and, on Unix, the identity of the file are checked every second. HexaForge reopens the file after it detects a change and reports interruptions. Monitoring resumes if the path becomes available again. You can turn it on in a tab without edit history, so that undo and redo steps are preserved. **Stop following** restores the original permissions. A change that keeps the same metadata can go unnoticed.


**Tools → General settings → Files and templates → Opening** chooses between direct page access, a full copy in memory or loading into memory below an inclusive size threshold. Direct access is the initial setting. The copy into memory can be canceled, and direct access is kept if you cancel. The separate setting for changes on opening lets you start in read-only mode. Changes stay local until you save in both modes. **Alt+Enter** shows the mode in effect.

A text file opens directly in text mode. HexaForge examines its first 64 KiB: a byte order mark or UTF-8 content without control characters is enough, whatever the extension. An old Latin-1 file is recognized if it has a text file extension. Beyond 64 MiB, files still open in hexadecimal. Uncheck **Show text files in text mode** to always start with the bytes.

The same section controls duplicate openings. You can activate the existing tab, create a view that shares the document or refuse the second opening. A missing path can produce a draft in memory if its folder exists. The first save suggests the name and folder in the file picker. `.lnk` files passed to the editor open as bytes, optionally as read-only, or are refused. HexaForge does not resolve the target of Windows shortcuts. The repeated alerts setting lets you see the warning again after **Dismiss** if the state on disk changes again. The check before writing stays active.

The context menu of a tab and **File → Source** let you choose a temporary name in the window, open the folder or launch the system application on the saved file. That application sees the version on disk. An empty tab name restores the file name.

These menus also let you copy the path and rename the file in its folder. Renaming refuses collisions, keeps the changes in memory and updates the bookmarks, recent files, profiles and active project. On Linux, moving to the trash requires a file with no pending changes and a confirmation. If the desktop refuses the move (`gio trash`), the document stays open. **Prepare email** asks for confirmation before it opens the mail application (`xdg-email`) with the saved file attached. HexaForge does not set any recipient and sends nothing.

**Alt+Enter** opens the source properties. On Unix, *Permissions* shows the octal mode, the owner and group identifiers, the permissions of each class and the special bits. ACLs or the mount can restrict the effective permissions. *Extended attributes* lists the accessible names on supported systems, reads the selected value from disk and offers a UTF-8 or hexadecimal view. **Refresh** reads the list again. A value or a list of names is limited to 1 MiB.

**File → Export** writes a copy of the document or the selection without moving the save point. The **Save all** command processes the modified tabs one after another. A conflict or a cancellation stops the remaining saves. Tabs that are already saved stay saved.

During a save, HexaForge writes a temporary file in the destination folder, syncs it, then reads it back in blocks of up to 1 MiB. It compares the size and SHA-256 hash of the bytes read back with those of the stream sent for writing. This read-back takes the second half of the progress for each file, including backup copies. It can make saving large files take longer. You can still cancel during this step.

Before the replacement, HexaForge checks the write permissions again and checks whether the source or the destination has changed. If there is a difference, an error or a cancellation, it leaves the destination in place. The changes and the history remain available in the tab.

**File → Recent files** keeps the last twelve openings and distinguishes imports by regions. You can remove a path, empty the list or turn off the feature. **Read-only** mode blocks changes and moving back through the history. You can still save under another name.

In **Tools → General settings → Files and templates**, you can keep the modification date of the destination and turn on a backup copy before replacement. Both options are off by default. The initial limit of 256 MiB applies to the size of the original. Above the threshold, saving continues without a copy. A limit of zero allows all sizes. The folder and the handling of the extension are configurable. Name collisions lead to numbering. A copy error stops the save without replacing the file.

**Ctrl+Shift+H** opens the history. A click on a row selects the range concerned, a double-click restores that step. Editing an old version replaces the branch that follows.

## Recovery

If a Rust panic occurs, a local diagnostic replaces the previous one in `recovery/last-incident.json` if the folder is accessible. It gives the UTC time, the version, the system, the thread and the position in the code. It leaves out the panic text, the bytes and the document paths. An intercepted task can fail without stopping the editor. At the next launch, the recovery window reports the incident once. Use **File → Recover documents** or the palette to view it again and copy it. A power failure or a forced stop of the process does not produce this diagnostic.

By default, three seconds after the last change, HexaForge writes a local journal of the changes to the user data folder, under `hexaforge/recovery`. On Linux, it is in `$XDG_DATA_HOME` or `~/.local/share`. **The changed data and the paths are stored there in plain text.** The status shows when the current version is protected. An interruption before this indication can lose your last keystrokes. Click a failure to try again.

Files kept on purpose and automatic journals each have 40 slots and 512 MiB by default. **Tools → General settings → Files and templates → Recovery** sets the delay, whether recovery is enabled, both quotas and the automatic choice of **Keep for later** on closing. If the data cannot be kept, the document stays open. Old journals are never evicted to meet the quotas.

At launch or in **File → Recover documents**, select the entries to restore or delete. Restoring checks the integrity of the journal and checks that the source matches its size, its date and, on Unix, its identity on disk. If the source is missing or has changed, you can examine the original separately. Recovery does not modify any original file. You still need to save explicitly. The restored state includes the changes, the undo and redo steps since the last save, the cursor position, the lock and the byte order.

## Bookmarks

**Ctrl+B** annotates a position or the selection. Choose the background and text colors, the type and the byte order. A range that contains several values of the same type is read as an array. Turn on **Follow cursor** to watch the values at the current position.

**Ctrl+F2** sets or removes a quick bookmark. **F2** and **Shift+F2** step through the fixed bookmarks in address order. **Alt+B** opens their list. There you can filter, reorder, hide, lock or delete the annotations. Click a name to select the range, and hover over it to see its Markdown description. The form has a live preview. The **View** button opens a snapshot of the range in a separate tab.

Fixed bookmarks refer to physical offsets. An insertion does not move these markers. The annotations of named documents and their paths are saved separately in `bookmarks.json`, even if the recent files list is disabled. The **Bookmarks → Annotated files** menu finds them again. For an unnamed document, save the file to keep its bookmarks.

**Bookmarks → Import bookmarks** accepts the 010 Editor CSV and ImHex `.hexbm` files. The **Exchange** list also gives access to both exports. The import adds the bookmarks after validating all the ranges. The limits are 16 MiB per file and 50,000 bookmarks after import.

- The CSV uses physical offsets, array names, types, and background and text colors. The `Value` column stays empty on export, and 010 Editor recalculates the values from its own bytes. The byte order is that of the tab at import. Notes, locks, visibility and dynamic tracking are not part of the six columns.
- The ImHex format keeps the notes, the color, the lock, the visibility and the unique identifiers. Addresses are adjusted according to the saved base. A `hexaforge` extension keeps the type, the byte order, the text color and the tracking when HexaForge opens the file again directly. Other readers can ignore this extension.

## Binary structure

**Ctrl+Shift+I** or a click on the format in the status bar opens the identification. The local program [file](https://man7.org/linux/man-pages/man1/file.1.html) receives on its standard input the first contiguous 256 KiB of the active revision, changes included. It looks up its Magic database for the description, the MIME type, the extensions and the Apple codes. Internal signatures remain available if the program is missing. The result is only a guide, especially for formats that require access to the end of the file.

### Viewing fields

In **Structure**, right-click a field, or select it and then open **Rendering…**. You can show a color, a gauge or a button under its value. **Hex grid** and **Block entropy** open a window that you can move to another screen. Click a block to select its bytes in the document, then click **Show in grid** to find the matching page.

**Numeric series** shows the values of the field as a curve, an X/Y scatter plot, a digital signal or a table. Click a point, then switch to the table to find its address, its bytes and its value. The [series example](templates.md#numeric-series) provides three data sets.

With **Image, audio, time and GPS**, you can decode an image, select the bytes of a pixel in a raw bitmap, play a PCM excerpt or compare several interpretations of a timestamp. The [multimedia example](templates.md#images-audio-and-timestamps) includes one second of silence. Audio playback starts only when you click **Play**.

The [Coordinates](templates.md#geographic-coordinates) view shows each latitude and longitude pair offline. If online services are enabled, **Look up address online…** offers to open the displayed pair in Google Maps after confirmation. The browser uses its own network settings.

**3D mesh** uses the XYZ position field and the associated arrays of the template. Drag to rotate the object, adjust the lighting, then click a face to find its indices in the grid. The [mesh example](templates.md#3d-mesh) provides a textured surface.

Renderings stay linked to the template result in the active tab. Running the template again or changing the document clears them. The [rendering example](templates.md#field-renderings) lets you try these commands without modifying the file.

### Data graph

Open **Tools → Data graph** and click **Example** to start from a selection, or **Add node** to build your own graph. Drag between two ports of the same color, or click each one in turn. An output accepts several destinations. Each input receives a single link. Only the **Back** port of a loop accepts a cycle.

Drag a node to move it. To change a constant or an annotation, select it, enter its value below the graph, then click **Apply**. Click a link or a node, then **Delete** to remove it. The undo and redo arrows keep up to 32 steps that belong to the graph.

The wheel zooms under the pointer. Drag the background to move the view and click **Center** to see the whole graph again. The graph stays available after you close the window, as long as its tab is open. It is limited to 256 nodes.

**Evaluate** starts a calculation on the open revision. **Continuous** runs it again after a change of selection, document or calculation. An error marks the node concerned and the outputs that depend on it. The other branches remain usable. Select a node to read its result or its error below the graph.

To read a length calculated by a template, open [series.bin](../../examples/models/series.bin), apply [parametres.hexpat](../../examples/models/parametres.hexpat) with **F5**, then import [sortie.hexnode](../../examples/graphes/sortie.hexnode) on the target. Check **Continuous**. The graph reads the first 16 bytes. Then set [the template input](templates.md#template-inputs-and-outputs) `nombre` to `4` and run the template again. The length changes to 8.

In your own graphs, choose **Add node → Document → Template output**, then **Outputs** below the graph. This menu lists the names declared with `out` and their values. The graph file stores only the name of the output. Use **Buffer to integer** to connect this result to an integer input.

To try the overlay, select a few bytes in the grid, open an empty graph and choose **Overlay example → Evaluate**. The left column shows the inverted range in green. Hover over a byte to compare it with its original value. **Hide** or closing the graph removes this preview. The inspector, copying, editing and saving always use the document data.

Positions are byte offsets starting from zero, whatever the display base. **Slice** excludes the end bound. **Replace bytes** can extend a buffer from an existing position. **Overlay** must fit in the document. If overlays overlap, the highest node number has priority. Each buffer is limited to 4 MiB, and the calculation to 32 MiB of total binary output. The decoding nodes accept hexadecimal or Base64 text.

**Arithmetic** accepts 128-bit signed integers, calculates the mean and median of the bytes and rounds floating-point numbers. **Bitwise operations** processes both buffers up to the end of the shorter one. For shifts, the least significant bit of the first byte is bit zero. **If** chooses one buffer or the other, depending on whether the integer received is nonzero or zero.

**Loop example** doubles an integer six times. The loop starts from **Initial** and replaces its value with that of **Back** on each iteration, from **Start** inclusive to **End (exclusive)**. The operations of the return path can use integer calculations, comparisons and logical operators. The graph runs at most 100,000 iterations per loop and two million loop operations in total.

To compare frequencies, select bytes and choose **Distributions → Evaluate** in an empty graph. The three views show the histogram, the pairs of consecutive bytes and the frequencies per slice of the buffer. Double-click a view to enlarge it. Move the pointer to read a count or the color of a pixel.

The **Image** example expects a selection that contains a PNG, JPEG, GIF, WebP or BMP image. For raw RGBA, connect the width and the height to the **RGBA8 image** node. Each pixel takes exactly four bytes. The limits are 4,096 pixels per side, 4,194,304 pixels per image, and 16 renderings for 32 MiB of images and counters per graph.

#### Decrypting your data with an AES key

In the main graph, choose **Add node → Cryptography → AES decrypt**. Connect the encrypted buffer, then select the node and choose the mode and the key length used for your data. Enter your key in hexadecimal in the masked field and click **Use key**. For 128, 192 and 256 bits, you need 32, 48 and 64 hexadecimal digits respectively.

| Mode | Inputs expected in addition to the encrypted buffer |
|---|---|
| GCM | 12- or 16-byte IV, 16-byte tag and optional associated data (AAD) |
| CCM | 7- to 13-byte nonce, 16-byte tag and optional AAD |
| CBC, CFB128, CTR, OFB | 16-byte IV |
| ECB | None |

GCM and CCM return no bytes if authentication fails. The other modes cannot check that the result is valid. ECB and CBC require complete 16-byte blocks and keep the padding. A 13-byte CCM nonce limits the message to 65,535 bytes.

The key you enter belongs to the node. **Forget key** and closing the graph erase the entry and remove the results. The exports and the graph history exclude this key. Constants and annotations are saved in plain text. Do not write any key in them. To import an ImHex graph, remove the key sources and their links before you export it.

To try this without personal data, import [aes-gcm.hexnode](../../examples/graphes/aes-gcm.hexnode), select the AES node and type the letter `a` 32 times as a demonstration key. After **Use key → Evaluate**, the text node shows `HexaForge OK`.

#### Exchanging graphs and nodes

In the graph window, **Graph → Import graph…** opens a `.hexnode` file. **Export graph…** preserves the subgraphs and their connections. The import is a single step that you can undo. The export creates a new file and refuses to replace an existing one. The results, the document content and the current selection are not included. The constants and annotations you entered are part of the file.

To create a reusable node, select several nodes with **Ctrl+click**, then click **Group selected nodes**. The links with the rest of the graph become its ports. Rename the node below the graph, click **Apply**, then use **Graph → Export this node…**. In another graph, choose **Insert node…**. You can also create the inputs and outputs directly with **Add node → Subgraph ports**.

Try the [reading graph](../../examples/graphes/lecture-selection.hexnode) on a selected range, then click **Evaluate**. Its [reading node](../../examples/graphes/lecture.hexnode) receives the start and the size of the range and provides its bytes and their count.

**Export for ImHex…** expands the subgraphs and spaces out the previews, as in [this example](../../examples/graphes/lecture-imhex.hexnode). In ImHex, open the document and use **File → Import → Data Processor Workspace**. This command avoids the loss of custom node links seen with the local version 1.39.0.WIP. Types missing from HexaForge and invalid port references prevent the import. Files are limited to 2 MiB and 256 nodes in total, with four levels of subgraphs, 16 inputs and 16 outputs per subgraph.

### Local classification

In **Ctrl+Shift+I → Magic and YARA**, add databases or rule files that you trust, choose **Document** or **Selection**, then click **Analyze**. The paths stay attached to the tab during the session. The engine works on the open revision, including modified bytes. A later change clears the results and the highlighting.

- **Magic** accepts up to four compiled `.mgc` databases of 64 MiB maximum each. The local `file` command must be available and compatible with the version of these databases. Each database examines at most the first 256 contiguous KiB of the range.
- **YARA** accepts up to 16 UTF-8 `.yar` or `.yara` files and 512 KiB of rules in total. The built-in Boreal engine isolates names per file and disables includes. It examines a continuous range of 64 MiB at most. For a selection, the conditions use the start of the selection as the origin and its length as the file size.
- The engine accepts up to 512 rules, 128 strings per rule and 32,768 ranges in total. A variable that reaches 4,096 matches or an analysis that exceeds eight seconds stops the calculation. An error leaves the grid without partial results.

Try the [BMP, WAVE and PNG rules](../../examples/classification/formats.yar). Click a rule to see its variables and their ranges at the document addresses. Click a range to select its bytes. **Highlight** acts on the grid and the text view, even when the window is closed. The document properties include the Magic results and the first rules matched.

### Resource catalog

Open **Tools → Templates and scripts → Resource catalog** or type `catalogue` in **Ctrl+P**. You can move the window to another screen. The **Built-in examples** are available offline. Filter by type, category or author, or search for a name, a description, a mask or signature bytes. **Installed** limits the list to the files present. **Most recent** sorts by publication date. **Refresh** reads the source again and checks the local files.

To try an update without a network, load [mesures-1.hfpkg](../../examples/catalogue/mesures-1.hfpkg), select `capteur.hexpat`, then **Install**. Check the path and the declared permissions, and confirm. Do the same with `station.bt`. Then load [mesures-2.hfpkg](../../examples/catalogue/mesures-2.hfpkg). **Update** processes only the chosen file. **Update all** processes all the complete updates available in the source, including the rows hidden by the filter. The confirmation lists them. If one update fails, the others continue. Stopping takes effect between two files. Applied with **F5** to the bytes `D7 00 B7 01`, the first version reads 215. The second also reads 439 for the humidity.

**Restore** puts back the previous version, even after **Uninstall**. The catalog protects the files open in the editor, the files that existed outside the catalog and the local changes. It marks the copies that come from the resource folders and those managed by the system. Templates appear in the selector after a refresh. The other files stay available in their folder for the tools that can load them. Installation does not run any script, template or program and does not grant any permission. A matching hash guarantees that the file matches the manifest. Also check where the package comes from.

#### Tracking updates

In **Tracking…**, click **Rebuild local catalog** to find the resources present in the profile, the resource folders and the system directories, as well as the installations that still have a backup. The rebuild reads the files and the installation receipts again. It leaves personal files in place. The details give the path, the local hash and, when they are known, the version and the information from the header of the template or script.

To monitor a source, enter a local file or a direct HTTPS address to a `.hfpkg`, `.hflist` or `.xml` file. Click **Check and keep a copy**. Only one source is tracked at a time. After a successful check, **Browse saved copy** reopens the last validated content, even after a restart or if the source disappears. The number of updates shown in **Tracking…** is the number found during the check. Browsing the copy recalculates the states from the files currently installed.

**Check this source daily** is optional. HexaForge checks the source after 24 hours when it is open, or at the next launch if the time has passed. If the check fails, it keeps the last copy and waits one hour before trying again during the session. The **Offline** mode suspends HTTPS requests. No update is installed automatically.

For an HTTPS address, use a URL without credentials, parameters or a fragment. It is saved in the profile. The download refuses redirects and partial responses. Packages and lists are limited to 32 MiB, and the decompressed contents of packages to 64 MiB. XML tracking reads only the manifest, up to 4 MiB. To use its associated ZIP, open the local XML file directly in the catalog.

#### Exchanging lists of templates and scripts

Filter the catalog, for example with `bitmap`, then choose **Lists… → Export list**. Enter a new name ending in `.hflist`. By default, the list contains the records of the visible templates and scripts. **Include files with records** adds their content, including the changes saved to disk. If there is no local copy, the source must have a complete version. Check the preview, then confirm.

To browse a list without writing files, open it directly with **Browse…** in the catalog. To copy it, choose **Lists… → Import list** and an existing folder. You can ignore all the attachments. Two independent choices let you keep or replace duplicate records and existing files. The preview shows what will happen to each item before you confirm.

The records are added to `hexaforge.hflist` in the chosen folder. The files are copied next to it, and the originals that are replaced are backed up in a subfolder. Close the files to be replaced in the editor. If the destination changes after the preview, start the operation again. The JSON list is limited to 32 MiB and 4,096 records. The attachments are checked with SHA-256 and limited to 1 MiB per file and 20 MiB in total.

#### Suggestions on open

When you open a file, HexaForge can suggest the templates available in the active catalog. By default, it looks in the built-in examples. When the template declares a name mask and a signature, both must match. A generic mask alone, for example `*.bin`, does not trigger any suggestion. The banner shows the reason and lets you choose between the compatible templates. With a BMP that starts with `42 4D`, choose for example `bitmap.bt` or `bitmap.hexpat`.

- **Install…** opens the catalog confirmation. You decide when to run the template.
- **Later** hides the banner until you open **Format and suggested templates** with **Ctrl+Shift+I**.
- **Dismiss for this tab** discards the suggestions for this tab.
- **Disable suggestions** saves the choice in the profile. To get them back, check **Suggest on open** in the catalog.

#### Comparing and merging versions

After you install a template, edit its local copy, save it, then close its tab. **Refresh** marks it as **Modified** and excludes it from the batch update. On a complete version, click **Compare…**. The three columns show the initial text, your copy and the repository text. The arrows step through the passages that differ. **Previous version** lets you compare with the backup and restore it.

Independent changes are combined automatically. For each conflict, choose **Local**, **Repository**, **Base** or **Local then repository**. This last choice joins the two passages exactly. **Apply merge** stays unavailable as long as a conflict remains. You can also keep the local file or replace it entirely with the one from the repository. Every write requires a confirmation.

The catalog keeps an exact copy of the local file before writing, and uses the original version from the new package as the base for the next comparison. If the merged copy contains personal changes, it stays marked **Modified**. The merge accepts templates, scripts and libraries in UTF-8 text, up to 1 MiB and 32,768 lines.

To browse an existing 010 Editor catalog, choose `010Repository.xml`. If the `010Repository.zip` file comes with the manifest, you can install the complete versions after the SHA-1 hash in the manifest is checked. In **History**, the Δ symbol marks a differential patch. For these versions, the details specify the starting version required. Installing a `.bdiff` patch is not available. Choose a complete version, taking its date and its prerequisites into account. An entry in the catalog does not guarantee that the language is compatible with HexaForge.

The [local package format](../../examples/catalogue/README.md) describes the categories, the limits and the structure of a package. The two examples and their generator contain only templates created for HexaForge.

### Preparing a resource to share

1. In **Tools → Templates and scripts → Resource catalog**, choose **Prepare a package…**, select [thermo.bt](../../examples/catalogue/thermo.bt), then click **Prepare details**.
2. Check the file name, the family, the author, the version, the date, the purpose and the category. Fill in **History** with the changes in this version. You can specify the prerequisites, the permissions and the recognition criteria. For this example, the mask `*.hfm` and the bytes `48 46 01` match [thermo.hfm](../../examples/catalogue/thermo.hfm).
3. Click **Check package**. Look at **catalog.json** and **Attachment**. The package contains exactly the copy read from disk in the first step. To include later changes, use **Edit details → Change file** and read the file again.
4. Choose a new `.hfpkg` file, check the confirmation box, then click **Export package**. **Open package** lets you check the result in the catalog. Sharing remains manual. HexaForge does not send anything.

### 010 Scripts

Open a `.1sc` file to edit it in the text view. **Tools → Templates and scripts → 010 Scripts**, also available with **Ctrl+P** then `scripts`, opens a window that you can move to another screen. There you can create a script and choose the target, the selection if any, the arguments and the only `.bt` template allowed for this run.

To try it, open [paire.bin](../../examples/scripts/paire.bin), [permuter.1sc](../../examples/scripts/permuter.1sc) and [paire.bt](../../examples/models/paire.bt). In **010 Scripts**, choose these three tabs and enter `mesures` as the argument. **Run script** shows the values 9 and 5, the return value 9 and the bytes before and after. **Apply to target** swaps the two measurements in memory. **Ctrl+Z** undoes everything in one step. **Ctrl+S** saves the active document.

Opening a script does not run it. The [script guide](templates.md#010-scripts) lists the supported functions and the limits.

### My templates and scripts

In **Tools → Templates and scripts → My templates and scripts**, install [session.1sc](../../examples/scripts/session.1sc), then choose **Set…** and press a free shortcut, for example **Ctrl+Shift+F7**. Click **Save rule**. With [paire.bin](../../examples/scripts/paire.bin) active, this shortcut opens the **010 Scripts** window and shows the size of the target, 4 bytes.

You can also [organize the resources and set how they are launched](templates.md#launch-rules). Automatic launches are disabled by default. The **Launch history** shows the results and marks the sources that have changed since you gave your approval.

### Detecting and choosing templates

In the tab bar, **Template ▾** lets you choose an open, recent or installed source. The filter searches by name. Templates without a signature also appear among the installed templates. **Refresh** reads the library and the local repository you are browsing again. From a template tab, **Target ▾** makes the link in the other direction. **No template** removes the association from the file. The **Templates** panel offers the same selector when the tab bar is hidden.

Your choice opens the source if necessary and keeps the changes of a template that is already open. Check the code, then run it with **F5**. Changing the template from the selector turns off **Auto**. Each target keeps its association during the session. To get it back when you reopen the file, turn on template memory in **Profiles → Memory and associations**. The last template file you chose appears separately if **Remember files** is enabled. Clearing the recent files also clears this last choice.

In **Template folder**, choose a local directory or put your sources in `models` under the HexaForge configuration. **Refresh** reads again the headers of the files directly in the folder, excluding symbolic links, up to 2,048 entries per folder and 128 lines or 16 KiB per source. `.bt` files can combine the [masks and signatures of 010 Editor](https://www.sweetscape.com/010editor/manual/OptionsTemplates.htm) with `// File Mask:` and `// ID Bytes:`. `.hexpat` and `.pat` patterns accept `#pragma MIME`, `#pragma magic [42 4D] @ 0` or `#pragma filename`. The criteria that matched are shown next to each suggestion. Opening an external template loads it in the editor without running it. You can try this detection with the two [bitmap](../../examples/models) examples.

**Ctrl+Shift+P** opens the templates panel. You edit UTF-8 `.bt`, `.hexpat` and `.pat` files in the text view. Select a target, then press **F5** to apply the template. **Auto** evaluates the result again after a change. A button takes you to the line with the error. Integer expressions, calculation functions, loops, conditions and local variables let you read structures of variable length. Includes require your approval for each file. You can remember the decision for this version of the template. The [guide to both languages](templates.md) presents the limits and two examples, a BMP and a series of measurements.

**Ctrl+T** switches between the inspector and the structure tree. The automatic mode recognizes the [BMP](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapfileheader), [RIFF/WAVE](https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/WAVE/WAVE.html) and [ZIP](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT) signatures. To analyze an embedded file, select its bytes, then click **Selection**. The addresses in the tree remain those of the whole document.

**Templates → Settings** gives access to the [run preferences](templates.md#execution-settings), the include folders, the [template permissions](templates.md#template-permissions) and the output window. Try [console.bt](../../examples/models/console.bt) to produce a message and a warning.

During a manual run, [journal.bt](../../examples/models/journal.bt) offers to write a measurement to another tab, and [bibliotheque.bt](../../examples/models/bibliotheque.bt) asks for access to two Zstandard functions already linked into HexaForge. **Templates → Settings → Template permissions…** lets you block each category and revoke a decision. Remembered permissions never apply in the background.

The [examples of reading and string processing](templates.md#reads-and-strings-in-the-010-api) show how to examine an instruction without moving forward, find a number and format a field label.

In a Binary Template, **Functions…** gives access to the [392 entries of the 010 API](templates.md#010-function-help). Press **F1** on a name to show its signature and the engine limits. The [check by group](templates.md#checking-010-functions) covers 321 available names and 71 explicit refusals. You can test the [byte summary and sorting](templates.md#byte-summary-and-sorting) on the five bytes of `cafe.bin`.

To [extract the columns of a log](templates.md#extracting-the-columns-of-a-reading), open [releve.txt](../../examples/models/releve.txt) in the text view and apply [releve.bt](../../examples/models/releve.bt). The console shows the station, the temperature, the date and the active options. The [dates.bt](../../examples/models/dates.bt) example reads the same instant in [horodatage.bin](../../examples/models/horodatage.bin) and converts it to the DOS and Windows formats.

The [attributs.bt](../../examples/models/attributs.bt) template illustrates [field styles, placements and conversions](templates.md#presentation-and-placement). The example gives two names to the same byte and lets you edit a measurement expressed in another unit.

The [010 preprocessor](templates.md#010-preprocessor) selects the active branches before it asks for the included files. Try [conditions.bt](../../examples/models/conditions.bt) on four bytes and open **Console** to read its warning.

The [formats.bt](../../examples/models/formats.bt) template combines [UTF-8 and UTF-16 strings, a date, a GUID, a 16-bit float and instructions](templates.md#strings-dates-and-instructions). The guide provides the 36 bytes to try.

The [positions.bt](../../examples/models/positions.bt) template shows how to [find a parent structure](templates.md#field-size-and-position), measure a field and get its position in the analyzed range.

The [Binary Template declarations and parameters](templates.md#declarations-and-parameters) cover functions with optional arguments, references to local integers and structures that are parameterized, local or recursive. [parametres.bt](../../examples/models/parametres.bt) illustrates the difference between the document bytes and a counter in memory.

`.bt` templates can change the [reading direction and the padding of bits](templates.md#bit-order-and-padding), associate enumerations with bit groups and disable the automatic check boxes. The [three-byte example](../../examples/models/bits.bt) shows flags that span two bytes.

Pattern Language templates can [choose a format and resume a truncated read](templates.md#format-choice-and-optional-reads). To try text decoding and bit order, apply [directives.hexpat](../../examples/models/directives.hexpat) to the bytes `41 00 42 00 00 00 12 AB 07`. The name shown is "AB". The console gives mode 11, level 10 and version 7.

To [decode structured data](templates.md#structured-data-and-encoded-strings), open [mesures.json](../../examples/models/mesures.json) and apply [mesures-json.hexpat](../../examples/models/mesures-json.hexpat) with **F5**. In **Structure**, expand `mesures` and click `[0]`. HexaForge selects the three bytes of `-50`. **Console** shows the file name, the sensor and the third measurement.

In a Pattern Language template, **Structure → Sections…** opens the [sections and virtual files](templates.md#sections-and-virtual-files). The [package example](../../examples/models/sections.hexpat) assembles a section in memory and lets you browse three virtual files. Each extract opens in an independent tab.

To [decompress a block](templates.md#decompress-a-block), apply [decompression.hexpat](../../examples/models/decompression.hexpat) to [mesures.json.zlib](../../examples/models/mesures.json.zlib). In **Structure → Sections…**, select **mesures.json** and click **Open in memory**. The seven decompressors limit the output to 8 MiB per call. The template can set a lower limit.

[On-demand structures](templates.md#on-demand-structures) reserve their place in the document and load their data when you open them. To try paged arrays and the grouping of repeated declarations, apply [pages.bt](../../examples/models/pages.bt) to a target of at least twelve bytes. The filter and the exports apply to the loaded fields.

The [Binary Template controls](templates.md#field-controls) let you check a bit, choose a color or change enumeration flags in **Structure**. You can undo the change once it is applied. The [twelve-byte example](../../examples/models/controles.bt) also shows how to hide and protect fields.

After a run, **Variables…** opens the [table of fields and local variables](templates.md#template-variables). You can detach it in an independent window. There you can choose the columns and the integer format, go to the declaration or the type definition, and follow a value to its address or its sector.

A click selects the field in the grid. Move the cursor to find the matching field. Hover to see the bounds, the type and the comment. Double-click to edit numeric values in the byte order of the field. The changes affect only the bytes of the field. Sizes, checksums and other linked fields are not recalculated.

In **Structure**, the filter searches for a path, a type, a value or a comment. **View** lets you show a compact tree, the list of paths or only the values. Pages contain 32, 128 or 512 fields. A right-click copies the field information and lets you keep a favorite. Favorite paths are saved per template family in `field-favorites.json`.

**Export** writes the whole result as CSV, XML, JSON, YAML or HTML, whatever the filter and the page. The files contain the displayed addresses and the physical positions. Bit fields also show their origin and their length in bits.

The ZIP reader shows the structure of the headers without decompressing the files. ZIP64 and multi-disk archives are not supported. The view is limited to the first 256 WAVE chunks or ZIP files, with a warning.

## Discontinuous data

The grid shows `00` for a zero value, `--` for an unmapped range, `XX` for a range that cannot be read because access is denied and `!!` for a read failure. The tooltip and the inspector show the cause. Strict reads refuse to fill a missing area with zeros.


**File → Import Intel HEX or S-Record** opens a decoded read-only view. The command `cargo run --release -- --records image.hex` does the same. By default, opening a file normally keeps the text of the file. The [Intel HEX](https://srecord.sourceforge.net/man/man5/srec_intel.5.html) and [Motorola S-Record](https://srecord.sourceforge.net/man/man5/srec_motorola.5.html) readers check the lengths and the checksums. They reject overlaps.

**Files and templates → Intel / Motorola** sets the automatic import for the extensions `.hex`, `.ihex`, `.ihx`, `.srec`, `.s19`, `.s28`, `.s37` and `.mot`. The **Open without automatic import** command stays available when this option is on. For each family, choose separately the address unit, the fill value if any and the removal of the initial gap. If the first address becomes the base of the tab, the first data byte is at physical offset zero.

**File → Export → Intel HEX or Motorola S-Record** previews the document or the selection. Intel 8 uses 16-bit addresses, Intel 16 uses 20-bit segmented addressing and Intel 32 uses 32-bit linear addresses. S19, S28 and S37 use 16, 24 and 32 bits respectively. Enter the first address in bytes. In [16-bit word mode](https://www.sweetscape.com/010editor/manual/ImportExport.htm), the written addresses are divided by two. An odd region start is refused. The length counters stay in bytes.

By default, the export keeps the unmapped gaps between regions. Filling writes them into the resulting file, which can then become much larger. The start addresses and the descriptive headers of the source are not kept. The Motorola end records use address zero.

The region selector moves between the data blocks. Missing addresses are marked `--`. The search and the inspector values never cross a missing area.

## Organization

| Component | Responsibility |
|---|---|
| [core](../../crates/core/src/lib.rs) | Documents and revisions. A piece table in a persistent AVL tree shares the unchanged ranges between revisions. The read cache holds at most 32 pages of 64 KiB per source file. |
| [editor](../../crates/editor/src/lib.rs) | Cursor, selections, input, address parsing and inspector conversions. |
| [search](../../crates/search/src/lib.rs) | Literal search in 1 MiB blocks, with overlap and cancellation. |
| [models](../../crates/models/src/lib.rs) | Field tree, addresses and diagnostics of the built-in templates. |
| [app](../../crates/app/src/main.rs) | Native window, virtualized grid, commands, tabs, inspector and background tasks. |

Positions and line numbers stay as 64-bit integers. Internal ranges exclude their end bound. The grid converts to graphical coordinates only the positions relative to the visible window.

## Limits of this version

- Regular files are supported. Templates accept a subset of both languages. Scripts are still to be developed.
- The search accepts a pattern of 1 byte to 1 MiB. Matches are paged in groups of 1,024. The in-memory index compresses regular sequences.
- By default, the system clipboard accepts 16 MiB of source data and 64 MiB of text. You can set these limits to 1–64 and 1–128 MiB. It offers the raw bytes and text. When the native service is unavailable or one of the representations exceeds 15 MiB, only the text version is offered.
- The full history is available during the session. An insertion can highlight all the shifted bytes, because the comparison uses the same addresses in the last saved version.
- [Saving](#files-and-history) requires space for the copy and permission to write in the directory. The read-back check verifies the bytes returned by the system, which can use its cache. The ordinary permissions of the destination are carried over. Hard links, extended attributes and ACLs are not preserved by the replacement.
- An external write to the same file can make the cached pages stale. If you see a warning, check the source before you reload. Reloading discards the history and the local changes.

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked -p hexaforge --test large_file -- --ignored
```

The last command is kept separate on purpose. It creates a 5 GiB sparse file in the temporary directory, searches for a pattern that crosses the 4 GiB boundary, makes three edits, undoes them, then redoes the first one. It reopens the saved copy and compares it in full with the original, taking the four modified bytes into account. Another test searches for all the zero bytes in 5 GiB of zeros. On a file system without sparse file support, allow space for the temporary files.

On Linux, the X11 checks cover a virtual screen at 100% and at 150%, opening through a dialog, dropping two paths with spaces and the binary transfer to GTK.

On Wayland, the following test spreads the editor, the journal and **Decoded selection** over three virtual PackArch screens at 100%, 100% and 150%. It checks the screen and the scale of each tool, then closes the windows one by one. It uses a temporary profile and the Mesa software renderer. The `PACKARCH_BIN` variable lets you choose the compositor to test.

```sh
cargo build --locked --release -p hexaforge
tools/test-fenetres-packarch.sh
python3 tools/test-installation.py
```

The installation test uses a simulated account and `gio`. It checks the recovery, the associations and the passing of several files to the launcher.

Moving between two screens at 100% and 150% was also checked with the PackArch rendering fix. On the original PackArch 1.4.24, windows with rounded corners can show content that is enlarged and cut off on the 150% screen.
