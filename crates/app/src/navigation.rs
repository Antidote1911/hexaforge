use crate::interface::say;
use crate::interface::tr;
use crate::{Action, Tab, addressing::Base, job::Job, theme::*};
use eframe::egui::*;
use hexaforge_editor::{address, number};
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Repeat,
    PreviousSector,
    NextSector,
    PointerLe,
    PointerBe,
    Field,
    Parent,
    PreviousRun,
    NextRun,
    PinStart,
    PinEnd,
    SelectPins,
    ClearPins,
    ShiftBack,
    ShiftForward,
    Word,
    Line,
}
use Move::*;
pub const COMMANDS: &[(&str, &str, &str, Action)] = &[
    (
        "repeat-jump",
        "Répéter le déplacement",
        "Ctrl+J",
        Action::Navigate(Repeat),
    ),
    (
        "sector-prev",
        "Secteur précédent",
        "Alt+PageUp",
        Action::Navigate(PreviousSector),
    ),
    (
        "sector-next",
        "Secteur suivant",
        "Alt+PageDown",
        Action::Navigate(NextSector),
    ),
    (
        "pointer-le",
        "Sélection comme adresse LE",
        "",
        Action::Navigate(PointerLe),
    ),
    (
        "pointer-be",
        "Sélection comme adresse BE",
        "",
        Action::Navigate(PointerBe),
    ),
    (
        "select-field",
        "Sélectionner le champ",
        "",
        Action::Navigate(Field),
    ),
    (
        "select-parent",
        "Étendre à la structure parente",
        "",
        Action::Navigate(Parent),
    ),
    (
        "previous-run",
        "Octet différent précédent",
        "Ctrl+Haut",
        Action::Navigate(PreviousRun),
    ),
    (
        "next-run",
        "Octet différent suivant",
        "Ctrl+Bas",
        Action::Navigate(NextRun),
    ),
    (
        "select-word",
        "Sélectionner un mot de 16 bits",
        "Ctrl+D",
        Action::Navigate(Word),
    ),
    (
        "select-line",
        "Sélectionner la ligne",
        "Ctrl+L",
        Action::Navigate(Line),
    ),
    (
        "pin-start",
        "Marquer le début",
        "",
        Action::Navigate(PinStart),
    ),
    ("pin-end", "Marquer la fin", "", Action::Navigate(PinEnd)),
    (
        "pin-select",
        "Sélectionner entre les bornes",
        "",
        Action::Navigate(SelectPins),
    ),
    (
        "pin-clear",
        "Effacer les bornes",
        "",
        Action::Navigate(ClearPins),
    ),
    (
        "shift-back",
        "Décaler la sélection en arrière",
        "Alt+Maj+←",
        Action::Navigate(ShiftBack),
    ),
    (
        "shift-forward",
        "Décaler la sélection en avant",
        "Alt+Maj+→",
        Action::Navigate(ShiftForward),
    ),
];

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Unit {
    #[default]
    Address,
    Line,
    Sector,
    Word,
}
impl Unit {
    fn label(self) -> &'static str {
        match self {
            Self::Address => tr("Adresse"),
            Self::Line => tr("Ligne"),
            Self::Sector => tr("Secteur"),
            Self::Word => tr("Mot 16 bits"),
        }
    }
}
#[derive(Default)]
pub struct Navigation {
    pub visible: bool,
    focus: bool,
    pub(crate) pinned: bool,
    pub(crate) timer: crate::editing::BarTimer,
    start: String,
    count: String,
    end_mode: bool,
    unit: Unit,
    column: String,
    sector: String,
    pub sector_default: u64,
    recent: Vec<u64>,
    last_relative: Option<String>,
    pub job: Option<Job<Option<u64>>>,
    origin: (u64, u64),
}
impl Navigation {
    pub fn open(&mut self) {
        self.visible = true;
        self.timer = Default::default();
        self.focus = true;
        self.start.clear();
        self.column.clear();
        self.count.clear();
        self.unit = Unit::Address;
        self.end_mode = false;
    }
    /// Open with an address already typed.
    pub fn propose(&mut self, address: &str) {
        self.open();
        self.start = address.into();
    }
    pub fn open_line(&mut self) {
        self.open();
        self.unit = Unit::Line;
    }
    pub fn sector_size(&self) -> io::Result<u64> {
        if self.sector.is_empty() {
            return Ok(if self.sector_default == 0 {
                512
            } else {
                self.sector_default
            });
        }
        number(&self.sector)
            .ok()
            .filter(|&n| n > 0)
            .ok_or_else(|| io::Error::other(tr("Taille de secteur invalide")))
    }
    fn remember(&mut self, pos: u64) {
        self.recent.retain(|&p| p != pos);
        self.recent.insert(0, pos);
        self.recent.truncate(20);
    }
    fn destination(&self, base: Base, cursor: u64, len: u64, cols: u64) -> io::Result<u64> {
        if self.unit == Unit::Address {
            return base.parse(&self.start, cursor, len);
        }
        let row = number(&self.start)?;
        let stride = match self.unit {
            Unit::Line => cols.max(1),
            Unit::Sector => self.sector_size()?,
            Unit::Word => 2,
            _ => unreachable!(),
        };
        let col = if self.unit == Unit::Word || self.column.is_empty() {
            0
        } else {
            number(&self.column)?
        };
        if col >= stride {
            return Err(io::Error::other(tr(
                "Décalage hors des limites de cette unité",
            )));
        }
        row.checked_mul(stride)
            .and_then(|n| n.checked_add(col))
            .filter(|&p| p <= len)
            .ok_or_else(|| io::Error::other(tr("Adresse hors du document")))
    }
}

impl Tab {
    fn jump_to_input(&mut self) -> io::Result<()> {
        let len = self.doc.len();
        let nav = &mut self.nav;
        let pos = if self.text.visible && nav.unit == Unit::Line {
            let line = number(&nav.start)?;
            let column = if nav.column.trim().is_empty() {
                1
            } else {
                number(&nav.column)?
            };
            self.text.ready(&self.doc)?.address(line, column)?
        } else {
            nav.destination(self.base, self.cursor.pos, len, self.grid.cols)?
        };
        if nav.count.trim().is_empty() {
            self.cursor.go(pos, false, len);
        } else {
            self.cursor
                .select(pos..range_end(self.base, &nav.count, nav.end_mode, pos, len)?);
        }
        if nav.unit == Unit::Address && nav.start.trim().starts_with(['+', '-']) {
            nav.last_relative = Some(nav.start.clone());
        }
        nav.remember(pos);
        self.reason = Some("Aller à");
        Ok(())
    }
    pub fn navigate(&mut self, mv: Move) -> io::Result<()> {
        let len = self.doc.len();
        let pos = self.cursor.pos;
        let selected = self.cursor.selected_or_byte(len);
        match mv {
            Repeat => {
                let text =
                    self.nav.last_relative.as_ref().ok_or_else(|| {
                        io::Error::other(tr("Aucun déplacement relatif à répéter"))
                    })?;
                let dest = address(text, pos, len)?;
                self.cursor.go(dest, false, len);
                self.nav.remember(dest);
            }
            PreviousSector | NextSector => {
                let size = self.nav.sector_size()?;
                let start = pos / size * size;
                let dest = if mv == PreviousSector {
                    start.checked_sub(size)
                } else {
                    start.checked_add(size)
                };
                let dest = dest.filter(|&n| n < len).ok_or_else(|| {
                    io::Error::other(tr("Aucun autre secteur dans cette direction"))
                })?;
                self.cursor.go(dest, false, len);
            }
            PointerLe | PointerBe => {
                let (_, offset) = self.pointer(mv == PointerLe)?;
                self.cursor.go(offset, false, len);
                self.nav.remember(offset);
            }
            Field | Parent => {
                self.structure.refresh(&self.doc);
                let report = self
                    .structure
                    .report()
                    .ok_or_else(|| io::Error::other(tr("Aucun modèle reconnu à cette adresse")))?;
                let mut node = &report.root;
                if !node.range.contains(&selected.start) || selected.end > node.range.end {
                    return Err(io::Error::other(tr("Sélection hors du modèle")));
                }
                if mv == Parent && node.range == selected {
                    return Err(io::Error::other(tr("La racine est déjà sélectionnée")));
                }
                while let Some(child) = node.children.iter().find(|f| {
                    f.range.start <= selected.start
                        && f.range.end >= selected.end
                        && (mv == Field || f.range != selected)
                }) {
                    node = child;
                }
                self.cursor.select(node.range.clone());
                self.structure.visible = true;
            }
            PreviousRun | NextRun => {
                let snapshot = self.doc.snapshot().clone();
                self.nav.origin = (pos, self.doc.revision());
                self.nav.job = Some(Job::named(
                    tr("Navigation dans le document"),
                    move |progress| {
                        hexaforge_search::different(&snapshot, pos, mv == PreviousRun, progress)
                    },
                ));
            }
            PinStart | PinEnd => self.doc.pin(mv == PinEnd, pos)?,
            SelectPins => {
                let [Some(a), Some(b)] = self.doc.pins() else {
                    return Err(io::Error::other(tr(
                        "Marquez le début et la fin de la plage",
                    )));
                };
                self.cursor.select(a.min(b)..a.max(b) + 1);
            }
            ClearPins => self.doc.clear_pins(),
            ShiftBack | ShiftForward => {
                let r = self
                    .cursor
                    .selection(len)
                    .ok_or_else(|| io::Error::other(tr("Sélectionnez une plage à déplacer")))?;
                let width = r.end - r.start;
                let start = if mv == ShiftBack {
                    r.start.checked_sub(width)
                } else {
                    Some(r.end)
                };
                let start = start
                    .filter(|&p| p <= len - width)
                    .ok_or_else(|| io::Error::other(tr("Déplacement hors du document")))?;
                let reversed = self.cursor.pos > r.start;
                self.cursor.select(start..start + width);
                if reversed {
                    self.cursor.reverse();
                }
            }
            Word | Line if self.text.visible => self.text_select(mv == Line)?,
            Word | Line => {
                let size = if mv == Word { 2 } else { self.grid.cols.max(1) };
                if pos >= len {
                    return Err(io::Error::other(tr("Placez le curseur sur un octet")));
                }
                let start = pos / size * size;
                self.cursor
                    .select(start..start.saturating_add(size).min(len));
            }
        }
        self.reason = match mv {
            Field | Parent => Some("Champ du modèle"),
            PreviousSector | NextSector => Some(tr("Secteur")),
            PointerLe | PointerBe => Some(tr("Pointeur")),
            Repeat => Some(tr("Saut relatif")),
            ShiftBack | ShiftForward | SelectPins | Word | Line => Some("Sélection"),
            _ => None,
        };
        Ok(())
    }
    /// Address held by the selected bytes and its offset in the document.
    pub fn pointer(&self, little: bool) -> io::Result<(u64, u64)> {
        let len = self.doc.len();
        let r = self
            .cursor
            .selection(len)
            .filter(|r| r.end - r.start <= 8 && !self.columns.active())
            .ok_or_else(|| {
                io::Error::other(tr("Sélectionnez de 1 à 8 octets pour lire une adresse"))
            })?;
        let mut bytes = self.doc.snapshot().slice(r)?;
        if little {
            bytes.reverse();
        }
        let addr = bytes.iter().fold(0u64, |acc, &v| acc << 8 | u64::from(v));
        let offset = addr.wrapping_sub(self.base.0);
        if offset >= len {
            return Err(io::Error::other(say!(
                "Adresse 0x{addr:X} hors du document" => "Address 0x{addr:X} is outside the document"
            )));
        }
        Ok((addr, offset))
    }
    pub fn poll_nav(&mut self) -> io::Result<()> {
        if self.nav.origin != (self.cursor.pos, self.doc.revision()) {
            self.nav.job = None;
        }
        if let Some(result) = Job::poll(&mut self.nav.job) {
            let next = result?.ok_or_else(|| {
                io::Error::other(tr("Aucun octet différent dans cette direction"))
            })?;
            self.cursor.go(next, false, self.doc.len());
            self.reason = Some(tr("Octet différent"));
        }
        Ok(())
    }
}

pub fn panel(ui: &mut Ui, t: &mut Tab, message: &mut String) {
    let mut go = false;
    let nav = &mut t.nav;
    let mut recent = None;
    ui.horizontal_wrapped(|ui|{
        if ui.button("×").on_hover_text(tr("Fermer")).clicked(){nav.visible=false;}
        ui.strong(tr("Aller à"));
        ComboBox::from_id_salt("unit").width(114.).selected_text(nav.unit.label()).show_ui(ui,|ui|{
            for unit in [Unit::Address,Unit::Line,Unit::Sector,Unit::Word]{
                ui.selectable_value(&mut nav.unit,unit,unit.label());
            }
        });
        let mut input=|ui:&mut Ui,text:&mut String,width:f32,hint:&str|{
            let response=ui.add(TextEdit::singleline(text).font(TextStyle::Monospace).desired_width(width).hint_text(hint));
            go|=response.lost_focus() && ui.input(|i|i.key_pressed(Key::Enter));
            response
        };
        let start=input(ui,&mut nav.start,159.,if nav.unit==Unit::Address{"0x1000, +32, <16"}else if t.text.visible && nav.unit==Unit::Line{tr("Ligne depuis 1")}else{tr("Indice depuis 0")});
        if std::mem::take(&mut nav.focus){start.request_focus();}
        start.on_hover_text(tr("Préfixes 0x, 0b, 0o, 0d ou suffixes h, b, o, d\n@ pour un offset physique, + et − depuis le curseur, < depuis la fin"));
        if nav.unit==Unit::Line || nav.unit==Unit::Sector{
            input(ui,&mut nav.column,90.,if nav.unit==Unit::Line && t.text.visible{tr("Col. depuis 1")}else if nav.unit==Unit::Line{tr("Colonne")}else{tr("Décalage")});
        }
        if nav.unit==Unit::Sector{ui.label(tr("Taille"));input(ui,&mut nav.sector,80.,&if nav.sector_default==0 {"512".to_string()} else {nav.sector_default.to_string()});}
        ComboBox::from_id_salt("range-unit").width(110.).selected_text(if nav.end_mode{tr("Fin incluse")}else{tr("Longueur")}).show_ui(ui,|ui|{
            ui.selectable_value(&mut nav.end_mode,false,tr("Longueur"));
            ui.selectable_value(&mut nav.end_mode,true,tr("Fin incluse"));
        });
        input(ui,&mut nav.count,118.,tr("Facultatif"));
        go|=ui.add(Button::new(tr("Aller")).fill(colors().selection)).clicked();
        ui.menu_button(tr("Récents"),|ui|{
            if nav.recent.is_empty(){ui.label(small(tr("Aucun saut récent")));}
            for &offset in &nav.recent{
                if ui.add_enabled(offset<=t.doc.len(),Button::new(mono(format!("0x{:08X}",t.base.display(offset)),colors().accent))).clicked(){recent=Some(offset);ui.close();}
            }
        });
        ui.checkbox(&mut nav.pinned,tr("Garder le focus"));
    });
    if let Some(offset) = recent {
        t.cursor.go(offset, false, t.doc.len());
        t.nav.remember(offset);
        t.reason = Some(tr("Saut récent"));
        t.nav.visible = t.nav.pinned;
        t.nav.focus = t.nav.pinned;
        message.clear();
    } else if go {
        match t.jump_to_input() {
            Ok(()) => {
                message.clear();
                t.nav.visible = t.nav.pinned;
                t.nav.focus = t.nav.pinned;
            }
            Err(e) => {
                *message = e.to_string();
                t.nav.focus = true;
            }
        }
        ui.ctx().request_repaint();
    }
}

fn range_end(base: Base, input: &str, by_end: bool, start: u64, len: u64) -> io::Result<u64> {
    let end = if by_end {
        base.parse(input, start, len)?.checked_add(1)
    } else {
        start.checked_add(number(input)?)
    };
    end.filter(|&e| e > start && e <= len)
        .ok_or_else(|| io::Error::other(tr("Plage vide ou hors du fichier")))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inclusive_range() {
        assert_eq!(range_end(Base(0), "0xFF", true, 250, 256).unwrap(), 256);
        assert_eq!(range_end(Base(0), "6", false, 250, 256).unwrap(), 256);
        assert!(range_end(Base(0), "0", false, 0, 10).is_err());
        assert!(range_end(Base(0), "1", true, 3, 10).is_err());
        assert!(range_end(Base(0), "2", false, u64::MAX - 1, u64::MAX).is_err());
    }
}
#[cfg(test)]
mod behavior {
    use super::*;
    use hexaforge_core::{Access, Document};
    #[test]
    fn line_sector_word_recent_and_relative_go_to() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(vec![0; 8192], Access::Resizable),
            ..Default::default()
        };
        t.grid.cols = 16;
        t.nav.open();
        t.nav.unit = Unit::Line;
        t.nav.start = "4".into();
        t.nav.column = "0b11".into();
        t.jump_to_input()?;
        assert_eq!(t.cursor.pos, 67);
        t.nav.unit = Unit::Sector;
        t.nav.sector = "1024".into();
        t.jump_to_input()?;
        assert_eq!(t.cursor.pos, 4099);
        t.navigate(PreviousSector)?;
        assert_eq!(t.cursor.pos, 3072);
        t.navigate(NextSector)?;
        assert_eq!(t.cursor.pos, 4096);
        t.nav.unit = Unit::Word;
        t.jump_to_input()?;
        assert_eq!(t.cursor.pos, 8);
        t.nav.unit = Unit::Address;
        t.nav.start = "+10h".into();
        t.jump_to_input()?;
        t.navigate(Repeat)?;
        assert_eq!(t.cursor.pos, 40);
        assert_eq!(t.nav.recent[0..3], [40, 24, 8]);
        t.navigate(Word)?;
        assert_eq!(t.cursor.selection(8192), Some(40..42));
        t.navigate(Line)?;
        assert_eq!(t.cursor.selection(8192), Some(32..48));
        t.nav.unit = Unit::Sector;
        t.nav.start = u64::MAX.to_string();
        assert!(t.jump_to_input().is_err());
        Ok(())
    }
    #[test]
    fn byte_order_and_adjusted_addresses() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(vec![0x40, 0x04, 0x05, 0x40, 7, 9], Access::Resizable),
            base: Base(0x4000),
            ..Default::default()
        };
        t.cursor.select(0..2);
        t.navigate(PointerBe)?;
        assert_eq!(t.cursor.pos, 4);
        t.cursor.select(2..4);
        t.navigate(PointerLe)?;
        assert_eq!(t.cursor.pos, 5);
        t.cursor.select(0..2);
        assert!(t.navigate(PointerLe).is_err());
        assert_eq!(t.cursor.selection(6), Some(0..2));
        Ok(())
    }
    #[test]
    fn model_hover_and_parent_navigation_work_from_grid() -> io::Result<()> {
        let mut bytes = vec![0; 58];
        bytes[..2].copy_from_slice(b"BM");
        bytes[2] = 58;
        bytes[10] = 54;
        bytes[14] = 40;
        bytes[18] = 1;
        bytes[22] = 1;
        let mut t = Tab {
            doc: Document::from_bytes(bytes, Access::Resizable),
            ..Default::default()
        };
        t.cursor.go(19, false, 58);
        t.navigate(Field)?;
        assert_eq!(t.cursor.selection(58), Some(18..22));
        let hint = t.structure.hover(19, Base(0x1000)).unwrap();
        assert!(hint.contains("0x00001012") && hint.contains("Parent"));
        assert_eq!(t.structure.focus.as_ref().unwrap().0, 18..22);
        assert!(t.structure.parent.as_ref().unwrap().0.contains(&17));
        t.navigate(Parent)?;
        let parent = t.cursor.selection(58).unwrap();
        assert!(parent.start < 18 && parent.end >= 22);
        assert!(t.structure.highlights(0..58)[19].is_some());
        Ok(())
    }
}

#[cfg(test)]
mod pins {
    use super::*;
    #[test]
    fn select_reverse_and_shift_without_partial_moves() -> io::Result<()> {
        let mut t = Tab::default();
        t.doc.replace(0..0, vec![0; 12], "Créer")?;
        t.cursor.go(7, false, 12);
        t.navigate(PinStart)?;
        t.cursor.go(4, false, 12);
        t.navigate(PinEnd)?;
        t.navigate(SelectPins)?;
        assert_eq!(t.cursor.selection(12), Some(4..8));
        t.cursor.reverse();
        t.navigate(ShiftForward)?;
        assert_eq!((t.cursor.pos, t.cursor.anchor), (11, Some(8)));
        assert!(t.navigate(ShiftForward).is_err());
        assert_eq!(t.cursor.selection(12), Some(8..12));
        t.navigate(ShiftBack)?;
        t.navigate(ShiftBack)?;
        assert_eq!(t.cursor.selection(12), Some(0..4));
        t.navigate(ClearPins)?;
        assert!(t.navigate(SelectPins).is_err());
        Ok(())
    }
}
