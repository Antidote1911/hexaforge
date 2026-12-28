use crate::interface::say;
use crate::interface::tr;
use crate::{
    Tab, config, grid::Format, tab::hex_string, theme::*, timeline::TabId, transfer::Transfer,
};
use clipboard_rs::{Clipboard, ClipboardContent, ClipboardContext, ContentFormat};
use eframe::egui::*;
use hexaforge_core::Snapshot;
use hexaforge_editor::text::{Decoder, Encoding};
use serde::{Deserialize, Serialize};
use std::{io, path::PathBuf};

const BINARY: &str = "application/octet-stream";
const MIB: usize = 1 << 20;
const SPECIAL: usize = 32 * MIB;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    source_mib: usize,
    text_mib: usize,
    primary: bool,
}
impl Settings {
    pub(crate) fn validate(self) -> io::Result<()> {
        if !(1..=64).contains(&self.source_mib) || !(1..=128).contains(&self.text_mib) {
            return Err(io::Error::other(tr("Limites de presse-papiers hors plage")));
        }
        Ok(())
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            source_mib: 16,
            text_mib: 64,
            primary: false,
        }
    }
}

pub struct Payload {
    pub bytes: Vec<u8>,
    pub text: String,
}

enum Display {
    Text(Encoding),
    Grid(Format),
    Ascii,
    Custom(std::sync::Arc<crate::charsets::Sheet>),
}
struct Block {
    data: Snapshot,
    display: Display,
    id: TabId,
    revision: u64,
    title: String,
    modified: bool,
    closed: bool,
}

fn too_large() -> io::Error {
    io::Error::other(tr(
        "Limite du presse-papiers dépassée. Utilisez un emplacement interne pour les gros blocs ou exportez un fichier.",
    ))
}

impl Block {
    fn new(t: &Tab) -> io::Result<Self> {
        let range = if t.text.visible {
            t.text_range()?
        } else {
            t.cursor.selected_or_byte(t.doc.len())
        };
        if range.is_empty() {
            return Err(io::Error::other(tr("Aucun octet à copier")));
        }
        let data = t.doc.snapshot().subrange(range)?;
        if data.has_gaps() {
            return Err(io::Error::other(tr(
                "La sélection contient des adresses non mappées",
            )));
        }
        let display = if t.text.visible {
            Display::Text(t.text.encoding)
        } else if t.cursor.ascii {
            t.charset.clone().map_or(Display::Ascii, Display::Custom)
        } else {
            Display::Grid(t.grid.format)
        };
        Ok(Self {
            data,
            display,
            id: t.id,
            revision: t.doc.revision(),
            title: t.title(),
            modified: false,
            closed: false,
        })
    }

    fn payload(&self, source_limit: u64, text_limit: usize) -> io::Result<Payload> {
        let len = self.data.len();
        if len > source_limit {
            return Err(too_large());
        }
        self.data.check_sources()?;
        let bytes = self.data.slice(0..len)?;
        let text = match self.display {
            Display::Custom(ref sheet) => {
                let mut out = String::new();
                for &b in &bytes {
                    let c = sheet.symbols[b as usize];
                    let c = if c == '\0' { sheet.fallback } else { c };
                    if out.len() + c.len_utf8() > text_limit {
                        return Err(too_large());
                    }
                    out.push(c);
                }
                out
            }
            Display::Text(encoding) => {
                let mut reader = Decoder::new(&self.data, 0..len, encoding)?;
                let mut out = String::new();
                while let Some(c) = reader.display_char()? {
                    if out.len() + c.len_utf8() > text_limit {
                        return Err(too_large());
                    }
                    out.push(c);
                }
                out
            }
            Display::Ascii if !bytes.contains(&0) && std::str::from_utf8(&bytes).is_ok() => {
                if bytes.len() > text_limit {
                    return Err(too_large());
                }
                String::from_utf8(bytes.clone()).map_err(io::Error::other)?
            }
            Display::Grid(format) if format.numeric().is_some() => {
                use std::fmt::Write;
                let width = format.numeric().unwrap().1;
                let size = (width + 1) * bytes.len() - 1;
                if size > text_limit {
                    return Err(too_large());
                }
                let mut out = String::with_capacity(size);
                for &v in &bytes {
                    if !out.is_empty() {
                        out.push(' ');
                    }
                    match format {
                        Format::Binary => write!(out, "{v:08b}"),
                        Format::Octal => write!(out, "{v:03o}"),
                        _ => write!(out, "{v:03}"),
                    }
                    .unwrap();
                }
                out
            }
            _ => {
                if bytes.len() * 3 - 1 > text_limit {
                    return Err(too_large());
                }
                hex_string(&bytes)
            }
        };
        Ok(Payload { bytes, text })
    }
}

#[cfg(test)]
impl Tab {
    pub fn payload(&self) -> io::Result<Payload> {
        Block::new(self)?.payload(16 << 20, 64 * MIB)
    }
}

enum Slot {
    Bytes(Block),
    Text(String),
}
#[cfg(target_os = "linux")]
pub enum PrimaryEvent {
    Publish,
    Paste { at: u64, right: bool },
}

#[derive(Default)]
pub struct SystemClipboard {
    native: Option<ClipboardContext>,
    slots: [Option<Slot>; 9],
    active: usize,
    settings: Settings,
    path: Option<PathBuf>,
    #[cfg(target_os = "linux")]
    primary: Option<arboard::Clipboard>,
}
impl SystemClipboard {
    pub(crate) fn reload_settings(&mut self) -> io::Result<()> {
        self.settings = config::load(&config::path("clipboard.json")?)?;
        Ok(())
    }
    pub fn middle_paste(&self) -> bool {
        cfg!(target_os = "linux") && self.settings.primary
    }
    pub fn connect() -> Self {
        let path = config::path("clipboard.json").ok();
        let mut settings: Settings = path
            .as_deref()
            .and_then(|p| config::load(p).ok())
            .unwrap_or_default();
        settings.source_mib = settings.source_mib.clamp(1, 64);
        settings.text_mib = settings.text_mib.clamp(1, 128);
        Self {
            native: ClipboardContext::new().ok(),
            settings,
            path,
            ..Default::default()
        }
    }

    pub fn source_limit(&self) -> u64 {
        if self.active == 0 {
            (self.settings.source_mib * MIB) as u64
        } else {
            SPECIAL as u64
        }
    }
    fn text_limit(&self) -> usize {
        self.settings.text_mib * MIB
    }
    pub fn check_text(&self, text: &str) -> io::Result<()> {
        if self.active == 0 && text.len() > self.text_limit() {
            return Err(too_large());
        }
        Ok(())
    }
    pub fn copy_selection(&mut self, ctx: &Context, tab: &Tab) -> io::Result<()> {
        let block = Block::new(tab)?;
        if self.active != 0 {
            self.slots[self.active - 1] = Some(Slot::Bytes(block));
            return Ok(());
        }
        let payload = block.payload(self.source_limit(), self.text_limit())?;
        // Limit both targets to the X11 backend's single-property capacity.
        if let Some(native) = &self.native
            && payload.text.len() <= 15 * MIB
            && payload.bytes.len() <= 15 * MIB
        {
            return native
                .set(vec![
                    ClipboardContent::Text(payload.text),
                    ClipboardContent::Other(BINARY.into(), payload.bytes),
                ])
                .map_err(io::Error::other);
        }
        ctx.copy_text(payload.text);
        Ok(())
    }
    pub fn set_text(&mut self, ctx: &Context, text: String) -> io::Result<()> {
        self.check_text(&text)?;
        if self.active == 0 {
            ctx.copy_text(text);
        } else {
            self.slots[self.active - 1] = Some(Slot::Text(text));
        }
        Ok(())
    }
    fn selected(&self) -> io::Result<&Slot> {
        self.slots[self.active - 1]
            .as_ref()
            .ok_or_else(|| io::Error::other(say!("Presse-papiers interne {} vide" => "Internal clipboard {} is empty", self.active)))
    }
    pub fn text(&self) -> io::Result<String> {
        if self.active != 0 {
            return match self.selected()? {
                Slot::Bytes(block) => Ok(block.payload(SPECIAL as u64, SPECIAL)?.text),
                Slot::Text(text) => Ok(text.clone()),
            };
        }
        let text = self
            .native
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Presse-papiers natif indisponible")))?
            .get_text()
            .map_err(io::Error::other)?;
        self.check_text(&text)?;
        Ok(text)
    }
    pub fn paste(
        &self,
        ctx: &Context,
        t: &mut Tab,
        transfer: &mut Transfer,
        as_text: bool,
    ) -> io::Result<()> {
        if t.save.is_some() || !t.doc.capabilities().editable() {
            return Err(io::Error::other(tr("Collage indisponible")));
        }
        if self.active == 0 && self.native.is_none() && !as_text {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
            return Ok(());
        }
        if t.text.visible && !as_text {
            return t.write_text(&self.text()?, "Collage");
        }
        if !as_text
            && self.active != 0
            && let Slot::Bytes(b) = self.selected()?
        {
            b.data.check_sources()?;
            if b.data.len() == 1 {
                return transfer.paste(t, b.data.slice(0..1)?, false, None);
            }
            return t
                .cursor
                .write_snapshot(&mut t.doc, b.data.clone(), tr("Collage interne"));
        }
        let data = if !as_text
            && self.active == 0
            && let Some(native) = &self.native
            && native.has(ContentFormat::Other(BINARY.into()))
        {
            let bytes = native.get_buffer(BINARY).map_err(io::Error::other)?;
            if bytes.len() as u64 > self.source_limit() {
                return Err(too_large());
            }
            bytes
        } else {
            let text = self.text()?;
            if t.cursor.ascii
                && let Some(sheet) = &t.charset
            {
                sheet.encode(&text)?
            } else if as_text || t.cursor.ascii {
                text.into_bytes()
            } else {
                t.grid.format.parse(&text)?
            }
        };
        transfer.paste(t, data, false, None)
    }

    pub fn notice(&mut self, tabs: &[Tab]) -> Option<String> {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let Some(Slot::Bytes(b)) = slot else { continue };
            let state = match tabs.iter().find(|t| t.id == b.id) {
                Some(t) if !b.modified && (t.doc.revision() != b.revision || t.external) => {
                    b.modified = true;
                    tr("modifiée")
                }
                None if !b.closed => {
                    b.closed = true;
                    tr("fermée")
                }
                _ => continue,
            };
            return Some(say!(
                "Presse-papiers {} · source « {} » {state}. La copie initiale reste référencée et sera vérifiée au collage." => "Clipboard {} · source “{}” {state}. The original copy is still referenced and will be checked when pasting.",
                i + 1,
                b.title
            ));
        }
        None
    }

    fn clear(&mut self, ctx: &Context) -> io::Result<()> {
        if self.active != 0 {
            self.slots[self.active - 1] = None;
        } else if let Some(native) = &self.native {
            native.clear().map_err(io::Error::other)?;
        } else {
            ctx.copy_text(String::new());
        }
        Ok(())
    }

    pub fn status(&mut self, ui: &mut Ui, message: &mut String) {
        let label = if self.active == 0 {
            tr("Système").to_string()
        } else {
            say!("Interne {}" => "Internal {}", self.active)
        };
        let button = ui
            .add(
                Button::new(mono(
                    label,
                    if self.active == 0 {
                        colors().muted
                    } else {
                        colors().value
                    },
                ))
                .frame(false),
            )
            .on_hover_text(tr("Choisir et régler le presse-papiers"));
        Popup::menu(&button)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.menu(ui, message));
    }
    pub fn menu(&mut self, ui: &mut Ui, message: &mut String) {
        ui.set_width(307.);
        ui.label(small(tr("PRESSE-PAPIERS ACTIF")));
        ui.selectable_value(&mut self.active, 0, tr("Système"));
        for (i, slot) in self.slots.iter().enumerate() {
            let n = i + 1;
            let info = match slot {
                None => tr("vide").into(),
                Some(Slot::Text(text)) => say!("{} o · texte" => "{} B · text", text.len()),
                Some(Slot::Bytes(b)) => format!("{} o · {}", b.data.len(), b.title),
            };
            let response = ui.add_sized(
                [ui.available_width(), 24.],
                Button::selectable(self.active == n, say!("Interne {n}" => "Internal {n}"))
                    .right_text(small(info))
                    .truncate(),
            );
            if response.clicked() {
                self.active = n;
            }
            if let Some(Slot::Bytes(b)) = slot {
                response.on_hover_text(say!(
                    "{} · {} octets{}" => "{} · {} bytes{}",
                    b.title,
                    b.data.len(),
                    if b.closed {
                        tr(" · source fermée")
                    } else if b.modified {
                        tr(" · source modifiée")
                    } else {
                        ""
                    }
                ));
            }
        }
        ui.horizontal(|ui| {
            if ui.button(tr("Vider l’actif")).clicked()
                && let Err(e) = self.clear(ui.ctx())
            {
                *message = e.to_string();
            }
            if ui
                .add_enabled(
                    self.slots.iter().any(Option::is_some),
                    Button::new(tr("Vider les neuf internes")),
                )
                .clicked()
            {
                self.slots.fill_with(|| None);
            }
        });
        ui.separator();
        let before = self.settings;
        ui.label(small(tr("ÉCHANGES AVEC LE SYSTÈME")));
        ui.horizontal(|ui| {
            ui.label(tr("Octets"));
            ui.add(
                DragValue::new(&mut self.settings.source_mib)
                    .range(1..=64)
                    .suffix(tr(" Mio")),
            );
            ui.label(tr("Texte"));
            ui.add(
                DragValue::new(&mut self.settings.text_mib)
                    .range(1..=128)
                    .suffix(tr(" Mio")),
            );
        });
        #[cfg(target_os = "linux")]
        ui.checkbox(&mut self.settings.primary,tr("Sélection primaire et clic central"))
            .on_hover_text(tr("Publier la sélection à la souris pour les autres applications. Coller leur sélection au clic central."));
        if before != self.settings
            && let Some(path) = &self.path
            && let Err(e) = config::save(path, &self.settings)
        {
            *message = say!("Paramètres du presse-papiers non enregistrés — {e}" => "Clipboard settings not saved — {e}");
        }
        ui.label(small(tr(
            "Les copies internes restent disponibles jusqu’à la fermeture de l’application.",
        )));
    }

    #[cfg(target_os = "linux")]
    pub fn primary(
        &mut self,
        event: PrimaryEvent,
        t: &mut Tab,
        transfer: &mut Transfer,
        layout: &crate::grid::LayoutOptions,
    ) -> io::Result<()> {
        use arboard::{GetExtLinux, LinuxClipboardKind::Primary, SetExtLinux};
        if !self.settings.primary {
            return Ok(());
        }
        if self.primary.is_none() {
            self.primary = Some(arboard::Clipboard::new().map_err(io::Error::other)?);
        }
        let clip = self.primary.as_mut().unwrap();
        match event {
            PrimaryEvent::Publish if t.columns.active() => {
                let data = t.columns.block.as_ref().unwrap().copy(t.doc.snapshot())?;
                if data.len() > self.settings.text_mib * MIB {
                    return Err(too_large());
                }
                clip.set()
                    .clipboard(Primary)
                    .text(data)
                    .map_err(io::Error::other)
            }
            PrimaryEvent::Publish => {
                if t.cursor.selection(t.doc.len()).is_none() {
                    return Ok(());
                }
                let text = Block::new(t)?
                    .payload(
                        (self.settings.source_mib * MIB) as u64,
                        self.settings.text_mib * MIB,
                    )?
                    .text;
                clip.set()
                    .clipboard(Primary)
                    .text(text)
                    .map_err(io::Error::other)
            }
            PrimaryEvent::Paste { at, right } => {
                if t.save.is_some() || !t.doc.capabilities().editable() {
                    return Err(io::Error::other(tr("Collage indisponible")));
                }
                let text = clip
                    .get()
                    .clipboard(Primary)
                    .text()
                    .map_err(io::Error::other)?;
                if text.len() > self.text_limit() {
                    return Err(too_large());
                }
                if t.text.visible {
                    t.text.encoding.bytes(&text)?;
                    t.cursor.go(at, false, t.doc.len());
                    t.write_text(&text, tr("Collage de la sélection primaire"))
                } else {
                    let bytes = if right { layout.right } else { layout.left }.parse(&text)?;
                    t.grid.right = right;
                    layout.sync(t);
                    t.cursor.go(at, false, t.doc.len());
                    transfer.paste(t, bytes, false, None)
                }
            }
        }
    }
}
/// Keep native text editing in entry fields while the grid can paste a target
/// that offers only binary data, with no text representation.
pub fn route(ctx: &Context, input: &mut RawInput) {
    input.events.retain_mut(|event| {
        let Event::Key {
            key,
            modifiers: m,
            pressed: true,
            ..
        } = event
        else {
            return true;
        };
        if m.command && matches!(key, Key::C | Key::Copy | Key::Insert) || *key == Key::Copy {
            *event = Event::Copy;
        } else if m.command && *key == Key::X
            || *key == Key::Cut
            || (m.shift && *key == Key::Delete)
        {
            *event = Event::Cut;
        } else if (m.command && *key == Key::V
            || *key == Key::Paste
            || (m.shift && *key == Key::Insert))
            && ctx.egui_wants_keyboard_input()
        {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
            return false;
        }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    use std::fs;

    fn internal(n: usize) -> SystemClipboard {
        SystemClipboard {
            active: n,
            ..Default::default()
        }
    }
    fn tab(data: &[u8]) -> Tab {
        let mut t = Tab {
            doc: Document::from_bytes(data.to_vec(), Access::Resizable),
            ..Default::default()
        };
        t.cursor.select(0..t.doc.len());
        t
    }

    #[test]
    fn nine_independent_slots_retain_data_after_source_edits_and_close() -> io::Result<()> {
        let ctx = Context::default();
        let mut c = internal(1);
        let mut src = tab(&[0xfe, 0xed, 0, 0xff]);
        c.copy_selection(&ctx, &src)?;
        src.doc.replace(0..4, vec![0; 4], "test")?;
        assert!(
            c.notice(std::slice::from_ref(&src))
                .unwrap()
                .contains("modifiée")
        );
        assert!(c.notice(std::slice::from_ref(&src)).is_none());
        drop(src);
        assert!(c.notice(&[]).unwrap().contains("fermée"));
        assert!(c.notice(&[]).is_none());
        for i in 2..=9 {
            c.active = i;
            c.set_text(&ctx, format!("00 {i:02X}"))?;
        }
        let mut dst = tab(&[1, 2, 3]);
        let mut transfer = Transfer::default();
        c.paste(&ctx, &mut dst, &mut transfer, false)?;
        assert_eq!(dst.doc.snapshot().slice(0..2)?, [0, 9]);
        c.clear(&ctx)?;
        assert!(c.text().is_err());
        c.active = 1;
        assert_eq!(c.text()?, "FE ED 00 FF");
        c.paste(&ctx, &mut dst, &mut transfer, false)?;
        assert_eq!(dst.doc.snapshot().slice(0..6)?, [0, 9, 254, 237, 0, 255]);
        dst.doc.undo().unwrap();
        assert_eq!(dst.doc.len(), 2);
        Ok(())
    }

    #[test]
    fn huge_selection_can_be_inserted_without_text_conversion() -> io::Result<()> {
        let ctx = Context::default();
        let mut c = internal(3);
        let size = 5u64 << 30;
        let mut src = Tab::default();
        src.doc
            .replace_snapshot(0..0, Snapshot::repeated(vec![7, 8], size)?, "test")?;
        src.cursor.select(0..size);
        c.copy_selection(&ctx, &src)?;
        drop(src);
        assert!(c.text().is_err());
        let mut dst = tab(b"AB");
        dst.cursor.go(1, false, 2);
        dst.cursor.insert = true;
        c.paste(&ctx, &mut dst, &mut Transfer::default(), false)?;
        assert_eq!(dst.doc.len(), size + 2);
        assert_eq!(dst.doc.snapshot().slice(size - 1..size + 2)?, [7, 8, b'B']);
        dst.doc.undo().unwrap();
        assert_eq!(dst.doc.snapshot().slice(0..2)?, b"AB");
        Ok(())
    }

    #[test]
    fn changed_backing_file_blocks_both_delayed_paste_and_later_save() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("input");
        let target = dir.path().join("dest");
        fs::write(&source, b"abc")?;
        fs::write(&target, b"keep")?;
        let ctx = Context::default();
        let mut c = internal(7);
        let mut src = Tab {
            doc: Document::open(&source)?,
            ..Default::default()
        };
        src.cursor.select(0..3);
        c.copy_selection(&ctx, &src)?;
        drop(src);
        let mut dst = Tab::default();
        c.paste(&ctx, &mut dst, &mut Transfer::default(), false)?;
        let plan = dst.doc.save_plan(&target)?;
        fs::write(&source, b"externally changed")?;
        assert!(
            c.paste(&ctx, &mut dst, &mut Transfer::default(), false)
                .is_err()
        );
        assert_eq!(dst.doc.len(), 3);
        assert!(plan.run(|_, _| true).is_err());
        assert_eq!(fs::read(target)?, b"keep");
        Ok(())
    }

    #[test]
    fn failed_system_copy_never_deletes_the_selection() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = crate::App::new(&ctx);
        app.clipboard.settings.text_mib = 1;
        let mut src = tab(&vec![0x78; MIB / 2]);
        src.grid.format = Format::Binary;
        app.tabs[0] = src;
        assert!(app.action(crate::Action::Cut, &ctx).is_err());
        assert_eq!(app.tabs[0].doc.len(), MIB as u64 / 2);
        assert!(!app.tabs[0].doc.dirty());
        app.clipboard.active = 2;
        app.action(crate::Action::Cut, &ctx)?;
        assert!(app.tabs[0].doc.is_empty());
        app.action(crate::Action::Paste, &ctx)?;
        assert_eq!(app.tabs[0].doc.len(), MIB as u64 / 2);
        Ok(())
    }
}
