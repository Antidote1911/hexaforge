# HexaForge

HexaForge is a hex editor for Linux. It shows you the bytes inside a file alongside the text they represent. You can compare two versions of a file, find a word in a saved game, or see what changed after an edit.

[Download the latest Linux AppImage](https://github.com/Antidote1911/hexaforge/releases/latest) · [Technical README (French)](README.technical.md)

## Get started

- **Linux (64-bit Intel or AMD)** — Download the file ending in `.AppImage`. In your file manager, right-click it, open **Properties → Permissions**, and allow it to run as a program. Double-click it to start HexaForge.
- **Packarch** — Search for `hexaforge` in your package manager, install it, then open **HexaForge** from the applications menu.

The interface starts in French. To switch to English, open **Fenêtre → Réglages des fenêtres…**, select **English**, then click **Apply**. Some tools and the built-in manual are still in French.

## Try it without opening a file

Press **Ctrl+N** and type `48656C6C6F` without spaces. The right-hand column will show **Hello**. Each pair of digits on the left represents one letter. Press **Ctrl+E** to switch between the two views.

For a hands-on introduction with sample files, choose **Help → Guided tour**.

## Explore your own files

- **Ctrl+O** opens a file. You can also drag it into HexaForge.
- **Ctrl+F** finds text or a sequence of bytes.
- **Ctrl+Z** undoes an edit.
- **Ctrl+Shift+S** saves a copy. Give it a new name to keep the original intact.

You can find your version under **Help → About**. If something goes wrong, include that number when you [report an issue](https://github.com/Antidote1911/hexaforge/issues).
