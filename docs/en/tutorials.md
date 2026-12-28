# Getting started

These exercises use a temporary document. The shortcuts shown are those of the initial configuration. The command palette lets you find an action after customization.

## Read the same file as text and hexadecimal

1. Open `examples/formatting/capteurs.cpp` with **Ctrl+O**. It appears in text mode. The first line starts with `#include` and the status bar shows **C / C++**.
2. Press **Ctrl+A**, then **Ctrl+E**. The selection covers the same 268 bytes in the grid. The first four are `23 69 6E 63`, that is `#inc`.
3. To read the text next to the grid, press **Ctrl+Shift+T** and move *Decoded selection* by its title bar. Select the first four bytes and check that the window shows `#inc`.

## Change two bytes

1. Create a document with **Ctrl+N** and enter `48 65 78 61` in the grid, without the spaces. The right column shows **Hexa**.
2. Press **Home**, then **→** to target the second byte. The status bar should show `0x01`.
3. Check that overwrite mode **OVR** is on. The **Insert** key switches between the two modes. Type `45` to get **HExa**.
4. Press **Ctrl+Z**. The right column shows **Hexa** again.
5. With **Ctrl+Shift+S**, choose a new name and check that the file is four bytes long.

## Check the byte order

1. In a new tab, enter `01 02 03 04`.
2. Go back to the start of the document. Show the inspector from the **View** menu.
3. In little-endian **LE**, the unsigned 16-bit integer is **513**. The first two bytes represent 1 + 2 × 256.
4. Switch to big-endian **BE**. The value becomes **258**. This display leaves the content unchanged.
5. Select the first two bytes, then open **Analysis**. Choose **Selection** and check that each value appears once.

## Find a pattern with a wildcard

1. In a new tab, enter `AA 10 FF 00 AA 11 FF`.
2. With **Ctrl+F**, choose hexadecimal search. Enter `AA ?? FF` and start the search.
3. The results are at positions **0** and **4**. Browse them with **F3**.
4. Select a result, then use **Ctrl+B** to give it a name. To find your bookmarks again after closing, save the file to disk.

## Resume an analysis

1. Open a ZIP file on disk and show its structure with **Ctrl+T**.
2. Select a field to find its bytes in the grid.
3. Choose **Project → Create from session**. Give the project a new name in the file’s folder.
4. Close the project, then the ZIP tab. Find the project in **Project → Recent projects**.
5. Check that the selection and the structure are restored. External templates wait for an explicit action with **F5**.
