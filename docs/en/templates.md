# Binary templates

[Editor guide](manual.md)

The two profiles interpret a subset of the two languages. They build the same field tree and never modify the target during analysis. Writes go through the editor’s normal commands. Opening a template file does not start any analysis.

## Pattern Language without a window

From the project root, the following commands read the examples in terminal mode. They load neither the editor profile nor its automatic rules.

```sh
HF=./target/release/hexaforge
M=examples/models
"$HF" --pl run -p "$M/mesures-json.hexpat" -i "$M/mesures.json"
"$HF" --pl run "$M/environnement.hexpat" "$M/series.bin" --env lot=essai --env nombre=2
"$HF" --pl run "$M/parametres.hexpat" "$M/series.bin" --in nombre=3
"$HF" --pl format "$M/sauvegarde.hexpat" "$M/station.sav" -f json
"$HF" --pl format "$M/sauvegarde.hexpat" "$M/station.sav" -b 0x100 -f csv -o progression.csv
"$HF" --pl info -P "$M" -I "$M" -f json
"$HF" --pl run "$M/modules.hexpat" "$M/pointeurs.bin" -I "$M"
"$HF" --pl docs "$M/sauvegarde.hexpat" -o progression.md
```

- **run** writes the console to standard output. Without a data file, the target is empty. You can repeat the `--env` and `--in` parameters with distinct names. A decimal integer, a real number and the words `true` and `false` are typed. To keep a number as text, pass for example `--env 'lot="001"'`. Process variables remain inaccessible.
- **format** exports the visible fields of the main file. The default format lists paths and values. JSON and YAML preserve groups and arrays. Add `-m` to get detailed records with address, physical position, type, length, bits and comments. CSV, HTML and XML always use these records. Deferred fields cause an error to avoid partial output. To keep repeated names in JSON or YAML, use `-m`.
- **info** analyzes declarations, including conditional branches, without reading any data. `-P` processes regular `.hexpat` and `.pat` files directly inside the folder, by name, without following symbolic links. The folder is limited to 256 templates and 8 MiB of sources. `-f json` produces an object for one template and a list for a folder.
- **docs** generates Markdown from declarations, metadata and `///` comments placed just before a symbol. `-n` hides local variables, constants, members and lines. Like **info**, this command analyzes the code without running it.

For all four commands, `-o` publishes a new file after success. A name that is already taken causes an error. Standard output is used by default or with `-o -`. Warnings, errors and `-v` details go to standard error. The exit code is 2 if an error occurs. For **run** and **format**, `-b` sets the displayed addresses and `builtin::std::mem::base_address()`. Placements remain relative to the first byte. Templates are in UTF-8, with a combined limit of 1 MiB per template and its dependencies. All four commands require `-I DOSSIER` or `--include-dir DOSSIER` to open a [module or an include](#modules-and-parameterized-types). See `--pl --help` for the supported options.

## Save editor

```sh
./target/release/hexaforge --wayland --save-editor file examples/models/sauvegarde.hexpat --save-file examples/models/station.sav
```

Omit `--save-file` to choose the file from the window, and `--wayland` on other platforms. [The progress template](../../examples/models/sauvegarde.hexpat) describes the 14 bytes of [station.sav](../../examples/models/station.sav). It checks the level and the energy.

1. Select **Niveau**, change 7 to 12 and press **Enter** or **Apply**. The template rereads the new version in memory. A level of 35 is rejected and the previous version remains available.
2. **Ctrl+Z** undoes and **Ctrl+Y** redoes a change. **Discard input** resets only the value being entered.
3. **Save as…** creates a new file. **Ctrl+S** asks for confirmation before replacing the open save file. An external change prevents replacement. Closing with pending changes asks for confirmation.

Only fixed-width numbers of 1 to 8 bytes with a direct encoding can be edited. Protected fields, strings, bit fields and fields that need a custom conversion remain read-only. Deferred arrays require the full editor.

To use a remote template, enable online services in the preferences and pass `--save-editor gist IDENTIFIANT`. HexaForge queries [the GitHub Gist API](https://docs.github.com/en/rest/gists/gists#get-a-gist) with the hexadecimal identifier. It accepts a single complete file in a public Gist, with a response of 4 MiB at most. It ignores related links and does not send any data from the save file. Review the source and click **Apply to this save file** or **Choose a save file…** to run the template.

## 010 scripts

**Tools → Templates and scripts → 010 Scripts** offers **New script**, **Open script…** and **Open template…**. The new script is based on [lecture.1sc](../../examples/scripts/lecture.1sc). **Edit** takes you back to its tab. The code is read from the open tabs, including unsaved changes. Each source must be in UTF-8 and fit within 1 MiB.

1. Select the document to read. **Selection only** limits the script to the current selection. Address 0 then refers to the first selected byte.
2. Enter one argument per line, up to 256 arguments and 64 KiB. `GetNumArgs()` provides their count and `GetArg(0)` the first one. Quotation marks are part of the text. `GetScriptName()` and `GetScriptFileName()` give the name and path of the script.
3. If needed, choose a template. **Run before script** makes its fields available from the first statement. You can also call `RunTemplate()` or `RunTemplate("paire.bt")`. Only the chosen tab is accessible, by its name or exact path. A second argument equal to 1 clears the text output before the call. A script can evaluate the template up to 16 times.
4. Click **Run script**. The integers, strings and local structures of this 010 Editor subset live in memory. Ordinary integer fields of the template can be read and assigned by their path, including array elements that are already decoded. Bit fields, floating-point numbers and text in the template cannot be changed this way. External includes and library calls remain unavailable to scripts.
5. Check the `Printf` output, the variables, the return value and the changes. `return` at the top level and `Exit` end the script. If the script ends normally without a return, the result is zero. An error discards the writes and keeps the messages already produced.

The integer calls `WriteByte`, `WriteShort`, `WriteInt`, `WriteInt64`, `WriteQuad` and their unsigned variants write at a position within the chosen range. A later read immediately sees these changes in the working copy. **Apply to target** checks the tabs again before creating a single undoable operation. You can still view a locked target. Running and confirming save nothing to disk.

Try [permuter.1sc](../../examples/scripts/permuter.1sc) with [paire.bt](../../examples/models/paire.bt) and [paire.bin](../../examples/scripts/paire.bin). The bytes `05 00 09 00` become `09 00 05 00` after confirmation.

To work with real measurements, apply [etalonnage.1sc](../../examples/scripts/etalonnage.1sc) to [vecteur.hfv](../../examples/models/vecteur.hfv). The script reads the two values 3 and 4, divides them by two and writes the results in big-endian order. The preview should show `3F C0 00 00 40 00 00 00`.

- `WriteHFloat`, `WriteFloat` and `WriteDouble` write 2, 4 and 8 bytes respectively in the current byte order. A value that is not finite or is too large for the chosen precision stops the script.
- `WriteBytes(tampon,position,n)` copies the first `n` bytes, even after a zero. `OverwriteBytes(position,n[,valeur])` fills the range with the given byte, or zero by default. The limit is 64 KiB per call.
- `WriteString` and `WriteWString` stop at the first zero without writing a terminator. The wide variant writes UTF-16 units in the current byte order.

### Size changes and preview

On a whole resizable document, writes can start at the end of the file or run past it. On a partial selection, they must fit within the range. `InsertBytes(position,n[,valeur])` inserts bytes, set to zero by default. `DeleteBytes(position,n)` removes bytes. Both operations accept up to 64 KiB per call and update `FileSize()`. After a size change, run `RunTemplate()` again to restore the fields at their new addresses.

The preview shows both document sizes and the addresses of each group of bytes before and after the change. A dash indicates an insertion or a deletion. **Ctrl+Z** undoes all the script’s changes at once, including moved bounds.

In text view, [ligne.1sc](../../examples/scripts/ligne.1sc) adds spacing to the structure declaration in [capteurs.cpp](../../examples/formatting/capteurs.cpp). The line goes from 53 to 58 bytes. To save a copy in a new file, run

```sh
target/release/hexaforge --batch examples/formatting/capteurs.cpp --text \
  --script examples/scripts/ligne.1sc --save-as copie.cpp --exit
```

`TextWriteLine(tampon,ligne,false)` keeps the existing line ending. With `true` or without a third argument, provide a line ending in LF, CR or CRLF. Indexes start at zero. `TextWriteLineW` takes a UTF-16 buffer and converts it to the encoding of the view, keeping the document’s byte order mark. Use this variant for UTF-16 and UTF-32 documents. Each call replaces a single line and can remove or add up to 64 KiB.

## Launch rules

Open **Tools → Templates and scripts → My templates and scripts** or search for `my temp` in **Ctrl+P**. **Install file…** copies a UTF-8 source of 1 MiB at most into the profile. The manager accepts `.1sc` scripts and `.bt`, `.hexpat` and `.pat` templates. It refuses to replace an existing file. **Refresh** rereads the profile folders.

1. Select a source, enter a category and optionally choose **Set…** to enter a shortcut. **Esc** cancels the entry. Shortcuts that are already taken are reported when you save.
2. For when a document opens, choose **Do nothing**, **Show source** or **Run**. For the last two options, enter the names concerned, for example `paire.bin,*.dat`. The filter ignores case. `*` stands for a sequence of characters and `?` for one character.
3. For a script, **At startup** and **At shutdown** use an empty target. [session.1sc](../../examples/scripts/session.1sc) then displays a size of zero. The shutdown output is saved in `scripts-fin.json` for the next session. Other results stay in memory in the **Launch history**.
4. Click **Save rule**. A modified source must be reviewed and approved again. **Hide in launch lists** keeps shortcuts and automatic runs. Check **Show hidden items** to find the source again, and **Remove rule** to delete its settings without deleting the file.

Automatic launches work in read-only mode. Scripts have one second, with no arguments and no associated template. Templates produce their fields on the target if it is still up to date. The profile accepts at most 16 active automatic rules. `--safe-mode` suspends them. A script shortcut or **Run on active tab** lets you check the proposed changes in **010 Scripts** before applying them.

## Trying it on a BMP image

1. Open a BMP file with a DIB header of 40 bytes or more.
2. Show **Binary templates** with **Ctrl+Shift+P**. Open [bitmap.bt](../../examples/models/bitmap.bt) or [bitmap.hexpat](../../examples/models/bitmap.hexpat). You can edit the files in text view, with the usual search, replace and history.
3. Choose the BMP as the **Target**, then **Document** and **Apply** or **F5**. In both profiles, the `image.largeur` field is at offset 18 and takes up four signed bytes in little-endian order. The examples describe the first 30 bytes. They do not validate the signature.
4. Click a field to find its bytes, or double-click a number to change it. **Ctrl+Z** undoes the write. **Auto** runs the analysis again after a short pause when the template or the data changes, as long as the panel stays open.
5. The **Edit** button takes you back to the source. **Ctrl+S** saves the active tab. If an error occurs, **Line** finds the declaration and **Console** shows the last 40 messages.

**Selection** freezes the range selected at the time of the click. All addresses used in the code start from the beginning of this range, including the template’s absolute offsets. The grid shows the document addresses. Click **Selection** again to update the bounds.

**Place at cursor** remembers the physical offset of the target. Enter a type name, for example `u16`, `uint` or `Entete`. The **Array** check box adds a number of elements. The reader uses the definitions from the source, if any, and the byte order of the target, then applies the local directions of each field. It ignores placement statements at the global level. **No template** allows the built-in types of the selected profile.

## 010 function help

In **Templates**, choose **Binary Template** then **Functions…**. The 392 reference functions are sorted from A to Z. Filter by name or group and use the Up and Down arrow keys to change entries. **Available in HexaForge** limits the list to the built-in functions recognized by `function_exists`. Each entry separates the 010 Editor signature from the restrictions of the local engine. Functions declared in your template are not part of this list.

- **Insert call** writes into the template source and selects the first argument to fill in. Parameters with a default value are omitted. If there are several signatures, choose the variant before inserting. **Copy call** also works without an open source.
- In the text view of a `.bt` or `.1sc` file, place the cursor on a name such as `ReadUByte` and press **F1**. **Replace name** keeps the arguments of the existing call. **Ctrl+Z** undoes the change. Elsewhere, **F1** opens the manual.
- **010 Editor reference** entries can help you edit a source intended for 010 Editor. Their presence in the catalog does not give them any right to run. You can browse them offline.

Check the [signature index](../../crates/models/src/language/api/signatures.tsv) with `python3 tools/catalogue_010.py /chemin/010Editor.qch --check`. The check compares the five groups with the [010 inventory](../010-editor.md#api) and the list of signatures with the local help of version 17.0.3.

### Checking 010 functions

Of the **392 names** in the catalog, HexaForge recognizes **292 in a template** and **29 more in a script**. You can still look up the **71 others**. Their entry explains the limit and the engine rejects calls to them before evaluating the arguments. The target’s permissions still apply to recognized functions. For example, `FPrintf` requires a manual run of the template and an authorized destination.

| Group | Template | Script only | Reference only | Additional tests |
|---|---:|---:|---:|---|
| Interface | 108 | 4 | 63 | [View and console](../../crates/models/tests/api_interface.rs), [virtual folder](../../crates/models/tests/api_directories.rs), [presentation](../../crates/models/tests/presentation.rs) |
| Input and output | 60 | 21 | 0 | [Reading](../../crates/models/tests/api_io.rs), [lines](../../crates/models/tests/api_lines.rs), [writes](../../crates/models/tests/api_binary.rs), [size changes](../../crates/models/tests/script_resize.rs) |
| Math | 16 | 0 | 0 | [Calculations, domains and seeds](../../crates/models/tests/math.rs) |
| Strings | 87 | 0 | 0 | [Buffers and conversions](../../crates/models/tests/api_strings.rs), [dates](../../crates/models/tests/api_calendar.rs) |
| Tools | 21 | 4 | 8 | [Checksums, histograms, search, operations and sorting](../../crates/models/tests/api_tools.rs) |

The [catalog test](../../crates/models/tests/api_catalogue.rs) runs [five templates and one script](../../crates/models/tests/010) on a 24-byte target. For each available name, it replaces its first call with an unknown name and checks that the run fails at that line. For each unavailable call, it checks the reason for the rejection and that its arguments produced no output. These tests cover the HexaForge profile. They do not guarantee support for every variant of 010 Editor.

### Test memory regions

Open [station.hfproc](../../examples/sources/station.hfproc) with [Test memory](manual.md#test-process-memory) then run [regions.bt](../../examples/models/regions.bt). The console shows the four readable regions, including the fifteen bytes of `capteur` at local position `0x2B` and at process address `0x100002000`.

- `IsProcess()` identifies a capture. `ProcessGetNumHeaps()` counts the readable regions of any type in the analyzed range. On a regular file, this number is zero.
- `ProcessGetHeapLocalAddress(i)`, `ProcessGetHeapStartAddress(i)`, `ProcessGetHeapSize(i)` and `ProcessGetHeapModule(i)` give the local position, the process address, the size and the module. Indexes start at zero. Regions are intersected with the analyzed range before they are numbered. A selection moves the local origin to the start of the selection.
- `ProcessHeapToLocalAddress(adresse)` and `ProcessLocalToHeapAddress(position)` convert addresses in both directions. A gap, an unreadable byte, an out-of-range address or an invalid index gives `-1`, or an empty wide string for the module. The `OpenProcessById` and `OpenProcessByName` functions remain unavailable.

### Byte summary and sorting

Apply [bilan-octets.bt](../../examples/models/bilan-octets.bt) to [cafe.bin](../../examples/models/cafe.bin). The console reports five bytes, a zero at position 1 and the CRC32 `611170CB`. The [trier-octets.1sc](../../examples/scripts/trier-octets.1sc) script checks that sorting preserves the number of occurrences of each byte. Its preview shows `00 7F 81 FE FF`. After you apply it, **Ctrl+Z** undoes the whole sort.

```sh
./target/release/hexaforge --batch --read-only examples/models/cafe.bin --template examples/models/bilan-octets.bt --exit
./target/release/hexaforge --batch examples/models/cafe.bin --script examples/scripts/trier-octets.1sc --save-as cafe-trie.bin --exit
```

- **Private view.** `SetCursorPos`, `SetSelection`, bookmarks, the base, the line width and the encoding act on the view of the run. The `FTell()` read position is independent of the cursor. `FindOpenFile` compares the exact path of the target. `SetReadOnly(false)` cannot unlock a target protected by the host.
- **Clipboard.** Indexes 0 to 9 refer to ten private slots, initially empty, of 64 KiB each. `OutputPaneCopy` uses number 0. `CopyBytesToClipboard` and `GetClipboardBytes` keep internal zeros. `CutToClipboard` and `PasteFromClipboard` modify the script preview. The desktop clipboard does not change.
- **Counting.** `Histogram(0, FileSize(), effectifs)` fills the first 256 elements of a local `int64` array. A size of zero resets the counters to zero. `Checksum` returns an integer. The `ChecksumAlg…` variants produce a hexadecimal string or bytes in a local buffer. Exclusions such as `"0..3,0x10"` include both bounds. Addresses are relative to the template range or to the array provided.
- **Search.** `FindFirst`, `FindNext` and `FindAll` work on 4 MiB at most per search. A size of zero extends the search to the end of the range. Strings stop at the first zero, `uchar` arrays keep all their bytes and numbers follow their type and the current byte order. Wildcards and regular expressions apply to narrow strings. Case is handled in ASCII. Results are non-empty and do not overlap. A write invalidates the current search.
- **Results.** `local TFindResults r = FindAll("ab");` provides `r.count`, `r.start[i]` and `r.size[i]`. `FindStrings` returns a `TFindStringsResults` that also has `r.type[i]` for ASCII and UTF-16, aligned to the start of the range. Positions and sizes are in bytes. The limit is 100,000 results per list, subject to the memory budget.
- **Changes.** `ReplaceAll` inserts literal bytes and can pad short replacements with zeros. `HexOperation` infers the width from the operand, for example `(ushort)1` for two bytes. `SortRecords` sorts records with a fixed key and `SortLines` uses the encoding of the text view, or UTF-8 by default. These four script commands accept 64 KiB at most for input and output. A size change requires a resizable target.

### Virtual folder for 010 templates

By default, the `/` folder contains only the name of the target document if it is associated with a file. To provide another list of names, add `--list-directory DOSSIER` after the `.bt` template or the `.1sc` script in batch mode. This permission applies to one run. The folder must be a regular folder and contain at most 1,024 entries. HexaForge ignores symbolic links and special files. The template receives the direct names in UTF-8 and the type of each entry. It receives neither the file data nor the contents of subfolders.

```sh
./target/release/hexaforge --batch --script examples/scripts/inventaire.1sc \
  --list-directory examples/formatting --arg "*.cpp;*.c" --exit
```

The [inventory script](../../examples/scripts/inventaire.1sc) displays `capteurs.cpp` and `mesure.c`. The expression `local TFileList fl = FindFiles(".", "*.cpp;*.c");` captures the sorted list. Masks accept `*` and `?`. Use `fl.filecount` and `fl.file[i].filename` to go through the results. Subfolders appear separately, regardless of the mask, in `fl.dircount` and `fl.dir[i].dirname`. Indexes start at zero. A new assignment to `fl` refreshes the list.

**All operations on these names stay in memory.** `FileExists` and `DirectoryExists` query the virtual folder. `MakeDir` creates missing parent folders in it. `RenameFile` and `DeleteFile` act only on the names provided to the working copy. `GetWorkingDirectory`, `SetWorkingDirectory` and their `W` variants change or read the current path of this copy. `GetTempDirectory` and `GetTempFileName` reserve names that belong to the template. None of these operations changes the application folder or the originals.

### Environment for 010 templates

Open [station-env.bt](../../examples/models/station-env.bt) on [thermo.hfm](../../examples/catalogue/thermo.hfm). Click **Environment…** next to **Console**. Define `station` by choosing **Text** and enter `Nice`. Confirm, then press **F5**. The console shows the station, then **contrôle**. A new run finds **Nice** again.

`GetEnv` reads the values of this tab as text. A missing name gives an empty string. `SetEnv` writes to the private copy of the run and returns zero on success. The template does not access any system environment variable. The limit is 64 variables, with 64 bytes per name and 1,024 bytes per text.

`OffsetGetStart` gives the start of the range in the file. `OffsetGetLimitSize` gives its size, or zero if it extends to the end of the document. `IsDrive`, `IsPhysicalDrive`, `IsLogicalDrive` and `IsProcess` query the kind of source reported by the host. `GetFileAttributesUnix` and `GetFileAttributesWin` use the metadata captured when the file was opened. They return `FILEATTR_INVALID` if the information is missing.

`RequiresFile()` stops a script started without a target. The `--new` option provides an empty target. `RequiresVersion` compares the requested version with that of the 010 Editor 17.0.3 reference. Use `function_exists` to check whether each function is actually available.

## Reads and strings in the 010 API

Apply [lectures.bt](../../examples/models/lectures.bt) to `02 41 42 0D 0A 00 00 43 00 00 90 C3 7F`. In **Variables**, the title is `AB`, the wide string is `C` and the first instruction is `nop`. The template skips this instruction and places **suivante** on byte `C3`.

- `ReadString`, `ReadWString`, `ReadLine` and `ReadWLine` read at an address relative to the range without moving the current position. `-1` omits the maximum length. The template limit remains active, with 4 KiB per value by default. `ReadLine(pos,-1,false)` excludes the line ending. `ReadStringLength` and `ReadWStringLength` also count the terminator if it is reached.
- `FSeek` and `FSkip` are used as statements at the top level. `FSkip` accepts a negative offset. Leaving the range stops the template with a diagnostic. `ReadQuad` and `ReadUQuad` are the 64-bit variants of the signed and unsigned readers.
- `IsBigEndian`, `IsLittleEndian`, `IsBitfieldLeftToRight`, `IsBitfieldPaddingEnabled` and `BitfieldGetCurrentShift` report the read state. Without padding, the shift stays between 0 and 7. After `DisasmSetMode`, the `DisasmOpSizeFromFile` and `DisasmOpStringFromFile` functions return zero and an empty string if the instruction is truncated.

Apply [chaines.bt](../../examples/models/chaines.bt) to `69 6D 67 5F 34 32 2E 62 69 6E 00 05 A0`. The first line is named **Image 42**. The template copied the text into a local buffer, isolated the number with a regular expression and built the label with `SPrintf`.

- `ReadBytes`, `Memcpy`, `Memset` and string copies require a writable local destination. Character and byte arrays have a fixed capacity. A raw copy keeps the bytes after a zero, while string searches and comparisons stop at the first zero.
- `ConvertDataToBytes(valeur,tampon)` writes a number into a local byte array, returns the width written and keeps the rest of the buffer. For an expression, specify the type with a cast such as `(float)(x / 2.0)`. `ConvertBytesToHFloat`, `ConvertBytesToFloat` and `ConvertBytesToDouble` read the first 2, 4 or 8 bytes of a local array or a byte field. All these conversions follow `BigEndian()` and `LittleEndian()` without moving the cursor.
- `SubStr`, `StrDel`, `Strchr` and `Strstr` use byte indexes. The wide variants count UTF-16 units. The classification and case functions handle single-byte ASCII, and characters that fit in one unit in wide mode.
- `RegExMatch` tests the whole string and returns `-1` for an invalid pattern. `RegExSearch` writes the length to a local integer and returns the first position, `-1` if the pattern is not found or `-2` if it is invalid. The wide variants have the `W` suffix. The Rust regex engine excludes backreferences and look-around assertions.
- The `FileNameGet…` and `FileNameSetExtension` functions handle both path separators without reading the disk. `IntToBinaryStr` produces up to eight groups of eight bits. `BinaryStrToInt` accepts spaces between groups.

### Extracting the columns of a reading

Open [releve.txt](../../examples/models/releve.txt) with the [releve.bt](../../examples/models/releve.bt) template. Use **F5**, then **Console**. To repeat the test in read-only mode from the terminal, run the following command.

```sh
./target/release/hexaforge --batch --read-only examples/models/releve.txt --text --template examples/models/releve.bt --exit
```

The name **Lyon Centre** contains a space. The `%[^;]` conversion keeps the whole name up to the separator. The next two sets read the date and the time. The `%lf` and `%x` conversions read the temperature and the options. All five values must be present before the template displays **21.5 °C** and **Actif | Interieur**.

- `SScanf(texte, format, ...)` receives local variables without `&`. Assignments that already succeeded are kept if reading stops. The result counts the assignments. An incorrect format, an incompatible type or a buffer that is too short gives an error. Reading uses a copy of the input string.
- Widths count bytes. The recognized conversions are `%d`, `%i`, `%u`, `%o`, `%x`, `%X`, `%f`, `%e`, `%E`, `%g`, `%G`, `%c`, `%s`, `%[…]`, `%[^…]` and `%%`. An asterisk after the percent sign ignores the result of the field. The width of the local variable determines the numeric storage.
- `EnumToString` gives the name that matches the value, or an empty string. `EnumFlagsToString` separates names with a vertical bar surrounded by spaces and keeps unknown bits in hexadecimal. `EnumStringToFlags` combines the values with a bitwise OR and reports any unknown name.

### Converting a character set

`ConvertString("Été", CHARSET_UTF8, CHARSET_ANSI)` returns the bytes `C9 74 E9`. The `CHARSET_*` names refer to the character sets of the text view. The internal numbers are not portable between editors. An incorrect sequence or a character missing from the destination set causes an error. Custom tables and Korean Johab are unavailable. Use `StringToWString` and `WStringToString` for UTF-16.

`GetFileInterface()` returns `Hex`, `Text` or `Unicode` depending on the view at launch. `GetFileCharSet()` gives the current character set, with `CHARSET_ASCII` in hex view. The UTF-16 and UTF-32 views correspond to `Unicode` and `CHARSET_UNICODE`.

`ConvertASCIIToEBCDIC` and `ConvertEBCDICToASCII` convert a byte using the IBM 037 table. `ConvertASCIIToUNICODE` and `ConvertUNICODEToASCII` process the requested number of characters, including zeros. The Unicode byte array takes up twice this length, in little-endian order by default or in big-endian order if the fourth argument is `true`. The `W` variants use a local array of `ushort` or `wchar_t`. The rest of the buffer is kept. A word greater than 255 cannot be reduced to a single byte.

### Lines and columns in text view

Open [capteurs.cpp](../../examples/formatting/capteurs.cpp), switch to text view with **Ctrl+E** if needed, then apply [lignes.bt](../../examples/models/lignes.bt) with **F5**. Click **identifiant** in the structure to select `Capteur`. The console shows line 3, column 8 and address `0x1C`. To get the same report without opening a window, run from the repository root

```sh
target/release/hexaforge --batch --read-only examples/formatting/capteurs.cpp \
  --text --template examples/models/lignes.bt --exit
```

- Lines and columns in the 010 API start at zero. `TextGetNumLines` counts logical lines, including an empty last line after a line break. Word wrap does not change the result. `TextGetLineSize(ligne,false)` excludes the line-ending bytes, which are included by default.
- `TextLineToAddress`, `TextColumnToAddress`, `TextAddressToLine` and `TextAddressToColumn` use byte addresses relative to the analyzed range. The first line starts after the byte order mark, if any. Columns take tabs into account. A column that is too large refers to the last character of the line. In hex view, the six position and size functions return `-1`.
- `TextReadLine(tampon,ligne,maximum[,inclureFin])` copies the original bytes. `TextReadLineW` decodes the text and counts UTF-16 units without splitting a surrogate pair. The line ending is included by default. A missing line or the hex view gives an empty read of length zero. Both functions leave the read position unchanged.

## Execution settings

Go to **Templates → Settings → Template execution…** or **Tools → General settings → Files and templates → Execute**. **Apply** stores the choices in the file preferences. **Cancel** closes the window without changing them.

- **#warning directives** offers **Show**, **Hide** and **Treat as errors**. The last choice stops preparation before the data is read and keeps the original line, including in an include. `Warning()` messages and errors remain visible whatever you choose.
- **Templates → Settings → Include folders…** opens the ordered list of locations. The template’s folder takes priority. Adding a folder does not grant any read permission. See the [template permissions](#template-permissions).
- **Open the output window** offers opening manually, on error, for any template message or on every run. The **If the template issues a message** mode includes errors and warnings. The simple summary of the number of fields does not open the window. You can also open the window from **Console**. You can view, copy and clear the last 40 messages.
- Turn off **After a successful run, return to the target document** to keep the source active after **F5**. The result remains available through **Show**. If an error occurs, choose whether to go to the reported line and, independently, whether to turn off **Auto**. A background rerun never changes the active tab to show a diagnostic.

## Console and read context

[console.bt](../../examples/models/console.bt) applies to the same bytes as [chaines.bt](../../examples/models/chaines.bt). Open **Console** in the **Templates** panel. The template displays the document name, its size, the name read and the options `0xA005`. A warning reports that bit 15 is set.

- `Printf` adds text and returns the number of UTF-8 bytes written. `OutputPaneClear` clears only the text of the current run. `Warning` adds a warning and `StatusMessage` replaces the last status. The console receives these results after a successful run. Each run accepts 64 KiB of text and 40 warnings at most. `Assert(condition, message)` stops the template if the condition is false. The message is optional.
- At launch, the template receives the names of both documents, the grid width, the sector size and the state of the target. Positions are relative to the analyzed range. `AddressLocalToFile` and `AddressFileToLocal` add or subtract its displayed base. The selection is limited to its intersection with the range. The cursor position is moved to the nearest bound if it is outside.
- Visible bookmarks that lie entirely within the range are numbered from zero. The `GetBookmark…` functions query their name, type, position, colors, array size and cursor tracking. Template arguments are passed through the engine request. Without arguments, `GetNumArgs()` is zero and `GetArg` returns an empty string.
- This information stays as it was at launch while you browse deferred pages. Run the template again to refresh the values after moving the cursor or changing a bookmark.

## Presentation and placement

Apply [presentation.bt](../../examples/models/presentation.bt) to [thermo.hfm](../../examples/catalogue/thermo.hfm). The two signature bytes appear in hexadecimal, the version in decimal and the measurement as **215 (0xD7)**. Calculations keep the integer value 215.

`DisplayFormatBinary`, `DisplayFormatDecimal`, `DisplayFormatDecimalHex`, `DisplayFormatHex` and `DisplayFormatOctal` choose the format of the integers declared afterward. Save the choice with `GetDisplayFormat()`, then restore it with `SetDisplayFormat`. A field or type attribute takes priority.

`SetForeColor`, `SetBackColor` and `SetColor` set colors in `0xBBGGRR` format. `GetForeColor` and `GetBackColor` return the original components. `SetStyle` chooses a color from the palette and `GetStyle` returns the active style or `sNone`. You can query style colors with `GetStyleBackColor` and `GetStyleForeColor`. Built-in styles leave the text color undefined. The HexaForge theme is dark. `ThemeAutoScaleColors(ThemeIsDark(), 0.6)` reduces the background components to 60%. This adjustment is optional. The default factor is 0.5 when the function is enabled.

Apply [attributs.bt](../../examples/models/attributs.bt) to `02 19 00 03 0A 0B 0C 7F`. In **Structure**, the **En-tête** line shows version 2. The **Niveau** field displays 50 for the stored value 25. Double-click this line, enter `120` and confirm. The two bytes become `3C 00`. **F5** refreshes the result and **Ctrl+Z** undoes the change.

- `name` and `comment` accept text, a function or an expression in parentheses. The displayed name remains separate from the path used by the template. The **Structure** search accepts both. `format` accepts `decimal`, `hex`, `decimalhex`, `octal` and `binary`.
- `style` selects a color from the HexaForge palette. The styles `sHeading1` to `sHeading4`, `sSection1` to `sSection4`, `sMarker` and `sData` have a variant with the `Accent` suffix. `sNone` removes the inherited style. `fgcolor` and `bgcolor` accept a color in `0xBBGGRR` format, a constant such as `cRed` or a calculation such as `(this==127?cGreen:cRed)`.
- `open=true` and `open=false` set the initial state. `open=suppress` excludes the group from expanding everything. `hidden=(this==0)` hides a field without removing it from calculations. `warn=false` hides the empty structure diagnostic.
- `pos` starts from the beginning of the analyzed range. `localpos` starts from the beginning of the current structure or union. Both attributes preserve the sequential position. In the example, **repere** and **Fin du bloc** refer to the same byte. **Données** is read on demand from the fourth position.
- `size=Taille` calls a function before reading the members. It can use `startof` and the integer readers `ReadByte`, `ReadUByte`, `ReadShort`, `ReadUShort`, `ReadInt`, `ReadUInt`, `ReadInt64` and `ReadUInt64`. These reads respect the allowed range and the byte order. Without an explicit address, they read at the current position.
- `read` customizes the summary of a structure or the value of a field. A function can return a string. You can also provide an expression such as `Str("%04X",this)` directly. The `Str` conversions cover `%d`, `%i`, `%u`, `%x`, `%X`, `%o`, `%c`, `%s`, `%%` and width with padding.
- A custom read on its own locks editing of the value. On a fixed-size integer, `write` accepts a function `void Enregistrer(Type &brut, string saisie)` or an inline assignment such as `(this=Atoi(value)-1)`. Only the entered text and the original value are available in the isolated conversion context. The engine checks the width, the byte order and the document revision before writing. Custom floating-point conversions and writes of whole structures are not offered.

## Strings, dates and instructions

To try [formats.bt](../../examples/models/formats.bt), paste these 36 bytes into an empty document in hexadecimal mode.

```text
48 46 00 4C 00 79 00 6F 00 6E 00 00 00 5D 58 00
3E 00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E
0F 89 D8 90
```

In **Variables…**, **titre** is `"HF / Lyon"`. The tree shows February 29, 2024, the measurement 1.5 and a GUID. The last three bytes contain two instructions. Select **instructions[1]** to go to the last byte.

### Strings and characters

- `string nom;` and `char nom[];` read up to and including the null byte. `wstring ville;` and `wchar_t ville[];` look for a null UTF-16 unit, following the byte order. `wchar_t ville[8];` always reserves 16 bytes. The first zero stops the display. The units after it remain accessible by index.
- Local strings can be assigned, compared and concatenated with `+` or `+=`. Prefix a wide constant with `L`, for example `L"été"` or `L'é'`. The usual C escapes, octal numbers of one to three digits and `\x` followed by one or two hexadecimal digits are recognized. A character constant takes up exactly one unit.
- `Strlen` measures bytes and `WStrlen` measures UTF-16 units before the zero. `StringToWString` and `WStringToString` convert between UTF-8 and UTF-16. Invalid sequences appear with a replacement character. Indexing keeps the original units. Local character arrays have a fixed capacity that is checked on each assignment.

### Dates and identifiers

The `DOSDATE` and `DOSTIME` types take up two bytes each. `time_t` and `time64_t` interpret signed Unix seconds on four or eight bytes. `FILETIME` and `OLETIME` take up eight bytes. Unix and Windows timestamps are displayed in UTC. An impossible date keeps its hexadecimal representation in the tree. `GUID` reads sixteen bytes and `GUIDToString` returns the identifier in braces. The byte order applies to the first three groups. `hfloat` or `HFLOAT` reads a sixteen-bit IEEE 754 floating-point number, which you can edit like other floating-point numbers.

Apply [dates.bt](../../examples/models/dates.bt) to [horodatage.bin](../../examples/models/horodatage.bin). The console displays **February 29, 2024, at 12:34:56 UTC**. You can compare the result with the [Pattern version](../../examples/models/horodatage.hexpat).

- `DosDateToString`, `DosTimeToString`, `TimeTToString`, `Time64TToString`, `FileTimeToString` and `OleTimeToString` accept an optional mask. For the opposite direction, use for example `StringToDosDate("29/02/2024", jour, "dd/MM/yyyy")` with a local variable `DOSDATE jour`. The six `StringTo…` functions return zero on success. Incorrect input returns -1 and leaves the destination intact. A DOS time rounds seconds down to the nearest even value and a DOS date covers the years 1980 to 2107.
- `GetCurrentDate`, `GetCurrentTime` and `GetCurrentDateTime` read the local clock. `GetDefaultDateFormat`, `GetDefaultTimeFormat` and `GetDefaultDateTimeFormat` give the engine’s formats, respectively `MM/dd/yyyy`, `hh:mm:ss` and `MM/dd/yyyy hh:mm:ss`.
- Use `d`, `M`, `h`, `m`, `s` for the day, month, hour, minutes and seconds. Double the letter to force two digits. `yy` and `yyyy` set the year, `z` or `zzz` the milliseconds. `AP` and `ap` switch to the twelve-hour clock. Day and month names are in English, short with three letters and full with four. Put literal parts between apostrophes. The mask is limited to 1,024 bytes.
- `StringToGUID(texte, destination)` expects the five hexadecimal groups in braces. The destination is a local GUID or a local array of sixteen bytes. In an array, the first three groups follow the current byte order. On failure, the function returns -1 without modifying the destination.

### Instructions as fields

`DisasmSetMode(DISASM_X86_64);` sets the mode of the `Opcode` fields that follow. A declaration can override it for a single field, for example `Opcode instruction <disasm=(DISASM_ARM_32 | DISASM_OPTION_ARM_THUMB)>;`. The available modes are `DISASM_X86_16`, `DISASM_X86_32`, `DISASM_X86_64`, `DISASM_ARM_32` and `DISASM_ARM_64`. The `DISASM_OPTION_ATT` option selects AT&T syntax on x86. ARM applies the template’s byte order.

A simple field consumes one instruction. In `Opcode bloc[12];`, 12 is the length in **bytes**. Each instruction gets its own field, position and size. `DisasmNumOps(bloc)` gives their count and `DisasmOpString(bloc[0])` gives the text of the first one. Instructions remain read-only. The end of an array or of the selection is a strict limit. An incomplete or invalid instruction stops the analysis at its address. The usual limits on time and number of fields apply.

In a script, `DisasmSetMode` and `DisasmGetMode` select and read back the mode. `DisasmOpStringFromFile(position)` and `DisasmOpSizeFromFile(position)` read the working document without moving the cursor. After `RunTemplate`, the script can also query the visible `Opcode` fields with `DisasmNumOps` and `DisasmOpString`. A write that changes the data invalidates this listing. Run the template again to recalculate it.

The HexaForge extensions `DisasmOpStringFromBuffer(tampon, décalage, adresse)` and `DisasmOpSizeFromBuffer(tampon, décalage, adresse)` read a `char[]` buffer or a byte string, including zeros. The optional offset is zero by default. The address of the instruction is used to calculate jumps and defaults to the value of the offset. If decoding is impossible, you get an empty string and a size of zero.

The [reading script](../../examples/instructions/lecture.1sc) compares the two methods on six instructions.

```sh
target/release/hexaforge --batch --read-only examples/instructions/somme.bin --script examples/instructions/lecture.1sc --exit
```

## Field size and position

Apply [positions.bt](../../examples/models/positions.bt) to the bytes `42 07 34 12`. In **Variables…**, the copy of the code is 66, the **valeur** field starts at byte 2 and the **entete** structure takes 4 bytes. These results stay the same if the four bytes form a selection in the middle of the file.

- `startof(entete.detail.valeur)` returns a position in bytes from the start of the analyzed range. A local variable has no address in the document.
- `sizeof(entete)` measures the bytes already declared, including in a variable-size structure. On a type, for example `sizeof(unsigned short)`, the calculation requires a fixed size that can be deduced from the declarations. A simple union takes the size of its largest member.
- `exists(lignes[i])` tests for a declaration at the requested index. An index past the last element gives zero. Reading a deferred member keeps the displayed page. `function_exists(lireCode)` checks for a template function or an available built-in function.
- `this` refers to the structure or union being read and is `NULL` at the root. `parentof(this)` goes up to the enclosing structure. On a top-level field, the missing parent triggers an error. The function in the example receives a read-only reference to the file structure.
- C pointers and direct multidimensional arrays are rejected. To read a matrix, declare for example `struct Ligne { ushort cellules[8]; }; Ligne lignes[4];` then use `lignes[1].cellules[2]`.

## Declarations and parameters

Apply [parametres.bt](../../examples/models/parametres.bt) to `03 10 11 12 20 21 01` and open **Variables…**. The **premier** block consumes three bytes. **suivant** uses the default length of two bytes. The local structure **bilan** takes no space in the file. Its counter **bilan.total** is 6 after the three calls to **ajouter**.

- The declarations `unsigned short a, b;`, `struct Point { int x, y; } debut, fin;` and `local int n = 1, m = n+1;` follow the source order. A structure or union can be announced before its definition. Recursion is limited in depth and must stop based on the data.
- A structure or union accepts up to sixteen integer parameters. For example, `struct Bloc(int n=2) { ubyte valeurs[n]; };` is declared with `Bloc a(4);` or `Bloc b;`. In the current profile, explicit arguments and a deferred size cannot be combined on the same declaration.
- Optional parameters go last. A reference such as `int &total` refers to a modifiable local integer variable of the same type, including a member of a local structure. A reference can be passed to another function. Constants, expressions without a location and document fields are rejected as modifiable references.
- `local Point p;` initializes its integer members to zero. Local structures can contain simple nested structures. Local arrays other than byte or character arrays, local unions and references to whole local structures remain outside the profile. [Repeated declarations](#on-demand-structures) and [flags enums](#field-controls) keep their respective indices and masks.

## Bit order and padding

Apply [bits.bt](../../examples/models/bits.bt) to the bytes `D5 79 07`. The template reads the **Alerte** mode, two flags and a counter of 121. The flag editor changes the four bits of **options** that straddle the first two bytes. The inspector shows the reading direction and whether padding is present.

- By default, `LittleEndian()` fills units from right to left and `BigEndian()` from left to right. `BitfieldLeftToRight()` and `BitfieldRightToLeft()` choose the direction for the declarations that follow. A new byte order call restores the associated direction.
- With padding, a change in type width or a lack of room in the unit starts a new unit. `BitfieldDisablePadding()` switches to a continuous stream, including between consecutive structures. `BitfieldEnablePadding()` restores the units. A change of direction or mode starts at the next available byte.
- `ubyte : 3;` skips three bits. An enum can be declared directly, for example `enum <ubyte> Etat { Off=0, On=2 } etat : 2;`. An enum type that is already declared can also be used with an explicit width. The masks of `edit=flags` must fit in the reserved bits.
- `BitfieldSetAutoCheckBox(false)` prevents check boxes from being added automatically to single-bit fields declared afterward. `BitfieldSetAutoCheckBox(true)` restores this and `BitfieldGetAutoCheckBox()` reads its state. The setting is specific to the current analysis.

## Sections and virtual files

Apply [sections.hexpat](../../examples/models/sections.hexpat) to a document or selection of at least sixteen bytes. In **Structure**, open **Sections…**. The template keeps the original packet and assembles a preview that starts with `HF01`. The rest comes from the last twelve bytes of the packet.

- **Main section** shows the target range. Its addresses take the document base into account. **Open range** creates a read-only snapshot of it.
- **Computed sections** shows the data built by the template, each starting from zero. Choosing a field goes to its page and marks its bytes. Each page contains up to 256 bytes in hexadecimal and ASCII.
- **Virtual files** lets you browse the folders and find the original range. Select `export/donnees.bin` and choose **Open in memory**. The tab contains an independent, editable copy of the twelve bytes. Its label does not set any save path. The same command is available on computed sections.
- The `builtin::std::mem::create_section("name")` function returns an identifier. Number 0 refers to the main range, which is read-only. `get_section_size`, `set_section_size`, `copy_to_section`, `copy_value_to_section` and `delete_section` use the same prefix. Copies between sections take offsets relative to each one. A value copy accepts a UTF-8 string or a field that is already declared. Place the fields with `Type name @ position in identifier;` after you finish writing to the section.
- `builtin::hex::core::add_virtual_file("folder/file", field)` keeps a copy of the field. Relative paths accept up to 16 components and 512 bytes. Ambiguous paths, duplicates and collisions between files and folders are rejected. The file system is never accessed.
- Each analysis allows up to 128 section creations and 512 virtual files. A section or an extract takes at most 8 MiB. Copies are limited to 64 MiB in total and the retained data remains subject to the template memory budget. Changing the target invalidates the preview. Extracted tabs keep their data.

### Read memory and the selection

Open [thermo.hfm](../../examples/catalogue/thermo.hfm) and load [piste.hexpat](../../examples/models/piste.hexpat). Go back to the **thermo.hfm** tab, select its five bytes with **Ctrl+A**, then press **F5**. In **Console**, the `HF` signature comes before the measurement of 21.5 °C and the position of the selection. A selection in the template text does not change the data selection.

```sh
./target/release/hexaforge --pl run examples/models/piste.hexpat examples/catalogue/thermo.hfm --base 0x1000
```

The following calls use the `builtin::std::mem::` prefix. They read the range as frozen when the template starts.

- `base_address([section])` and `size([section])` give the first address and the length in bytes. Reads and searches use **the displayed addresses**. `@ 0` placements and copies between sections keep their relative offsets. A computed section starts at zero.
- `read_unsigned(address, width, order[, section])` and `read_signed` read from 1 to 16 bytes. Orders 0, 1 and 2 mean native, big endian and little endian respectively. `read_bits(address, offset, width)` applies the template's order. The offset ranges from 0 to 7 and the bit range must fit in 16 bytes. `current_bit_offset()` is zero on a byte boundary.
- `read_string(address, length[, section])` keeps embedded zeros and requires valid UTF-8 text of at most 64 KiB.
- `find_sequence_in_range(rank, start, end, byte, …)` and `find_string_in_range(rank, start, end, text)` return the address of the pattern or `-1`. The rank starts at zero and the end is excluded. In `ababa`, the second `aba` starts at offset 2. Searches work in 64 KiB blocks, accept a pattern of at most 64 KiB and share the copy budget.

In `builtin::std::string`, `length(text)`, `at(text, index)` and `substr(text, start, length)` count bytes. Index `-1` refers to the last byte. The absolute value of the index must stay below the length. A substring that cuts a character causes a diagnostic. `parse_int(text, base)` accepts bases from 2 to 36 and returns zero if the text does not represent a signed 128-bit integer. Local `str` and `auto` variables let you reuse these texts.

`builtin::hex::core::get_selection()` returns `u128(-1)` when there is no selection in the target, notably on the command line. For a selection, `zone >> 64` gives the address of the first byte and `u64(zone)` gives the length. Only the part shared by the selection and the template range is visible.

### Pattern function checks

The [103 functions in the catalog](../imhex.md#pl) are checked by group on local inputs. The table lists the tests that specify their behavior in HexaForge. Size limits, accepted formats and resource isolation are described in the following sections.

| Group | Count | Tests |
|---|---:|---|
| `builtin::std` | 6 | [Environment](../../crates/models/tests/pattern_environment.rs) and [variable arguments](../../crates/models/tests/pattern_flow.rs) |
| `std::core` | 16 | [Fields and presentation](../../crates/models/tests/reflection.rs) |
| `std::file` and `hex::http` | 11 | [Virtual files and prepared responses](../../crates/models/tests/files.rs) and [command line](../../crates/app/tests/terminal.rs) |
| `std::hash` | 4 | [CRC](../../crates/models/tests/conversion.rs) |
| `std::math` and `std::random` | 28 | [Calculations and distributions](../../crates/models/tests/math.rs) |
| `std::mem`, `std::string` and `hex::core` | 22 | [Reads and strings](../../crates/models/tests/memory.rs), [sections](../../crates/models/tests/sections.rs) and [conversion to real numbers](../../crates/models/tests/math.rs) |
| `std::time` | 5 | [Calendar](../../crates/models/tests/time.rs) |
| `hex::dec` | 10 | [Encodings and symbols](../../crates/models/tests/conversion.rs) and [decompression](../../crates/models/tests/compression.rs) |
| `hex::prv` | 1 | [Source information](../../crates/models/tests/decoders.rs) |

### Working files and web responses

With [rapport.hexpat](../../examples/models/rapport.hexpat) and [thermo.hfm](../../examples/catalogue/thermo.hfm), open **Sections → Virtual files → export → mesure.txt**. The 27 bytes contain two lines of text. **Open in memory** creates an editable tab. Use **Save as** to keep a copy on disk.

```sh
./target/release/hexaforge --pl run examples/models/rapport.hexpat examples/catalogue/thermo.hfm --extract export/mesure.txt -o mesure.txt
```

The `builtin::std::file` group works in a space private to the template run. A name refers to a virtual file. No call in this group resolves a path on the machine. A copy supplied as input and a file produced by `add_virtual_file` are accessible there. The remaining files appear in the report. A write, resize or deletion never changes the source.

- `create_directories(path)` creates the parent folders. Use relative names and forward slashes. `open(path, mode)` returns an identifier. Mode 1 opens for reading, mode 2 for reading and writing on an existing file, and mode 3 creates or empties the virtual file.
- `read(id, size)` reads up to 64 KiB from the current position and stops at the end of the file. `write(id, value)` writes the bytes of a field, a text or a binary string. Identifiers of the same file share its content and keep independent positions.
- `seek(id, position)` moves the position, counted from the start. `size(id)` returns the length in bytes. `resize(id, size)` cuts the content or adds zeros. Writes to memory are immediate. `flush(id)` checks that the file is open. `close(id)` closes an identifier and `remove(id)` deletes the writable virtual copy and closes all its identifiers.
- The limits per run are 64 files open at the same time, 512 files, 512 folders and 8 MiB per file. The memory and copy budgets still apply. A `try` block that fails restores the files' previous content and positions.

The **run** and **format** commands accept up to 64 resources and 32 MiB in total. The following options take separate arguments.

| Option | Effect |
|---|---|
| `--file NAME PATH` | Supplies a copy of the local file under the given virtual name. |
| `--response URL PATH` | Associates a local file with an exact HTTPS URL to replay a response offline. |
| `--fetch URL` | Explicitly requests a direct HTTPS download of this URL before evaluation, without redirection. This option does not change the desktop preferences. |
| `--extract NAME` | With **run**, writes the bytes of the virtual file to standard output or to the new file chosen with `-o`. With `-v`, template messages go to standard error. |

`builtin::hex::http::get(url)` reads only the response prepared for this address, including its parameters. A second call returns the same data. Each response is limited to 64 KiB. An address that was not supplied triggers an error. Templates started from the desktop have no response by default.

### Convert and check a message

The [cafe.hexpat](../../examples/models/cafe.hexpat) template translates the five bytes `FE 00 7F 81 FF` of [cafe.bin](../../examples/models/cafe.bin) into "Café". It re-encodes the message in a section, calculates the CRC-32 `611170CB` and decodes a C++ name. In **Sections**, compare **Message réencodé** with the original data.

- `builtin::hex::dec::decode(field, encoding)` and `encode(text, encoding)` accept an editor encoding name such as `UTF-8`, `UTF-16 LE`, `ASCII` or `ISO-8859-1`, or a table built into the template. A missing entry gives an error. The values of a table used for writing must be distinct and none may be the prefix of another. The text must stay identical after re-encoding and decoding. The limit is 64 KiB for both input and output.
- The binary string returned by `encode` keeps all the bytes. You can store it in `auto` or `str`, extract part of it with `substr`, pass it to a function or copy it to a section. The console shows its bytes in the form `\xFE\x00`. To get the text back, call `decode` with the same encoding.
- `builtin::hex::dec::demangle(symbol)` uses the editor's converter for Itanium C++, MSVC, Rust and D. Unrecognized names are kept. The symbol can take up to 4,096 bytes.
- The four functions `builtin::std::hash::crc8`, `crc16`, `crc32` and `crc64` take, in order, the data, the initial value, the normal polynomial without its leading bit, the final XOR and the input and output reflection flags. A field supplies its raw bytes, even if its presentation shows a label. Texts supply their UTF-8 bytes. The section copy limits apply.

### Examine and present fields

Apply [thermometre.hexpat](../../examples/models/thermometre.hexpat) to [thermo.hfm](../../examples/catalogue/thermo.hfm). The **Température · 21.5 °C** row repeats the `capteur.dixiemes` field at the top level. Both rows refer to the same bytes `D7 00` and can still be selected separately. The label includes the measurement in degrees, while the value column shows the stored integer, `215`.

The following calls belong to `builtin::std::core`.

- `member_count(field)` gives the number of direct members. `has_member(field, name)` looks for the declared name, including `"[1]"` for an array entry. `array_index()` provides the current index starting from zero, or zero outside an array. `is_valid_enum(field)` checks that the value is declared in its enum.
- `has_attribute(field, name)` and `get_attribute_argument(field, name, index)` read the declared attributes, including those inherited from the type. A missing attribute gives an empty text when read. An out-of-range index on an existing attribute causes a diagnostic. `formatted_value(field)` returns the value shown in the structure.
- `set_display_name(field, text)`, `set_pattern_comment(field, text)` and `set_pattern_color(field, color)` act on the presentation. The field path and the bytes stay the same. The three low-order bytes of the color correspond to red, green, then blue. `set_pattern_palette_colors(color, …)` defines a cyclic sequence. `reset_pattern_palette()` goes back to the first color. An explicit color takes priority.
- `set_endian(order)` sets the order of the reads that follow. The values 0, 1 and 2 mean native, big endian and little endian. `get_endian()` returns 1 or 2. A `be` or `le` prefix on a field still takes priority for that field.
- `execute_function(name, …)` calls a function defined in the loaded template. `insert_pattern(field)` repeats a named member of a group already read in the current scope, with its descendants and their positions. Name conflicts are rejected. This operation does not move the read position. If a `try` block fails, insertions and presentation changes are undone along with the block's reads.

### Convert a Unix date

The file [horodatage.bin](../../examples/models/horodatage.bin) contains a signed eight-byte integer in little endian. Run [horodatage.hexpat](../../examples/models/horodatage.hexpat) to display February 29, 2024 at 12:34:56 UTC, its equivalent in your time zone and the original value `1709210096`.

```sh
./target/release/hexaforge --pl run examples/models/horodatage.hexpat examples/models/horodatage.bin
```

The `builtin::std::time` group has five functions.

- `epoch()` reads the current time in whole Unix seconds. `to_utc(seconds)` and `to_local(seconds)` truncate fractions toward zero. The result is a structured date on 128 bits in the template's byte order. An out-of-range value gives zero.
- `format(mask, date)` produces a string. Common directives are `%Y-%m-%d` for the day and `%H:%M:%S` for the time. Day and month names are in English. An unknown mask or an invalid date gives `Invalid`. The mask is limited to 1 KiB and the result to 64 KiB.
- `to_epoch(date)` always interprets the date in **local time**. Use `to_epoch(to_local(seconds))` to return to the same instant. The daylight saving time flag distinguishes the two occurrences of an hour when clocks go back to standard time. An invalid date gives `-1`.

Conversions use Jiff's Gregorian calendar, without leap seconds. Only valid dates are accepted. The structure encodes, in order, the seconds, minutes, hours, day of the month, month starting from zero, year since 1900 on two bytes, day of the week starting from Sunday, day of the year starting from zero on two bytes and daylight saving time flag. The five remaining bytes are zero.

### Decompress a block

Open [mesures.json.zlib](../../examples/models/mesures.json.zlib) and apply [decompression.hexpat](../../examples/models/decompression.hexpat) with **F5**. In **Structure → Sections…**, choose **Relevé JSON**, then the virtual file **mesures.json**. **Open in memory** creates an independent tab from it. The console shows 113 bytes consumed, 135 bytes produced and the third measurement, 550.

```cpp
padding bloc[builtin::std::mem::size()] @ 0;
auto id = builtin::std::mem::create_section("Relevé JSON");
auto lus = builtin::hex::dec::zlib_decompress(bloc, id, 15, 4096);
auto taille = builtin::std::mem::get_section_size(id);
padding donnees[taille] @ 0 in id;
builtin::hex::dec::Json<donnees> station @ 0 in id;
```

The first argument refers to a field already read and the second to a computed section that can still be modified. The last, optional argument sets the output cap in bytes, here 4,096. Without it, the cap is 8 MiB per operation. The template's memory and time budgets also apply. Each function returns the number of bytes consumed in the source. For stream formats, reading stops at the end of the first stream. Delimit the block exactly for LZF and raw LZ4.

| `builtin::hex::dec` function | Arguments after the field and section |
|---|---|
| `zlib_decompress` | Required window, then optional cap. For zlib, use 0 or 9 to 15. For raw DEFLATE, use −15 to −9. For gzip, use 25 to 31. To detect zlib or gzip, use 41 to 47. |
| `bzip_decompress` | Optional cap for a bzip2 stream. |
| `lzma_decompress` | Optional cap for an XZ or standalone LZMA stream. The decoder has 32 MiB of working memory. |
| `zstd_decompress` | Optional cap for a Zstandard frame. The window is limited to 8 MiB. |
| `lz4_decompress` | `true` for a frame or `false` for a raw block, then optional cap. |
| `lzf_decompress`, `dcl_decompress` | Optional cap for LZF or PKWARE DCL. |

A successful decompression replaces the whole section. If an error occurs, the section keeps its previous bytes. `try` and `catch` can handle an invalid stream. Exceeding the output limit or canceling stops the template. The main section and sections that already have fields or virtual files stay protected.

## On-demand structures

The [pages.bt](../../examples/models/pages.bt) example interprets an eight-byte header, then four-byte records. Expand **infos** and click **Load** to inspect the first four bytes. The two declarations of **code** surround **lot** and remain accessible separately.

- Expand **releves**, choose **Load** or type a page number starting from 1 and confirm with **Enter**. The arrows change the page. **Here** goes to the page that contains the cursor. Template indices start at 0. The **View** menu offers 32, 128 or 512 elements per page.
- `<size=4>` on a structure or union reserves its range without reading its members. `<size=(n+2)>` calculates its size from values that are already available. The reader checks the bounds, then the actual length on loading. An expression that uses a deferred member causes its record to be read. A [size function](#presentation-and-placement) can also read the first bytes of the record.
- A fixed-size Binary Template array can carry `<optimize=true>`. The reader deduces the stride of types with a constant layout. It also turns on paging for regular arrays of at least 128 elements whose estimated size reaches 8,192 fields. It avoids deducing the stride of a variable series from the first element. `<optimize=false>` requests a full sequential read, suited to variable sizes within the template's limits.
- Repeated declarations of the same block are read by index, for example `code[0]` and `code[1]`. The name without an index refers to the last occurrence. **View → Group repeated declarations** lets you gather them or go back to the declaration order. The addresses of the other fields do not change.
- Each load re-evaluates in the background the code already accepted on the same revision. A deferred structure cannot modify the variables of its outer context. An error or a cancellation keeps the previous page. Only loaded pages appear in the results, the filter and the exports. The limit is 128 data windows per analysis, within the usual field and memory budgets. **F5** starts again from the beginning.

## Field controls

Open a target that contains `01 05 80 38 9A FF 01 63 18 42 89 C0` and apply [controles.bt](../../examples/models/controles.bt). In **Structure**, the **accent** color is orange and the **Lecture** and **Partage** rights are active.

- A check box modifies an integer declared with `<edit=check>` by writing 0 or 1. Single-bit fields get one automatically. The other bits of the byte stay intact.
- **droits** opens the list of masks of an `<edit=flags>` enum. The values must fit in the storage type and be positive or zero. The list accepts up to 128 entries. The zero mask describes the state with no flags. Unknown bits, here `0x8000`, are kept.
- Click a color to adjust its components. `<edit=color>` accepts three or four consecutive bytes in RGB or RGBA order. The example shows how to describe another order on a structure with `read=Str(...)` and `write=SScanf(...)`. Conversions accept only three or four `%02X` or `%02x` hexadecimal pairs preceded by `#`, with the same list of distinct members for reading and writing. A read-only conversion locks the color and its components.
- **Apply** confirms the color or flag changes together. **Esc** closes the picker without writing. **Ctrl+Z** undoes each confirmation in one step. Run the template again with **F5** or turn on **Auto**.
- `<hidden=true>` hides a field and its descendants in the results, including exports. The field keeps its position and can be used in calculations. `<hidden=false>` on a declaration shows a hidden type again. In this profile, `<edit=none>` protects a field and its descendants in the panel. The grid keeps the document's rights.
- The controls are disabled while saving and in read-only mode. Changing a target invalidates the old results. The template never triggers a write on its own.

## Field renderings

From the project root, open the [test file](../../examples/models/rendus.bin) with its [template](../../examples/models/rendus.hexpat).

```sh
./target/release/hexaforge examples/models/rendus.bin --pattern examples/models/rendus.hexpat
```

Press **F5**. In **Structure**, right-click each field name or choose **Rendering…** after selecting it.

1. On `charge`, choose **Percentage gauge**. The value is 72%. For a finite numeric value outside the range 0 to 100, only the length of the bar is limited.
2. On `teinte`, choose **RGB or RGBA color**. The result is `#29B992FF`. The rendering takes the color declared by the template, or three or four bytes in file order. Three bytes give an opaque color.
3. On `donnees`, choose **Entropy button** then click the button under the field. You can move the window to a second screen. The background calculation splits the 4,096 bytes into 64 blocks of 64 bytes. With **Bytes per block** at zero, the size is automatic. A size that is too small is raised to respect the limit of 32,768 blocks.
4. Click the curve to select a block in the editor. **Show in grid** opens its first page. The grid reads up to 256 bytes per page from the start of the field. **Select this page** limits the selection to the visible bytes of this page.

The grid and entropy require a non-empty contiguous range. The buttons open these views in read-only mode. **Remove rendering** removes the item under the value. The choice stays associated with the field path while you browse the pages of the same result. It disappears the next time the template runs or the document changes.

### Numeric series

To try the four views, open [series.bin](../../examples/models/series.bin) with [series.hexpat](../../examples/models/series.hexpat), then press **F5**.

```sh
./target/release/hexaforge examples/models/series.bin --pattern examples/models/series.hexpat
```

In **Structure**, right-click the field to open its menu and choose **Numeric series**.

| Field | View | Check |
|---|---|---|
| `onde` | Line chart | Point 192 is 23,200. Click this peak to select its two bytes. |
| `onde` | Table | Row 192 shows the address `0x184` and the bytes `5A A0`. Clicking a row selects its sample. |
| `points` | Scatter plot | The coordinates are interleaved in X, Y order. The point on the right (16,000, 0) selects the four bytes starting at `0x204`. |
| `impulsions` | Digital signal | Switch from bit 0 to bit 1. The second alternates between four low values and four high values. |

The interpretation covers the contiguous bytes of the field. Numeric arrays suggest the template's type and byte order, even before a deferred array is loaded. For a field without a recognized numeric type, the view suggests `UInt8`. You can choose signed or unsigned integers of 8, 16, 24, 32, 48 or 64 bits, or floats of 16, 32 or 64 bits. **LE** and **BE** indicate the byte order. The signal reads one bit per integer, starting from bit 0, the least significant.

Indices start at zero. A page contains 64, 256, 1,024 or 4,096 values, or as many pairs for the scatter plot. The axes adapt to each page. An incomplete sample, a missing coordinate or an incompatible type gives an explanation. An infinite or undefined value blocks the plot of its page and can still be viewed in the table.

### Images, audio and timestamps

The [medias.bin](../../examples/models/medias.bin) example has four fields described by [medias.bt](../../examples/models/medias.bt).

```sh
./target/release/hexaforge examples/models/medias.bin --pattern examples/models/medias.bt
```

Press **F5**, right-click the field in **Structure** and open **Image, audio, time and GPS**.

- **date_ms**. In **Timestamp**, choose **LE**. The Unix milliseconds row gives `2023-11-14 22:13:20.125 UTC`. Two-byte fields offer DOS dates and times, and four-byte fields offer signed or unsigned Unix seconds and the combined FAT date. On eight bytes, the rows compare Unix seconds, milliseconds, microseconds and nanoseconds, FILETIME and OLE. The file does not specify the time zone of DOS and OLE dates.
- **logo_png**. Click **Decode image** to display the 64 × 64 pixel logo. The view accepts PNG, JPEG, GIF, WebP and BMP. It shows the first image of an animated file. Use **Fit** or a zoom from 25 to 1,600%.
- **palette_rgb**. In **Raw bitmap**, check the 16 × 16 dimensions and the RGB format, then decode. The top left corner has coordinates (0, 0). Pixel (3, 9) selects the three bytes `33 99 AA` starting at `0x4F1`. The L8, RGB, BGR, RGBA and BGRA formats use eight-bit components and rows with no gap between them. **Bottom up** reverses the row order. The calculated size must match the field exactly.
- **silence**. In **PCM audio**, choose Int16, **LE**, **Mono** and 44,100 Hz, then **Play**. The 44,100 frames correspond to one second of silence. **Select audio range** shows the relevant range in the editor.

Images are limited to 16 MiB for the field, 4,096 pixels per side and 4,194,304 pixels in total. The calculation runs in the background. A pixel of a compressed image generally does not correspond to an individual range of the file. Only a raw bitmap lets you select its bytes by clicking.

Audio expects raw PCM samples without a header, mono or interleaved stereo, from 1,000 to 192,000 Hz. The accepted types are UInt8, Int8, Int16, Int24, Int32 and Float32. **First frame** counts from zero. Playback is limited to 30 seconds and two million frames. The initial volume is 10%. Arbitrary data can produce loud noise. Check the format and start at a low volume. **Cancel**, a change of view or tab, and closing the window all stop playback.

### 3D mesh

The example provides a [colored mesh](../../examples/models/maillage.bin), its [binary description](../../examples/models/maillage.bt) and the [Rust generator](../../crates/app/examples/maillage.rs). The arrays are deferred. You do not need to expand the thousands of rows in Structure to view them.

```sh
./target/release/hexaforge examples/models/maillage.bin --pattern examples/models/maillage.bt
```

1. Press **F5**, right-click **positions** then choose **3D mesh**. The current field supplies the vertices.
2. Check the suggested arrays and click **Display mesh**. The example contains 3,045 vertices and 5,760 triangles. **Template arrays** lets you change the associations.
3. Drag the surface to rotate it. Adjust the zoom, the edges and the texture. **Lighting** shows the azimuth, the height of the light and the share of ambient light.
4. Click a visible triangle. A marker follows its face during rotations as long as it stays visible. The editor selects its three indices or, without indices, its three vertices. In the example, triangle 4,081 corresponds to the six bytes from `0xEE66` to `0xEE6B` and to indices 2,163, 2,143 and 2,164.

| Array | Expected format |
|---|---|
| Positions | From 3 to 65,536 XYZ triplets in Float32. |
| Indices | UInt8, UInt16 or UInt32 triplets starting from zero, up to 100,000 triangles. Without an array, each group of three vertices forms a face. |
| Normals | One non-zero Float32 XYZ triplet per vertex. Otherwise, the normal is calculated per face. |
| Colors | One RGB or RGBA color per vertex, eight bits per component. |
| Texture coordinates | Two Float32 values per vertex. The origin is at the top left. Values are clamped to the texture edges during rendering. |
| Texture | Encoded image with the same limits as the image view. Requires the texture coordinates. |

Each array takes a contiguous range. The byte order is that of each field. The list offers the first 512 eligible neighboring fields of the same group. Automatic associations depend on the names of these fields. Only the positions are required. Non-finite values, incompatible sizes and out-of-range indices are reported before rendering.

The projection is orthographic. The calculation keeps the nearest visible surface for each pixel. Overlapping transparent surfaces are not composited by depth. Rendering is limited to 1,200 pixels per side. If there is too much overlap, reduce the zoom or the window.

### Geographic coordinates

Open [coordonnees.bin](../../examples/models/coordonnees.bin) with [coordonnees.bt](../../examples/models/coordonnees.bt). These three points are numeric examples.

```sh
./target/release/hexaforge examples/models/coordonnees.bin --pattern examples/models/coordonnees.bt
```

Press **F5**, right-click **gps**, then choose **Image, audio, time and GPS → Coordinates**. The second point shows 45.5° north and 73.25° west. **Select pair** finds the 16 bytes from `0x14` to `0x23`. **Copy coordinates** copies the latitude and longitude in decimal degrees.

Each pair has two consecutive values of the same type. You can choose Float32, Float64, Int32 in millionths of a degree or Int32 in ten-millionths of a degree. Check the byte order and the order of the two axes. Latitudes range from −90 to 90°, longitudes from −180 to 180°. The coordinate grid, the decimal degrees and the conversion to degrees, minutes and seconds work offline.

Lookup is off by default. If you have turned on [online services](manual.md#online-services), **Look up address online…** shows the pair to be sent. Check that you can share it. **Open Google Maps** hands the browser a [search by coordinates](https://developers.google.com/maps/documentation/urls/get-started#search) rounded to seven decimal places. The link contains neither the file path nor the other points. The browser applies its own connection and history settings. Whether an address is available depends on the place. Changing the point or closing the view cancels a pending confirmation.

## Template variables

After **F5**, choose **Variables…** in the target's Structure inspector. The window brings together document fields, constants, function parameters and local variables. A local variable takes up no bytes in the document. The table shows its last computed value for each declaration and path, including on exit from a loop. For repeated calls to the same function, the last observed value replaces the previous one. Use the debugger to follow each step in detail.

- **Local** and **Fields** filter the rows. The search field accepts a name, a path, a type or the displayed value.
- **Columns** hides or restores the optional columns. The format list switches integer values between the template's display, decimal, hexadecimal, binary and octal. Negative values keep their sign.
- Click a field to select its bytes. **Declaration** and **Type definition** go to the matching line of code, including in an included source that was previously allowed. A built-in type has no definition in the template.
- **Follow this address** takes the displayed base into account. **Go to this sector** multiplies the value by the document's sector size. Destinations that are negative, out of range or inside a hole are not offered.
- The table opens in a separate window, which stays linked to the target while you read the code.

## Debugging a template

Open a target, then the template to examine. The arrow in the text toolbar runs the template in that tab. The debugger button or **Ctrl+F5** opens the same template, paused before its first executable statement. Debugging turns off automatic re-evaluation.

- Click between the fold arrow and the line number to set or remove a red dot. **Shift+F9** acts on the current line. A stop only occurs if the reader goes through a statement on that line. Empty lines and comments trigger nothing.
- **Alt+F5** resumes until the next breakpoint or until the end. The pause button interrupts the reader at the next statement. **Shift+F5** or closing the debugger interrupts the calculation and discards pending results.
- **F8** steps into a call. **F10** moves forward without stepping in. **Shift+F10** steps out of the call or structure. Place the cursor on another statement, then use **Alt+F10** to run to it. Breakpoints still take priority.
- The yellow background marks the next statement. Click a call in the stack to go to its line. Hover over an identifier in the template to read its value in decimal and hexadecimal. The global scope and local blocks are separate. If a name appears in several scopes, the tooltip and calculations use the nearest declaration. A pause keeps up to 512 variables, 512 fields and 512 integer constants. An included statement points to the line of the directive in the main file.
- In **Quick evaluation**, type for example `nombre * 2`. **Watch** or **Enter** keeps the expression until debugging ends and recalculates its value at each stop. You can add it before the field is read. Click its name to reuse it, or **×** to remove it. The limit is 16 expressions of 256 characters each.
- Evaluation uses the integers available at the pause, the template's operators, indexes and positions relative to the analyzed range (`FTell()` and `FileSize()` in 010, `$` in Pattern). It does not run any template function, load any deferred field or change any byte. A name that is out of scope becomes unavailable until a stop where it is visible again.
- You can move the debugger window to another screen. The stepping shortcuts also work there when the evaluation field has the focus.
- Breakpoints set on a saved template store the file path and line numbers in plain text in `model-breakpoints.json`. They stay attached to the line numbers after the text is changed. Remove the last breakpoint to delete this entry. Breakpoints in a tab without a path stay in memory.

To try it out, create a document containing `03 01 12 00 34 12 01 24` and open [mesures.bt](../../examples/models/mesures.bt). Set a breakpoint on line 20, then use **Ctrl+F5**, **Alt+F5** and **F8**. In `borner`, the arguments are 3 and 32. **Shift+F10** returns to the loop. Resume to display the three measurements in the tree. Any change to the target or the template invalidates the session. Time spent paused does not count toward the execution budget.

To examine a deferred read, open [debogage.bt](../../examples/models/debogage.bt) on the bytes `03 02`. Set a breakpoint on line 8, in the structure, and another on line 3, in the coloring function. Reading `paire.valeur` triggers the first stop. The second lets you examine the argument of `teinte`. With `03 00`, the division by zero suspends the calculation in `quotient`, even without a breakpoint. You can still view the arguments and the stack. **Finish and show diagnostics** sends the error to the template output. Closing the debugger abandons the calculation.

## Local repository

The drawer icon opens the `models` folder of the configuration, or a folder chosen for the session. **Add a copy** saves the current UTF-8 text there, including unsaved changes in the tab. Choose a simple file name with a `.bt`, `.hexpat` or `.pat` extension. An existing name is refused. You must manage included files separately. Filter templates by name and click one to open it without running it automatically. This local list accepts up to 4,096 files.

## 010 preprocessor

Apply [conditions.bt](../../examples/models/conditions.bt) to `02 10 20 7F`. The `DEUX_OCTETS` constant enables the declaration of two values and a final byte. The template ignores the request to read `ancien.bt` in the other branch. Open **Console** to read the warning from line 12.

- Place directives at the start of a line, after any spaces. `#define NAME text` replaces whole identifiers outside comments, strings and characters. An empty definition acts as a flag. A trailing backslash continues the definition on the next line. `#undef NAME` removes it. Macros with parameters are not part of this dialect.
- `#ifdef`, `#ifndef`, `#else` and `#endif` select the active branches. Definitions are shared between the template and [included files](#access-to-included-files). Conditions must be closed in the same file. Project export only checks the inclusions that are active on this platform.
- The compatibility profile defines `_010EDITOR`, the platform symbol among `_010_WIN`, `_010_MAC` and `_010_LINUX`, and `_010_64BIT` for a 64-bit application. `_010_SCRIPT` is reserved for script preprocessing and is never defined in templates.
- `#warning "message"` adds a warning to the console. `#error "message"` stops the analysis. Diagnostics keep the name and line of the included source. The **Line** button finds the declaration that caused the error.
- Between `#link "name"` and `#endlink`, prototypes without a body such as `int mesure(int n);` are recorded with their library, return type and arguments. The template cannot load any library. `function_exists(mesure)` returns zero for a prototype without a recognized binding. A call to this prototype causes an error on the matching line. Two [Zstandard functions](#native-calls) are available with permission. [Static inspection](../010-editor.md#fonctions-natives) also describes references, arrays and platform constraints.
- Expanded text is limited to 1 MiB, constants to 4,096 and their expansion to 32 levels. The reader accepts up to 64 nested conditions and 40 warnings per run. It stops substitutions that are cyclic or too numerous.

## Access to included files

A template that is already saved can use `#include "types.bt"` or `#include <types/entete.hexpat>` on a separate line. The path starts from the folder of the file that contains the directive. If the file is missing, HexaForge searches under the root of the main template, then in the include folders chosen in **Tools → General settings → Folders and services**, in the order shown. A nested inclusion gives priority to the root that supplied its source. A denial or a read error stops the search. Absolute paths, going up with `..` and symbolic links in the included path are refused. Sources must be in UTF-8. The combined limit is 1 MiB, with at most 32 active inclusions and up to 12 nesting levels.

Start the evaluation with **F5**. Before reading from disk, the dialog shows the template, the line and the requested path. **Esc** or **Deny** stops processing. By default, **Allow this read** loads only this file for this evaluation. The **Remember** checkbox lets you keep the decision. A change of template or target invalidates a pending request. Automatic analysis stops if it meets an inclusion.

Restoring a project or a session interrupts automatic evaluation. You still have to check and run the associated templates by hand. A restore triggers none of the accesses described below.

## Template permissions

When you run a template with **F5**, you can **Deny** or **Allow** the proposed operation. The decision applies to the current run. Check **Remember** to apply it to future manual runs as well. **Esc** or closing the window cancels the request without saving the choice.

**Templates → Settings → Template permissions…** separates include reads, writes to another tab and native calls. A global denial overrides all individual decisions in its category. Turning off this denial restores the saved rules. To go back to being asked every time, choose **Ask**, **Revoke** or **Revoke all**, then **Apply**. **Cancel** keeps the previous settings.

Each rule combines the template's path, the SHA-256 hash of its text and of the dependencies already resolved, the type of operation and its exact destination. A change in the code requires a new approval. A read permission covers the given path, even if the content of that file changes. Its new text then counts in the hash of later requests. The analyzed data can change between two runs. Check the code before you remember a write. If the template or the destination document has no path, the decision applies only once.

The profile keeps the paths in plain text in `model-permissions.json`, up to 512 decisions and 1 MiB. An unreadable profile blocks these operations. Another HexaForge instance rereads the rules at the next request. Automatic evaluations, scripts, batch processing and the loading of array pages do not reuse these permissions. The `-I` option of `--pl` remains independent.

### Writing to another tab

From the root of the repository, start a new instance with an empty first file. On Linux, the following command prepares a temporary log.

```sh
journal=$(mktemp --suffix=.txt)
target/release/hexaforge --text "$journal" --hex examples/catalogue/thermo.hfm --pattern examples/models/journal.bt
```

Press **F5**. The [journal.bt](../../examples/models/journal.bt) template reads the five bytes of [thermo.hfm](../../examples/catalogue/thermo.hfm). Together, the two calls to `FPrintf(0, format, ...)` propose the line "Capteur v1 · 21.5 °C" in tab 0. Numbering starts at zero. An evaluation can propose a single destination and 64 KiB of UTF-8 text in total.

The dialog shows the destination, the offset, the size change and the text. **Allow this write** replaces the bytes from the cursor onward and can extend the document if its permissions allow it. The operation is applied only after the template succeeds. The editor cancels the request if the destination's position, content or cursor has changed, or if it has been closed or become protected. Go back to the log to check the result. **Ctrl+Z** undoes everything in one step. The file on disk changes only after an explicit save.

### Native calls

Apply [bibliotheque.bt](../../examples/models/bibliotheque.bt) to **thermo.hfm** with a 64-bit version. The first function called requests access to the `zstd` library. Once allowed, **Console** shows its numeric version, the document size and the maximum bound calculated for compressing these five bytes.

The engine recognizes only `#link "zstd"` and the signatures `uint ZSTD_versionNumber(void)` and `uint64 ZSTD_compressBound(uint64 taille)` on 64-bit systems. On 32-bit systems, the two `uint64` in the latter signature become `uint`. These two functions are already linked into HexaForge. The template cannot choose a library path or an arbitrary symbol. Declaring the prototype or testing its availability with `function_exists` does not make any call. An incompatible signature remains unavailable. [Command-line inspection](../010-editor.md#fonctions-natives) remains purely descriptive.

## Coloring profile

Use **Tree → Load template** on the text to color. The [log template](../../examples/syntax/journal.bt) shows the signature and the loop recognized for `HighlightLineRealtime`. The profile accepts style and list declarations before the function, then direct applications and a `while (pos < count)` loop that moves forward after each match or increments `pos`.

- `HighlightFindStyle` resolves `keyword`, `type`, `string`, `comment`, `number`, `function` and `error`, among others. For a custom style, give fallback colors in the `0xBBGGRR` format. The value `-1` leaves the previous color.
- `HighlightApplyStyle` and `HighlightApplyColor` accept a numeric start and a length that is numeric or `count`. An `if (line == 0)` condition lets you target the first line.
- `HighlightBuildKeywordList` and `HighlightCheckKeywordRule` accept literal words, `HIGHLIGHT_WHOLEWORD` and `HIGHLIGHT_IGNORECASE`. Comment and string checks use `HighlightCheckCommentRule` and `HighlightCheckSingleLineRule`. The `HIGHLIGHT_CSTRING` option respects escaped quotes. `HighlightCheckMultiLineRule` keeps the active block from one line to the next, with a starting state of zero.
- The reader refuses coloring regular expressions, inclusions, external calls and other statements outside this profile. Template read errors give the line at fault. The UTF-8 template is limited to 64 KiB, the target to 1 MiB and the result to 100,000 ranges. The rules follow the view's revisions during the session.

## Binary Template profile

A UTF-8 file with the `.bt` extension uses the profile inspired by 010 Editor's [types and enumerations](https://www.sweetscape.com/010editor/manual/DataTypes.htm) and [bit fields](https://www.sweetscape.com/010editor/manual/Bitfields.htm).

```c
LittleEndian();
typedef struct {
    ushort nombre;
    ushort actif : 1;
    ushort reserve : 15;
} Bloc;
Bloc entete;
int valeurs[entete.nombre];
```

| Status | Constructs and example |
|---|---|
| Supported | Sequential reading, `BigEndian();`, `LittleEndian();`, `FSeek(16);`, `FTell()` and `FileSize()` in expressions. Integers `byte`, `ubyte`, `short`, `ushort`, `int`, `uint`, `int64`, `uint64` and common aliases. Floats `hfloat`, `float`, `double`. |
| Supported | `typedef ushort Mot;`, structures, unions, `typedef enum <ubyte> { Non, Oui } Choix;`, one-dimensional arrays, `char texte[8];`, zero-terminated `string titre;`. |
| Supported | [010 preprocessor](#010-preprocessor), constants, conditional branches, inclusions, warnings, errors and external declarations. |
| Supported | [Strings, dates and instructions](#strings-dates-and-instructions), UTF-16, escaped characters, DOS, Unix and Windows dates, GUIDs and x86 and ARM `Opcode` fields. |
| Supported | [Field size and position](#field-size-and-position), `sizeof`, `startof`, `exists`, `function_exists`, `this` and `parentof`. |
| Supported | [Parameters and declarations](#declarations-and-parameters), integer default values, references to local integers and structures that are parameterized, local or recursive. |
| Supported | [Bit fields](#bit-order-and-padding) from 1 to 64 bits, reading direction, optional padding, anonymous bits, enumerations and automatic checkboxes. |
| Partial | [On-demand structures](#on-demand-structures), paged regular arrays, variable-size arrays and repeated declarations. |
| Supported | [Presentation and placement](#presentation-and-placement), inline expressions, styles, [field controls](#field-controls), custom reading and write conversion on integers. |
| Refused | System calls, loading of external libraries, conversions outside the described profile and direct writes during analysis. |

## Pattern Language profile

UTF-8 `.hexpat` and `.pat` files use the profile inspired by the [Pattern Language types](https://docs.werwolv.net/pattern-language/core-language/data-types).

```cpp
#pragma endian little
bitfield Flags { valide : 1; valeur : 7; };
struct Bloc { u16 nombre; Flags etat; };
Bloc entete @ 0x00;
be s32 valeurs[entete.nombre] @ $;
```

| Status | Constructs and example |
|---|---|
| Supported | `#pragma endian big`, `little` or `native`, `le`, `be`, explicit global placement with `@ 0x10` or `@ $` to continue at the current position. `u8`, `s8` and widths 16, 24, 32, 48, 64, 96 and 128. `float16`, `float`, `double`, `char`. |
| Supported | `using Mot = u16;`, structures, unions, `enum Mode : u8 { A, B };`, one-dimensional arrays, zero-terminated `char nom[] @ 0;`, `padding[4];` in a structure. |
| Partial | [Sections and virtual files](#sections-and-virtual-files) with the template's qualified functions for memory and file creation. |
| Partial | `bitfield F { signed n : 3; reste : 5; };` accepts named fields from 1 to 64 bits, without nesting. Groups are rounded up to the byte. The profile accepts `bitfield_order` on the type and `hidden`, `name`, `comment`, `color` on field declarations. Value ranges in an enumeration remain outside the profile. |
| Refused | `u8 v[while(true)] @ 0;`, importing a template as a type with `import * from` and external calls. |

### Typed pointers and large integers

Open [pointeurs.bin](../../examples/models/pointeurs.bin), associate [pointeurs.hexpat](../../examples/models/pointeurs.hexpat), then press **F5**. In **Structure**, use **+** to expand the tree. The **Station** row selects the two bytes of the address, `00 08`. Its child **\*station** selects the sixteen bytes at offset 8. The **nombre** field comes right after the address, at offset 2. Expand **mesures** to find −37, 12 and 105.

```cpp
Station *station : be u16 @ 0;
u8 nombre @ $;
s16 *mesures[nombre] : le u16 @ $;
```

The type placed after the colon describes the integer address, on 8, 16, 24, 32, 48 or 64 bits. The byte order of the address is independent of that of the target. Offsets start from the beginning of the selection, the document or the computed section. To add a base to a signed offset, use for example `fn base(s8 delta) { return 32; };` then `u8 *p : s8 @ 32 [[pointer_base("base")]];`. The function receives the value read. The sum must stay within the analyzed range. An out-of-range read can be caught by `try/catch`.

Expressions access `station.identifiant` and `mesures[1]` directly. Compact JSON exports the target. With `--metadata`, the address has its own path, for example `station.$adresse`. The `s96`, `u96`, `s128` and `u128` fields are read-only. The console and exports keep the exact digits, even beyond the capacity of `i128`. Large numbers that exceed the integer range of the JSON serializer are written as decimal strings. Arithmetic and numeric parameters remain limited to `i128`.

### Modules and parameterized types

The same file can be read with [modules.hexpat](../../examples/models/modules.hexpat) and [modules/station.pat](../../examples/models/modules/station.pat). In the editor, check the dependency's path in the **Read permission** window. By default, the decision applies to this evaluation. In the terminal, from the root of the repository, use

```sh
target/release/hexaforge --pl run examples/models/modules.hexpat examples/models/pointeurs.bin -I examples/models
```

`import modules.station as Meteo;` looks for `modules/station.pat`. You can also write `import "modules/station.pat" as Meteo;`. Without `as`, the declarations stay in the current namespace. Put only one import statement per line. Nested paths start from the folder of the requesting module. Absolute paths, going up with `..`, symbolic links and cycles are refused. The limits are 32 inclusions or imports and 12 levels. The same source imported twice under the same alias is processed only once.

```cpp
namespace Meteo {
    struct Serie<T, auto N> { T valeurs[N]; };
    using Paire<T> = Serie<T, 2>;
}
Meteo::Serie<s16, 3> releve @ 24;
```

Names can be nested and qualified, including for functions and enumeration constants. Declare parameterized types before you use them. Structures, unions and aliases accept up to 16 parameters, which are types or non-negative constant integers marked by `auto`. Types can be nested 12 levels deep, within the limit of 256 specializations and 32,768 expanded tokens. `sizeof(releve)` and `sizeof(Meteo::Serie<s16, 3>)` each give 6. Variable-size types require a field that has already been read.

### Structured data and encoded strings

Apply [mesures-json.hexpat](../../examples/models/mesures-json.hexpat) to [mesures.json](../../examples/models/mesures.json). You can also isolate a document embedded in a larger file by changing the size and position of the block.

```cpp
padding brut[builtin::std::mem::size()] @ 0 [[hidden]];
builtin::hex::dec::Json<brut> station @ 0 [[name("Relevé de la station"), color("72D3B7")]];
builtin::std::print("{} · {}", station.capteur, station.mesures[2]);
```

The first field delimits the bytes to read. The second places the decoded view. Give them the same position to select the matching bytes in **Structure**. Position 0 is relative to the start of the document, the selection or the current section. Decoded fields are read-only. Integers and booleans can be used in calculations. A string can be displayed or compared with a literal string.

| Type under `builtin::hex::dec` | Content and limits |
|---|---|
| `Json` | UTF-8 text, with or without a byte order mark. |
| `Bson` | Document, arrays and subdocuments. Identifiers and 128-bit decimals are still displayed as bytes. Embedded code is treated as text. |
| `Cbor`, `Msgpack` | Objects with text keys, arrays, numbers and binary blocks. CBOR accepts indefinite lengths. Tags and extension types appear as comments. |
| `Ubjson`, `Bjdata` | Ordinary, counted or typed collections. For a BJData matrix, the values appear in file order and the comment gives the dimensions. |
| `EncodedString` | The second argument supplies the character table. [table.hexpat](../../examples/models/table.hexpat) decodes `01 02 03 01` as "AéA". The longest sequence wins. Unknown bytes remain visible between angle brackets. |

A structured decoder expects a single complete value. Repeated keys and truncated documents give a diagnostic with the relative position in the block. `try` and `catch` let you handle a data error. The block is limited to 8 MiB and shares the template's memory, field and depth budgets. The limit per text is 4 KiB by default. Binary blocks show their first 32 bytes.

`builtin::hex::prv::get_information("file_name")` queries the target captured when the template was started. The other categories include `file_path`, `file_extension` with its dot, `provider_type`, `size`, `read_only`, `mime`, `description`, `creation_time`, `access_time`, `modification_time` and `permissions`. Dates are in Unix seconds. Identification must already be available for the MIME type and the description. Dates depend on the file system, and numeric permissions are available on Unix. Unavailable information returns zero.

### Template inputs and outputs

In a `.hexpat` file, declare parameters at the global level. With `u32 nombre in = 8;`, the template uses eight measurements by default. Open **Templates → Inputs…**, add `nombre` as an integer, type `4` and click **Apply**. Press **F5** to recalculate the structure. Delete the row to go back to the default value. If there is no supplied value and no default value, the parameter is zero.

A declaration such as `u64 longueur out;` exposes the last value assigned to `longueur` after a successful run. In **Structure → Variables…**, the **Origin** column distinguishes inputs, outputs and local variables. Parameters belong to the template's tab and are independent of the variables entered in **Environment…**.

Parameters accept the profile's integer types, `bool`, `char` and their aliases. In the [data graph](manual.md#data-graph), integer outputs take up eight bytes in little-endian order, with sign extension for negative values. The 96-bit and 128-bit types keep their twelve or sixteen bytes. `bool` and `char` outputs take up one byte. If the result is invalidated, the nodes that depend on it wait for a new successful run. See [parametres.hexpat](../../examples/models/parametres.hexpat).

### Format choice and optional reads

The [choix.hexpat](../../examples/models/choix.hexpat) template reads the format and version from the header. In `match (format, version)`, the case `(1 | 2, 1 ... 3)` accepts formats 1 and 2 for versions 1 to 3 inclusive. A `_` accepts any value in the column. The case `(_, _)` acts as a fallback, wherever it is in the list. Two explicit cases that apply to the same data produce a diagnostic with their line numbers. Each starting expression is evaluated only once.

Apply [lecture-optionnelle.hexpat](../../examples/models/lecture-optionnelle.hexpat) to `01 34 12`. The template first tries to read the value and its precision. Because the precision is missing, `catch` starts again right after the code and reads only the value. Add `02 00` and run the template again to get both fields.

A `try` block can catch a truncated read, an invalid position, an arithmetic error or a call to `builtin::std::error`. Recovery restores the position, fields, variables and sections. Messages already issued and the cost of the attempt still count. Without `catch`, the template continues after the block. A syntax error, a source access error, a cancellation or an exceeded budget stops the run.

### Variadic arguments

`builtin::std::sizeof_pack(valeurs)` counts the arguments after expansion. With no arguments, the result is zero.

In [arguments.hexpat](../../examples/models/arguments.hexpat), `fn ligne(auto format, auto ... valeurs)` receives a format and a list of values. The call `builtin::std::print(format, valeurs)` passes all the arguments in their original order. The list can be empty. It must be declared last with `auto ...`. Each call accepts 16 arguments in total after expansion. Text and real numbers can be passed to message functions. Calculations and return values of user functions remain integers.

### Template directives

Write each directive on its own line, before the declarations, without a semicolon. [directives.hexpat](../../examples/models/directives.hexpat) applies to the nine bytes `41 00 42 00 00 00 12 AB 07`. You get the name "AB", mode 11, level 10 and version 7.

| Directive | Effect |
|---|---|
| `#pragma endian big`, `little` or `native` | Sets the default byte order. The `be` and `le` prefixes of a declaration still take priority. |
| `#pragma encoding UTF-16LE` | Chooses the decoding of `char`. Fixed sizes remain in bytes. For `char nom[]`, the final zero takes up a whole unit, aligned with the start of the field. |
| `#pragma eval_depth 12` | Limits the depth of nested structures, calls and expressions. |
| `#pragma array_limit 16` | Limits the number of elements in each array, including the terminator for strings. |
| `#pragma pattern_limit 32` | Limits the number of fields built over the whole run. |
| `#pragma loop_limit 8` | Limits the number of passes in each loop. |

A value of zero removes the limit requested by the template. HexaForge's [common limits](#common-limits) stay active. Encodings include UTF-8 by default, UTF-16LE, UTF-16BE, UTF-32LE, UTF-32BE, ASCII, ISO-8859-1 and the editor's code pages, for example Windows-1252, EBCDIC-037 and Shift_JIS.

On a `bitfield` type, place `[[bitfield_order(1, 16)]]` between the closing brace and the semicolon. The second number reserves 16 bits, even if the members take up fewer. The first is `1` to start with the least significant bits and `0` to start with the most significant bits. The type can be read in both byte orders. For older templates without the attribute, HexaForge also accepts `#pragma bitfield_order left_to_right` or `right_to_left`. Prefer the attribute for templates intended for ImHex.

### Environment and console

Open [environnement.hexpat](../../examples/models/environnement.hexpat) with a four-byte target. In the **Templates** bar, open **Environment…**. Add `nombre` of type **Integer** with the value `3`, then `lot` of type **Text** with the value `A`. Click **Apply** in the window, then run the template with **F5**. The tree shows three measurements. **Console** displays "Lot A · 3 mesures". With `nombre` set to `20`, the output keeps the message issued before the error.

- The values stay in memory in this template tab. Each confirmed change invalidates the previous result. **Auto** mode uses the new values. **Cancel** leaves the old values intact.
- `builtin::std::env("name")` only looks in the template's table. A missing name produces a warning and an empty string. Integers, booleans and real numbers can be used in calculations. Messages also accept text.
- `builtin::std::print` writes a line. `builtin::std::format` prepares a message for another call. The profile accepts the placeholders `{}`, `{:x}`, `{:X}`, decimals such as `{:.3f}` and the literal braces `{{` and `}}`. `builtin::std::warning` reports a warning and `builtin::std::error` reports an error that `try` can catch.
- Limits per template tab: 64 variables, 64 bytes per name and 1,024 bytes per text. A run can produce 64 KiB of text and 40 warnings.

## Expressions, functions and conditions

The two examples [mesures.bt](../../examples/models/mesures.bt) and [mesures.hexpat](../../examples/models/mesures.hexpat) read a series of values of variable width. In a new document, paste `03 01 20 02 34 12 01 7F` as bytes. Open one of the examples and apply it to the document. You get three structures. The `mesure[1].valeur` field is 4,660 and takes up bytes 4 and 5. The loop counter and the local limit take up no bytes.

- In a [Binary Template](https://www.sweetscape.com/010editor/manual/Functions.htm), use `local int i = 0;`, a constant `const uint maximum = 32;`, a function with a return type, and semicolons in the `for` loop.
- In [Pattern Language](https://docs.werwolv.net/pattern-language/core-language/functions), use `u32 i = 0;` for a temporary and `u32 i @ $;` for a field. A function starts with `fn`. The parts of the `for` loop are separated by commas.
- The `if`, `else`, `while`, `for`, `continue`, `break` and `return` statements are available. Whether a field is read depends on the branch taken. Fields read several times in a loop get successive indexes. Expressions can reference `tableau[i].taille`.
- Integer calculations accept arithmetic, logical and bitwise operators, comparisons and the ternary condition. Unneeded branches of `&&`, `||` and `?:` are skipped. Intermediate calculations use signed 128 bits with overflow checking. An explicit conversion reduces the value to the width of the type, for example `(ubyte)257` or `u8(257)`.
- Functions take up to 16 parameters. Integers and real numbers are common to both profiles. Binary Template also accepts read-only references to structures in the file. The Binary Template profile also accepts [local references and default arguments](#declarations-and-parameters). Local variables follow block scope. Only modifiable temporary variables accept an assignment. Calculation functions do not declare any field linked to the target.

## Measurements and math functions

Open [vecteur.hfv](../../examples/models/vecteur.hfv), then apply [vecteur.bt](../../examples/models/vecteur.bt) or [vecteur.hexpat](../../examples/models/vecteur.hexpat). The two fields are measurements of 3 and 4 mm in single precision. The output shows `Longueur 5.000 mm`. The Pattern template also calculates the angle of `0.9273 rad`.

Both languages accept `1.5`, `.25` and `1e-3`. Dividing two integers still gives an integer. With a real operand, the operation uses double precision. Assigning to a local `float` or half-precision field rounds to its width. Positions and lengths require an explicit conversion to an integer, for example `u32(longueur)`. Integer conversions truncate toward zero. A non-finite calculation produces a diagnostic. Non-finite fields remain visible in the structure.

- In 010, `Sin`, `Cos` and `Tan` use **degrees**. `Abs`, `Min`, `Max`, `Floor`, `Ceil`, `Log`, `Log10`, `Pow`, `Exp` and `Sqrt` work in double precision. `ReadHFloat`, `ReadFloat` and `ReadDouble` keep the position, even with an explicit address. `SwapBytes` reverses the bytes according to the variable's type. For an expression, give the width with a conversion. `Atof` reads a decimal number. The `%f`, `%e` and `%E` formats accept up to 64 decimal places.
- In Pattern, the trigonometric functions of `builtin::std::math` use **radians**. The [26 functions of the group](../imhex.md#pl) are available. `builtin::std::string::parse_float` converts text to a real number. Non-numeric text returns zero.
- `builtin::std::math::accumulate(start, end, width, section[, operation[, order]])` goes through the range up to the end, which is excluded. Positions are relative to the selection for section 0. The width, from 1 to 16 bytes, must divide the length exactly, and the length is limited to 8 MiB. Orders 0, 1 and 2 mean native, big endian and little endian. Operations 0 to 4 are addition, multiplication, remainder, minimum and maximum. As in the reference ImHex engine, they all start from zero. On unsigned integers, multiplication, remainder and minimum therefore give zero. A zero divisor is refused. The result must fit in a signed 128-bit integer.
- In 010, `SRand(seed)` initializes a reproducible sequence and `Random(n)` returns an integer from 0 to `n-1`. In Pattern, `builtin::std::random::set_seed` and `generate(distribution, a, b)` use a sequence private to each run. You must supply the unused parameter, for example `generate(11, 0.5, 0)`. The sequence depends on HexaForge's generator and its version. It is meant for simulations.

| Distribution | Parameter a | Parameter b |
|---|---|---|
| 0 · Uniform integer | Minimum, inclusive | Maximum, inclusive |
| 1 · Normal | Mean | Standard deviation |
| 2 · Exponential | Rate | Ignored |
| 3 · Gamma | Shape | Scale |
| 4 · Weibull | Shape | Scale |
| 5 · Gumbel | Location | Scale |
| 6 · Chi-squared | Degrees of freedom | Ignored |
| 7 · Cauchy | Location | Scale |
| 8 · Fisher | Numerator degrees of freedom | Denominator degrees of freedom |
| 9 · Student | Degrees of freedom | Ignored |
| 10 · Log-normal | Mean of the logarithm | Standard deviation of the logarithm |
| 11 · Bernoulli | Probability | Ignored |
| 12 · Binomial | Number of trials | Probability |
| 13 · Negative binomial | Number of successes | Probability |
| 14 · Geometric | Probability | Ignored |
| 15 · Poisson | Mean | Ignored |

## Common limits

- Lengths and positions use a constant integer, a position or a non-negative integer field that has already been read, for example `entete.nombre`. Typed pointers are available in the Pattern Language profile. Calls in the Pattern Language profile remain by value and without optional parameters. `//` and `/* … */` comments are accepted.
- By default, characters and strings are decoded as UTF-8 or UTF-16, with invalid sequences substituted on display. Character arrays visually stop at the first zero. A fixed-size array takes up its whole declared size. Strings, and bit fields or enumerations that have no editor, remain read-only in the tree.
- Source text is limited to 1 MiB and 65,536 tokens. Execution is limited to 250,000 operations, 20 block levels and 48 nested levels of calculation and calls. By default, an analysis has 3 seconds, 20,000 fields, a depth of 24 levels, 4,096 bytes per string and an estimated budget of 16 MiB for the reader. This estimate covers tokens, local variables and fields. It does not limit the total memory of the process.
- A read outside the range, a hole in the data read, an interruption or an exceeded limit cancels the result. An unrecognized loop is rejected during parsing. Results from an older revision are discarded.
- The [tests of both profiles](../../crates/models/tests/language.rs) check addresses, values, both byte orders, writes and errors on synthetic data.
