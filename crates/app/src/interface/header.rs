use super::tr;
use crate::{Action, icons::Icon, shortcuts::Keys, theme::*};
use eframe::egui::*;
use std::time::{Duration, Instant};

const HIGHLIGHT: Duration = Duration::from_millis(650);

pub(crate) fn menu_for(action: Action) -> &'static str {
    use Action::*;
    match action {
        New | Open | GdbServer | ProcessMap | Devices | RemoteFile | Udp | SerialConsole
        | LocalApi | CommandSource | Import | ImportText | ImportPatch | ImportModified
        | ExportPatch(_) | Save | SaveAs | SaveAll | SaveCopy | SaveSelection | FileParts
        | EraseFile | Print | ExportImage | MarkdownReport | ExportAs | Recover | Properties
        | RenameTab | CopyPath | DiskFile(_) | ShowFolder | OpenExternal | Close | CloseAll
        | CloseOthers | Exit | Lock | FollowFile | Reload => "Fichier",
        Undo | Redo | All | Reverse | Copy | Cut | Paste | PasteText | CopyAs | PasteAs
        | CopyFormat(_) | RangeTask(_) | DeleteSelection | Transfer | Rewrite(_)
        | LineCommand(_) | CodeTool(_) | ConvertText | FormatText | FormatAgain
        | InsertFormatted | TransformValues | Sort | Rectangle | RangeEdit | Insert | History => {
            "Édition"
        }
        Find | FindSelection | ExtractStrings | Constants | FindFiles | Expressions | Wildcards
        | Replace | ReplaceAll | Jump | Back | Forward | Visit(_) | Navigate(_) | Next | Prev
        | ExportResults(_) | Clear => "Recherche",
        Bookmark | QuickMark | ImportMarks | ExportMarks(_) | NextMark | PrevMark | Bookmarks
        | MarkRange(_) => "Signets",
        Projects | NewProject | OpenProject => "Projet",
        View(_) | Activity | Diagnostics => "Fenêtre",
        Help(_) | HomeScreen | Learning => "Aide",
        ColorRules | ProfileSettings | WorkspaceSettings | DecodeSelection | OpenRange
        | RangeSource | Pages | MiniMap | LoadTable | CharacterSets | TextView | SetBase
        | AppearanceSettings | Fullscreen | Inspector | Structure => "Affichage",
        Palette | Compare | NextDiff | PrevDiff | Relocate | CompareThree | RelocationSample
        | NextChange | PrevChange | NextPlace | PrevPlace | ExportFields(_) | ExportDiff(_)
        | Visualize | Analyse | Identify | Checksums | Instructions | Models | Scripts
        | Launchers | Catalogue | RunModel | ModelTool(_) | TogglePoint(_) | ModelLine(_)
        | Calculate | Converter(_) | DataGraph | Network | Wikipedia | Programs | RustModules
        | ManageExtensions | Settings | KeySettings | ToolbarSettings | FileSettings => "Outils",
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Header {
    cue: Option<(&'static str, Instant)>,
}

impl Header {
    pub fn shortcut(&mut self, action: Action) {
        self.cue = Some((menu_for(action), Instant::now() + HIGHLIGHT));
    }

    fn active(self, title: &str, now: Instant) -> Option<Duration> {
        let (menu, until) = self.cue?;
        if title != menu {
            return None;
        }
        until.checked_duration_since(now)
    }

    pub fn menu(self, ui: &mut Ui, title: &'static str, contents: impl FnOnce(&mut Ui)) {
        use crate::learning::{Show, Spot, mark, requested};
        let response = ui.menu_button(tr(title), contents).response;
        let popup = Popup::default_response_id(&response);
        let mut lit = response.rect.expand(2.);
        if requested(ui.ctx()) == Some(Show::Menu(title)) {
            Popup::open_id(ui.ctx(), popup);
        }
        if Popup::is_id_open(ui.ctx(), popup)
            && let Some(rect) = ui.ctx().memory(|m| m.area_rect(popup))
        {
            lit |= rect;
        }
        mark(ui.ctx(), Spot::Menu(title), lit);
        if let Some(remaining) = self.active(title, Instant::now()) {
            let r = response.rect;
            let alpha = (remaining.as_secs_f32() * 5.).min(1.);
            let accent = colors().accent.gamma_multiply(alpha);
            ui.painter().rect_filled(r, 3., accent.gamma_multiply(0.17));
            ui.painter()
                .hline(r.x_range(), r.bottom() - 1., (2., accent));
            ui.ctx()
                .request_repaint_after(remaining.min(Duration::from_millis(30)));
        }
    }

    pub fn palette(ui: &mut Ui, keys: &Keys, action: &mut Option<Action>) {
        let width = ui.available_width();
        if width < 30. {
            return;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = if width > 248. {
                tr("Palette de commandes")
            } else {
                ""
            };
            let icon = Icon::Command(Action::Palette);
            if icon
                .button(ui, label, &keys.hint(Action::Palette), 15., true, false)
                .clicked()
            {
                *action = Some(Action::Palette);
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_cue_expires_without_opening_a_menu() {
        let mut header = Header::default();
        assert_eq!(header.active("Fichier", Instant::now()), None);
        header.shortcut(Action::Open);
        let now = Instant::now();
        assert!(header.active("Fichier", now).is_some());
        assert_eq!(
            header.active("Fichier", now + HIGHLIGHT + Duration::from_secs(1)),
            None
        );
        header.shortcut(Action::Find);
        assert!(header.active("Recherche", Instant::now()).is_some());
        assert_eq!(header.active("Fichier", Instant::now()), None);
    }
}
