# HexaForge

**English** | [Français](README.fr.md)

[![version](https://img.shields.io/github/v/release/Antidote1911/hexaforge?label=version&color=35a8c8)](https://github.com/Antidote1911/hexaforge/releases/latest)
[![downloads](https://img.shields.io/github/downloads/Antidote1911/hexaforge/total?label=downloads&color=2fae8f)](https://github.com/Antidote1911/hexaforge/releases)
[![Build](https://github.com/Antidote1911/hexaforge/actions/workflows/linux-appimage.yml/badge.svg)](https://github.com/Antidote1911/hexaforge/actions/workflows/linux-appimage.yml)
![platform](https://img.shields.io/badge/platform-Linux%20x86--64-6f5bd6)
[![license](https://img.shields.io/badge/license-GPL%20v3-blue)](LICENSE)

**See what is really inside a file, and change it.**

Every file is a series of numbers called bytes. HexaForge is a hex editor for Linux: it shows you those bytes next to the text they represent.
Look inside a saved game, compare two versions of a file, or find out what a mysterious file contains.

![HexaForge with a file open: its bytes and text, the mini-map of the whole file, the inspector, and the entropy curve below](docs/images/hexaforge.png)

## What you can do

- **Read and edit** any file, as bytes or as text, and undo your changes.
- **Take in the whole file at a glance**: the mini-map colors each kind of content, so text, empty areas and packed data stand out.
- **Spot compressed data**: the entropy curve rises where bytes look random, and falls where they repeat.
- **Find** a word or a sequence of bytes, and **compare** two files.
- **Understand** what you select: the inspector shows it as a number, a date and more. ZIP, BMP and WAV files are broken down into named parts.
- **Stay private**: HexaForge works offline unless you turn on its online services.

## Download

Get the latest version from the **[download page](https://github.com/Antidote1911/hexaforge/releases/latest)**. You need Linux on a 64-bit Intel or AMD computer.

1. Download the file ending in `.AppImage`.
2. In your file manager, right-click it, open **Properties → Permissions**, and allow it to run as a program.
3. Double-click it to start HexaForge. There is nothing to install.

On **Packarch**, search for `hexaforge` in your package manager, install it, then open **HexaForge** from the applications menu.

The interface starts in French. To switch to English, open **Fenêtre → Réglages des fenêtres…**, select **English**, then click **Apply**. Some tools and the built-in manual are still in French.

## Try it without opening a file

Press **Ctrl+N** and type `48656C6C6F` without spaces. The right-hand column will show **Hello**. Each pair of digits on the left represents one letter. Press **Ctrl+E** to switch between the two views.

For a hands-on introduction with sample files, choose **Help → Guided tour**.

## Explore your own files

| Shortcut | What it does |
|---|---|
| **Ctrl+O** | open a file; you can also drag it into HexaForge |
| **Ctrl+F** | find text or a sequence of bytes |
| **Ctrl+Shift+M** | show the mini-map |
| **Ctrl+I** | show byte frequencies and entropy |
| **Ctrl+Z** | undo an edit |
| **Ctrl+Shift+S** | save a copy; give it a new name to keep the original intact |

## Need help?

Something does not work, or you have an idea? [Open an issue](https://github.com/Antidote1911/hexaforge/issues). Include your version number, shown under **Help → About**.

## To go further

**[Technical documentation (in French)](README.technical.md)**: every tool, the command line, file templates, building from source.

HexaForge is free software, under the [GPL v3](LICENSE) license. It also uses [other libraries](docs/licences.tsv), each under its own license.
