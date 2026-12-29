use crate::{
    Action::{self, *},
    theme::*,
};
use eframe::egui::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Command(Action),
    Grid,
    Settings,
    More,
    Grip,
}

impl Icon {
    /// Leading icon of a menu entry, in the color of its text.
    pub fn atom<'a>(self) -> Atom<'a> {
        Self::slot(Some(self))
    }
    /// Same width with or without an icon, to keep the entries aligned.
    pub fn slot<'a>(icon: Option<Self>) -> Atom<'a> {
        Atom::paint(vec2(16., 16.), move |ui: &Ui, args| {
            if let Some(icon) = icon {
                icon.draw(
                    ui.painter(),
                    args.rect.center(),
                    14.,
                    args.fallback_text_color,
                );
            }
        })
    }
    pub fn draw(self, p: &Painter, c: Pos2, size: f32, color: Color32) {
        let s = size / 18.;
        let pt = |x: f32, y: f32| c + vec2(x * s, y * s);
        let pen = Stroke::new(1.5 * s, color);
        let line = |pts: &[(f32, f32)]| {
            p.add(Shape::line(
                pts.iter().map(|&(x, y)| pt(x, y)).collect(),
                pen,
            ));
        };
        let rect = |x, y, w, h| {
            p.rect_stroke(
                Rect::from_min_size(pt(x, y), vec2(w * s, h * s)),
                1.,
                pen,
                StrokeKind::Middle,
            );
        };
        let dot = |x, y| {
            p.circle_filled(pt(x, y), 1.25 * s, color);
        };
        let ring = |x, y, r| {
            p.circle_stroke(pt(x, y), r * s, pen);
        };
        use Icon::*;
        match self {
            Command(ProfileSettings) => {
                line(&[
                    (-6., -7.),
                    (2., -7.),
                    (6., -3.),
                    (6., 7.),
                    (-6., 7.),
                    (-6., -7.),
                ]);
                line(&[(2., -7.), (2., -3.), (6., -3.)]);
                line(&[(-3., 0.), (3., 0.)]);
                line(&[(-3., 3.), (1., 3.)]);
            }
            Command(View(cmd)) => {
                rect(-7., -6., 14., 12.);
                match cmd {
                    crate::views::Command::Below => line(&[(-7., 0.), (7., 0.)]),
                    crate::views::Command::Duplicate | crate::views::Command::Detach => {
                        rect(-3., -2., 8., 6.)
                    }
                    _ => line(&[(0., -6.), (0., 6.)]),
                }
            }
            Command(WorkspaceSettings) => {
                rect(-7., -6., 14., 12.);
                line(&[(2., -6.), (2., 6.)]);
                line(&[(-7., 2.), (2., 2.)]);
            }
            Command(HomeScreen) => {
                line(&[(-8., 0.), (0., -7.), (8., 0.)]);
                line(&[
                    (-6., -1.),
                    (-6., 6.),
                    (-2., 6.),
                    (-2., 1.),
                    (2., 1.),
                    (2., 6.),
                    (6., 6.),
                    (6., -1.),
                ]);
            }
            Command(Help(_) | Learning) => {
                ring(0., 0., 7.);
                line(&[
                    (-2.5, -2.),
                    (-1.5, -4.),
                    (1., -4.),
                    (2.5, -2.),
                    (2., -0.5),
                    (0., 1.),
                ]);
                dot(0., 4.);
            }
            Command(CopyPath) => {
                rect(-6., -7., 10., 11.);
                rect(-3., -4., 10., 11.);
            }
            Command(DeleteSelection) => {
                Command(DiskFile(crate::documents::FileAction::Trash)).draw(p, c, size, color);
            }
            Command(DiskFile(op)) => match op {
                crate::documents::FileAction::Mail => {
                    rect(-7., -5., 14., 10.);
                    line(&[(-7., -5.), (0., 1.), (7., -5.)]);
                }
                crate::documents::FileAction::Rename => {
                    line(&[
                        (-7., 7.),
                        (-5., 2.),
                        (4., -7.),
                        (7., -4.),
                        (-2., 5.),
                        (-7., 7.),
                    ]);
                    line(&[(0., 7.), (7., 7.)]);
                }
                crate::documents::FileAction::Trash => {
                    rect(-5., -4., 10., 11.);
                    line(&[(-7., -4.), (7., -4.)]);
                    line(&[(-2., -7.), (2., -7.)]);
                    for x in [-2., 2.] {
                        line(&[(x, -1.), (x, 4.)]);
                    }
                }
            },
            Command(New) => {
                line(&[(0., -6.), (0., 6.)]);
                line(&[(-6., 0.), (6., 0.)]);
            }
            Command(
                ExportFields(_) | ExportResults(_) | ExportDiff(_) | ExportPatch(_) | ExportAs
                | MarkdownReport | ExportImage,
            ) => {
                line(&[(-6., 2.), (-6., 6.), (6., 6.), (6., 2.)]);
                line(&[(0., 2.), (0., -7.)]);
                line(&[(-3., -4.), (0., -7.), (3., -4.)]);
            }
            Command(
                Import | ImportText | ImportPatch | ImportModified | ShowFolder | OpenExternal
                | RenameTab,
            ) => {
                line(&[(-6., -1.), (-6., 6.), (6., 6.), (6., -1.)]);
                line(&[(0., -7.), (0., 2.)]);
                line(&[(-3., -1.), (0., 2.), (3., -1.)]);
            }
            Command(Print) => {
                rect(-5., -7., 10., 4.);
                line(&[
                    (-5., 4.),
                    (-7., 4.),
                    (-7., -3.),
                    (7., -3.),
                    (7., 4.),
                    (5., 4.),
                ]);
                rect(-5., 1., 10., 6.);
                line(&[(-3., 4.), (3., 4.)]);
            }
            Command(Programs) => {
                rect(-7., -6., 14., 12.);
                line(&[(-7., -3.), (7., -3.)]);
                line(&[(-4., -1.), (-1., 1.), (-4., 3.)]);
                line(&[(1., 3.), (4., 3.)]);
            }
            Command(Projects | NewProject | OpenProject) => {
                rect(-7., -7., 5., 4.);
                line(&[(-5., -3.), (-5., 5.), (-1., 5.)]);
                line(&[(-5., -1.), (-1., -1.)]);
                rect(0., -3., 7., 4.);
                rect(0., 3., 7., 4.);
                if self == Command(NewProject) {
                    line(&[(2., -6.), (7., -6.)]);
                    line(&[(4.5, -8.), (4.5, -4.)]);
                } else if self == Command(OpenProject) {
                    line(&[(1., -5.), (6., -8.), (6., -5.)]);
                }
            }
            Command(CommandSource) => {
                rect(-7., -6., 14., 12.);
                line(&[(-5., -3.), (-2., 0.), (-5., 3.)]);
                line(&[(0., 3.), (5., 3.)]);
            }
            Command(LocalApi) => {
                rect(-7., -7., 14., 5.);
                line(&[(0., -2.), (0., 2.), (-5., 2.), (-5., 5.)]);
                line(&[(0., 2.), (5., 2.), (5., 5.)]);
                rect(-7., 4., 4., 3.);
                rect(3., 4., 4., 3.);
            }
            Command(SerialConsole) => {
                rect(-7., -7., 14., 14.);
                line(&[
                    (-5., 1.),
                    (-3., 1.),
                    (-3., -3.),
                    (0., -3.),
                    (0., 3.),
                    (3., 3.),
                    (3., -1.),
                    (5., -1.),
                ]);
            }
            Command(GdbServer) => {
                rect(-7., -7., 14., 11.);
                line(&[(-5., -4.), (-2., -1.5), (-5., 1.)]);
                line(&[(0., 1.), (4., 1.)]);
                line(&[(0., 4.), (0., 7.)]);
                line(&[(-4., 7.), (4., 7.)]);
            }
            Command(Network) => {
                line(&[(-7., -3.), (7., -3.), (3., -7.)]);
                line(&[(7., 3.), (-7., 3.), (-3., 7.)]);
            }
            Command(Udp) => {
                for x in [-7., -2., 3.] {
                    rect(x, -6., 4., 4.);
                }
                line(&[(-7., 2.), (-7., 6.), (7., 6.), (7., 2.)]);
                line(&[(-3., 1.), (0., 4.), (3., 1.)]);
            }
            Command(RemoteFile) => {
                rect(-7., -7., 14., 5.);
                line(&[(-5., -4.5), (-3., -4.5)]);
                line(&[(0., -2.), (0., 7.)]);
                line(&[(-4., 3.), (0., 7.), (4., 3.)]);
            }
            Command(ProcessMap) => {
                rect(-7., -5., 14., 9.);
                for x in [-5., -2., 1., 4.] {
                    line(&[(x, 4.), (x, 7.)]);
                    line(&[(x, -5.), (x, -7.)]);
                }
                line(&[(-4., -1.), (-2., -1.), (0., -3.), (2., 1.), (4., 1.)]);
            }
            Command(Devices) => {
                line(&[
                    (-7., 1.),
                    (-4., -6.),
                    (4., -6.),
                    (7., 1.),
                    (7., 6.),
                    (-7., 6.),
                    (-7., 1.),
                    (7., 1.),
                ]);
                line(&[(2., 3.5), (4., 3.5)]);
            }
            Command(Open) => {
                line(&[
                    (-7., 5.),
                    (-7., -6.),
                    (-2., -6.),
                    (0., -4.),
                    (6., -4.),
                    (6., -2.),
                ]);
                line(&[(-7., 5.), (-4., -2.), (8., -2.), (5., 5.), (-7., 5.)]);
            }
            Command(EraseFile) => {
                line(&[(-7., -4.), (7., -4.)]);
                line(&[(-2., -4.), (-2., -7.), (2., -7.), (2., -4.)]);
                line(&[(-5., -4.), (-4., 7.), (4., 7.), (5., -4.)]);
                for x in [-1.6, 1.6] {
                    line(&[(x, -1.), (x, 4.)]);
                }
            }
            Command(Save | SaveAs | SaveAll | SaveSelection | FileParts | SaveCopy) => {
                line(&[
                    (-6., 6.),
                    (-6., -6.),
                    (3., -6.),
                    (6., -3.),
                    (6., 6.),
                    (-6., 6.),
                ]);
                line(&[(-3., -6.), (-3., -2.), (2., -2.), (2., -6.)]);
                if self == Command(Save) {
                    line(&[(-3., 6.), (-3., 1.), (3., 1.), (3., 6.)]);
                } else {
                    p.circle_filled(pt(5., 4.), 4.8 * s, colors().panel);
                    line(&[(5., 0.5), (5., 7.5)]);
                    line(&[(1.5, 4.), (8.5, 4.)]);
                }
            }
            Command(Undo | Redo) => {
                let d = if self == Command(Undo) { 1. } else { -1. };
                line(&[(-2. * d, -7.), (-6. * d, -3.), (-2. * d, 1.)]);
                line(&[
                    (-6. * d, -3.),
                    (2. * d, -3.),
                    (5. * d, -2.),
                    (6. * d, 0.),
                    (6. * d, 3.),
                    (4. * d, 5.),
                    (1. * d, 6.),
                    (-3. * d, 6.),
                ]);
            }
            Command(
                Bookmark | QuickMark | Bookmarks | NextMark | PrevMark | ImportMarks
                | ExportMarks(_),
            ) => {
                line(&[
                    (-5., 7.),
                    (-5., -7.),
                    (5., -7.),
                    (5., 7.),
                    (0., 3.),
                    (-5., 7.),
                ]);
                match self {
                    Command(ImportMarks | ExportMarks(_)) => {
                        let d = if self == Command(ImportMarks) {
                            1.
                        } else {
                            -1.
                        };
                        line(&[(0., -2. - 2.8 * d), (0., -2. + 2.8 * d)]);
                        line(&[(-2.6, -2.), (0., -2. + 2.8 * d), (2.6, -2.)]);
                    }
                    Command(NextMark | PrevMark) => {
                        let d = if self == Command(NextMark) { 1. } else { -1. };
                        line(&[(-2.5, -2. - d), (0., -2. + d), (2.5, -2. - d)]);
                    }
                    Command(Bookmark | QuickMark) => {
                        line(&[(-2.5, -2.), (2.5, -2.)]);
                        line(&[(0., -4.5), (0., 0.5)]);
                    }
                    _ => {}
                }
            }
            Command(OpenRange | MarkRange(_) | RangeSource) => {
                rect(-7., -4., 11., 11.);
                line(&[(0., -7.), (7., -7.), (7., 0.)]);
                line(&[(-2., 2.), (7., -7.)]);
            }
            Command(MiniMap | Visualize) => {
                rect(-7., -7., 14., 14.);
                line(&[(1., -7.), (1., 7.)]);
                for y in [-4., -1., 2., 4.] {
                    line(&[(3., y), (5., y)]);
                }
                line(&[(-5., -3.), (-1., -3.)]);
                line(&[(-5., 0.), (-2., 0.)]);
            }
            Command(Pages) => {
                rect(-7., -6., 14., 12.);
                line(&[(0., -5.), (0., 6.)]);
                line(&[(-5., -2.), (-2., -2.)]);
                line(&[(2., -2.), (5., -2.)]);
            }
            Command(SetBase) => {
                line(&[(-5., -7.), (-5., 6.), (7., 6.)]);
                line(&[(-2., -4.), (5., -4.), (5., 3.)]);
                line(&[(-1., 2.), (5., -4.)]);
            }
            Command(CodeTool(_)) => {
                line(&[(-3., -5.), (-8., 0.), (-3., 5.)]);
                line(&[(3., -5.), (8., 0.), (3., 5.)]);
            }
            Command(CharacterSets) => {
                for x in [-7., 0., 7.] {
                    line(&[(x, -7.), (x, 7.)]);
                    line(&[(-7., x), (7., x)]);
                }
                line(&[(2., -3.), (5., -3.)]);
            }
            Command(TextView | DecodeSelection | LoadTable | LineCommand(_) | Rewrite(_)) => {
                line(&[(-6., -3.), (-6., -6.), (6., -6.), (6., -3.)]);
                line(&[(0., -6.), (0., 6.)]);
                line(&[(-3., 6.), (3., 6.)]);
            }
            Command(ConvertText) => {
                line(&[(-7., -6.), (3., -6.)]);
                line(&[(-2., -6.), (-2., 5.)]);
                line(&[(1., 3.), (7., 3.)]);
                line(&[(4., 0.), (7., 3.), (4., 6.)]);
            }
            Command(FormatText | FormatAgain | InsertFormatted) => {
                line(&[(-7., -6.), (7., -6.)]);
                line(&[(-2., -2.), (6., -2.)]);
                line(&[(-2., 2.), (4., 2.)]);
                line(&[(-7., 6.), (7., 6.)]);
                if self == Command(FormatAgain) {
                    line(&[(-5., -3.), (-8., 0.), (-5., 3.)]);
                } else {
                    line(&[(-8., -3.), (-5., 0.), (-8., 3.)]);
                }
            }
            Command(Sort) => {
                line(&[(-5., -6.), (-5., 6.)]);
                line(&[(-8., 3.), (-5., 6.), (-2., 3.)]);
                for (y, n) in [(-5., 2.), (0., 5.), (5., 8.)] {
                    line(&[(0., y), (n, y)]);
                }
            }
            Command(TransformValues) => {
                line(&[(-7., -4.), (-1., -4.)]);
                line(&[(-4., -7.), (-4., -1.)]);
                line(&[(1., -4.), (7., -4.)]);
                line(&[(-6., 2.), (-2., 6.)]);
                line(&[(-6., 6.), (-2., 2.)]);
                line(&[(1., 3.), (7., 3.)]);
                line(&[(1., 6.), (7., 6.)]);
            }
            Command(RangeEdit | RangeTask(crate::range_edit::Task::Fill)) => {
                line(&[(-5., -6.), (-7., -6.), (-7., 6.), (-5., 6.)]);
                line(&[(5., -6.), (7., -6.), (7., 6.), (5., 6.)]);
                line(&[(-3., 0.), (3., 0.)]);
                line(&[(0., -3.), (0., 3.)]);
            }
            Command(Replace | ReplaceAll) => {
                line(&[(-7., -4.), (5., -4.), (2., -7.)]);
                line(&[(7., 4.), (-5., 4.), (-2., 7.)]);
                line(&[(5., -4.), (2., -1.)]);
                line(&[(-5., 4.), (-2., 1.)]);
            }
            Command(Expressions | Wildcards) => {
                ring(-5., 5., 1.);
                line(&[(2., -7.), (2., 4.)]);
                line(&[(-3., -4.), (7., 1.)]);
                line(&[(-3., 1.), (7., -4.)]);
            }
            Command(ExtractStrings) => {
                line(&[(-6., -6.), (6., -6.)]);
                line(&[(0., -6.), (0., 2.)]);
                line(&[(-4., 2.), (4., 2.)]);
                for i in [-6., -1., 4.] {
                    line(&[(i, 6.), (i + 2., 6.)]);
                }
            }
            Command(Constants | FindFiles) => {
                line(&[(-6., -7.), (6., -7.), (6., -3.)]);
                line(&[(-6., -7.), (-6., 6.), (0., 6.)]);
                line(&[(-3., -3.), (0., -3.)]);
                ring(3., 2., 3.2);
                line(&[(5., 4.), (8., 7.)]);
            }
            Command(Find | FindSelection) => {
                ring(-1.5, -1.5, 5.);
                line(&[(2., 2.), (7., 7.)]);
            }
            Command(Back | Forward | Visit(_)) => {
                let d = if self == Command(Back) { -1. } else { 1. };
                line(&[(-6. * d, 0.), (6. * d, 0.)]);
                line(&[(d, -5.), (6. * d, 0.), (d, 5.)]);
            }
            Command(Jump | Navigate(_)) => {
                line(&[(-7., 0.), (4., 0.)]);
                line(&[(0., -4.), (4., 0.), (0., 4.)]);
                line(&[(7., -6.), (7., 6.)]);
            }
            Command(Compare) => {
                rect(-7., -6., 5., 12.);
                rect(2., -6., 5., 12.);
                line(&[(-5., -2.), (5., -2.)]);
                line(&[(-5., 2.), (5., 2.)]);
            }
            Command(CompareThree) => {
                for x in [-8., -2., 4.] {
                    rect(x, -6., 4., 12.);
                }
            }
            Command(Relocate | RelocationSample) => {
                rect(-8., -7., 4., 9.);
                rect(-2., -7., 4., 9.);
                rect(4., -2., 4., 9.);
                line(&[(-6., 6.), (1., 6.)]);
                line(&[(-1., 4.), (1., 6.), (-1., 8.)]);
            }
            Command(
                Prev | Next | PrevDiff | NextDiff | PrevChange | NextChange | PrevPlace | NextPlace,
            ) => {
                let d = if matches!(self, Command(Next | NextDiff | NextChange | NextPlace)) {
                    1.
                } else {
                    -1.
                };
                line(&[(-5., -2. * d), (0., 3. * d), (5., -2. * d)]);
            }
            Command(Lock) => {
                rect(-6., -1., 12., 8.);
                line(&[
                    (-3., -1.),
                    (-3., -5.),
                    (-1., -7.),
                    (1., -7.),
                    (3., -5.),
                    (3., -1.),
                ]);
                line(&[(0., 2.), (0., 5.)]);
            }
            Command(Diagnostics) => {
                rect(-7., -6., 14., 12.);
                for y in [-3., 0., 3.] {
                    dot(-4., y);
                    line(&[(-1., y), (4., y)]);
                }
            }
            Command(Activity) => {
                rect(-7., -6., 14., 12.);
                line(&[
                    (-6., 1.),
                    (-3., 1.),
                    (-1., -3.),
                    (2., 3.),
                    (4., 0.),
                    (7., 0.),
                ]);
            }
            Command(History | Recover) => {
                ring(0., 0., 6.5);
                line(&[(0., -4.), (0., 0.), (3., 2.)]);
            }
            Command(Fullscreen | RangeTask(crate::range_edit::Task::Resize)) => {
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        line(&[(3. * x, 7. * y), (7. * x, 7. * y), (7. * x, 3. * y)]);
                    }
                }
            }
            Command(AppearanceSettings | ColorRules) => {
                ring(0., 0., 7.);
                for (x, y) in [(-3., -2.), (0., -4.), (3., -1.), (-2., 3.)] {
                    dot(x, y);
                }
            }
            Command(Instructions) => {
                line(&[(-7., -6.), (-2., -1.), (-7., 4.)]);
                line(&[(0., 5.), (7., 5.)]);
                line(&[(2., -5.), (7., -5.)]);
                line(&[(2., 0.), (5., 0.)]);
            }
            Command(Checksums) => {
                line(&[(-6., -3.), (7., -3.)]);
                line(&[(-7., 3.), (6., 3.)]);
                line(&[(-2., -7.), (-4., 7.)]);
                line(&[(4., -7.), (2., 7.)]);
            }
            Command(Identify) => {
                ring(0., 0., 7.);
                dot(0., -3.5);
                line(&[(-1.5, -0.5), (0., -0.5), (0., 4.), (1.5, 4.)]);
            }
            Command(Catalogue) => {
                rect(-7., -7., 4., 14.);
                rect(-2., -7., 4., 14.);
                line(&[(3., -6.), (6., -7.), (9., 6.), (6., 7.), (3., -6.)]);
                line(&[(-6., 3.), (-3., 3.)]);
                line(&[(-1., 3.), (2., 3.)]);
            }
            Command(RustModules | ManageExtensions) => {
                rect(-7., -7., 6., 6.);
                rect(1., -7., 6., 6.);
                rect(-7., 1., 6., 6.);
                line(&[(1., 4.), (7., 4.)]);
                line(&[(4., 1.), (4., 7.)]);
            }
            Command(Launchers) => {
                line(&[(-6., -6.), (-6., 6.), (3., 0.), (-6., -6.)]);
                line(&[(6., -6.), (6., 6.)]);
            }
            Command(Scripts) => {
                line(&[(-7., -6.), (0., 0.), (-7., 6.)]);
                line(&[(1., 6.), (8., 6.)]);
            }
            Command(Models) => {
                line(&[(-3., -5.), (-7., 0.), (-3., 5.)]);
                line(&[(3., -5.), (7., 0.), (3., 5.)]);
                line(&[(1., -7.), (-1., 7.)]);
            }
            Command(TogglePoint(_) | ModelLine(_)) => {
                ring(0., 0., 6.);
                dot(0., 0.);
            }
            Command(ModelTool(tool)) => {
                use crate::models::Tool::*;
                match tool {
                    RunHere | Resume => {
                        Self::Command(RunModel).draw(p, c, size, color);
                    }
                    Repository => {
                        rect(-7., -6., 14., 12.);
                        line(&[(-7., -2.), (7., -2.)]);
                        line(&[(-2., 1.), (2., 1.)]);
                    }
                    Debug => {
                        rect(-4., -4., 8., 10.);
                        line(&[(-3., -4.), (-3., -7.), (3., -7.), (3., -4.)]);
                        for y in [-3., 1., 5.] {
                            line(&[(-7., y), (-4., y)]);
                            line(&[(4., y), (7., y)]);
                        }
                        line(&[(0., 1.), (0., 6.)]);
                    }
                    Toggle => {
                        ring(0., 0., 6.);
                        dot(0., 0.);
                    }
                    Stop => rect(-5., -5., 10., 10.),
                    Pause => {
                        rect(-5., -6., 2., 12.);
                        rect(3., -6., 2., 12.);
                    }
                    Over => {
                        line(&[(-7., 0.), (-4., -4.), (3., -4.), (6., 0.)]);
                        line(&[(2., 0.), (6., 0.), (6., -4.)]);
                        dot(0., 5.);
                    }
                    Into | Out => {
                        let d = if tool == Into { 1. } else { -1. };
                        line(&[(0., -7. * d), (0., 2. * d)]);
                        line(&[(-4., -2. * d), (0., 2. * d), (4., -2. * d)]);
                        dot(0., 6. * d);
                    }
                    Until => {
                        line(&[(-7., 0.), (3., 0.)]);
                        line(&[(-1., -4.), (3., 0.), (-1., 4.)]);
                        line(&[(6., -6.), (6., 6.)]);
                    }
                }
            }
            Command(RunModel) => {
                line(&[(-4., -7.), (7., 0.), (-4., 7.), (-4., -7.)]);
            }
            Command(Structure) => {
                rect(-7., -7., 5., 4.);
                line(&[(-5., -3.), (-5., 5.), (1., 5.)]);
                line(&[(-5., -1.), (1., -1.)]);
                rect(1., -3., 6., 4.);
                rect(1., 3., 6., 4.);
            }
            Command(Palette) => {
                rect(-7., -6., 14., 12.);
                line(&[(-4., -3.), (-1., 0.), (-4., 3.)]);
                line(&[(1., 3.), (5., 3.)]);
            }
            Command(Wikipedia) => {
                line(&[(-7., -6.), (-4., 6.), (0., -3.), (4., 6.), (7., -6.)]);
                line(&[(-8., -6.), (-5., -6.)]);
                line(&[(5., -6.), (8., -6.)]);
            }
            Command(DataGraph) => {
                rect(-8., -3., 5., 6.);
                line(&[(-3., 0.), (0., 0.), (0., -5.), (3., -5.)]);
                line(&[(0., 0.), (0., 5.), (3., 5.)]);
                rect(3., -7., 5., 4.);
                rect(3., 3., 5., 4.);
            }
            Command(Calculate | Converter(_)) => {
                rect(-6., -7., 12., 14.);
                line(&[(-3., -4.), (3., -4.)]);
                for y in [0., 3.] {
                    for x in [-3., 0., 3.] {
                        dot(x, y);
                    }
                }
            }
            Command(KeySettings | ToolbarSettings | FileSettings | Action::Settings) => {
                Self::Settings.draw(p, c, size, color)
            }
            Command(Analyse) => {
                line(&[(-7., 6.), (7., 6.)]);
                for (x, y) in [(-5., -1.), (-1., -6.), (3., -3.), (7., 1.)] {
                    line(&[(x, y), (x, 3.)]);
                }
            }
            Command(Inspector) => {
                rect(-7., -6., 14., 12.);
                line(&[(1., -6.), (1., 6.)]);
                for y in [-2., 1.] {
                    line(&[(3., y), (5., y)]);
                }
            }
            Command(Rectangle) => {
                rect(-7., -6., 14., 12.);
                line(&[(-2., -6.), (-2., 6.)]);
                line(&[(2., -6.), (2., 6.)]);
            }
            Command(Cut) => {
                ring(-4., -4.5, 2.4);
                ring(-4., 4.5, 2.4);
                line(&[(-2.2, -2.8), (7., 6.)]);
                line(&[(-2.2, 2.8), (7., -6.)]);
            }
            Command(Copy | CopyAs | CopyFormat(_)) => {
                rect(-2., -2., 9., 9.);
                line(&[(-4., 3.), (-6., 3.), (-6., -7.), (3., -7.), (3., -4.)]);
            }
            Command(Paste | PasteText | PasteAs | Transfer) => {
                line(&[
                    (-3., -5.),
                    (-6., -5.),
                    (-6., 7.),
                    (6., 7.),
                    (6., -5.),
                    (3., -5.),
                ]);
                rect(-2.5, -7., 5., 4.);
                line(&[(-3., 0.), (3., 0.)]);
                line(&[(-3., 3.), (1., 3.)]);
            }
            Command(Properties) => {
                ring(0., 0., 7.);
                dot(0., -3.);
                line(&[(0., 0.), (0., 4.)]);
            }
            Command(FollowFile) => {
                line(&[
                    (-8., 1.),
                    (-5., 1.),
                    (-2., -6.),
                    (1., 6.),
                    (4., -1.),
                    (5., 1.),
                    (8., 1.),
                ]);
            }
            Command(Reload) => {
                let points = (0..=22)
                    .map(|i| c + Vec2::angled(-0.25 + i as f32 * 0.235) * s * 6.)
                    .collect();
                p.add(Shape::line(points, pen));
                line(&[(-0.8, -7.5), (2.4, -5.5), (-0.5, -2.5)]);
            }
            Command(Insert | RangeTask(crate::range_edit::Task::Insert)) => {
                line(&[(-7., -4.), (-7., 5.), (7., 5.), (7., -4.)]);
                line(&[(0., -7.), (0., 2.)]);
                line(&[(-3., -1.), (0., 2.), (3., -1.)]);
            }
            Command(Close | Clear | CloseOthers | CloseAll) => {
                line(&[(-5., -5.), (5., 5.)]);
                line(&[(5., -5.), (-5., 5.)]);
                if self == Command(Clear) {
                    ring(0., 0., 8.);
                }
            }
            Command(All) => {
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        line(&[(3. * x, 7. * y), (7. * x, 7. * y), (7. * x, 3. * y)]);
                    }
                }
                rect(-3., -3., 6., 6.);
            }
            Command(Reverse) => {
                for d in [-1., 1.] {
                    line(&[(-6. * d, -3. * d), (6. * d, -3. * d), (3. * d, -6. * d)]);
                }
            }
            Command(Exit) => {
                line(&[(0., -6.), (-6., -6.), (-6., 6.), (0., 6.)]);
                line(&[(-2., 0.), (7., 0.)]);
                line(&[(3., -4.), (7., 0.), (3., 4.)]);
            }
            Grid => {
                rect(-7., -6., 14., 12.);
                line(&[(-7., 0.), (7., 0.)]);
                for x in [-2.5, 2.5] {
                    line(&[(x, -6.), (x, 6.)]);
                }
            }
            Settings => {
                for (y, x) in [(-5., -2.), (0., 3.), (5., -3.)] {
                    line(&[(-7., y), (x - 2., y)]);
                    line(&[(x + 2., y), (7., y)]);
                    ring(x, y, 1.8);
                }
            }
            More => {
                for x in [-5., 0., 5.] {
                    dot(x, 0.);
                }
            }
            Grip => {
                for x in [-2., 2.] {
                    for y in [-5., 0., 5.] {
                        dot(x, y);
                    }
                }
            }
        }
    }

    pub fn button(
        self,
        ui: &mut Ui,
        label: &str,
        tip: &str,
        size: f32,
        enabled: bool,
        selected: bool,
    ) -> Response {
        let side = size + 12.;
        let w = side
            + if label.is_empty() {
                0.
            } else {
                ui.painter()
                    .layout_no_wrap(
                        label.to_owned(),
                        FontId::proportional(ui_size()),
                        colors().text,
                    )
                    .size()
                    .x
                    + 6.
            };
        let (r, response) = ui.allocate_exact_size(
            vec2(w, side),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let p = ui.painter();
        let hover = enabled && (response.hovered() || response.has_focus());
        if hover || selected {
            p.rect_filled(
                r,
                4.,
                if selected {
                    colors().selection
                } else {
                    colors().border
                },
            );
        }
        let color = if !enabled {
            colors().muted.gamma_multiply(0.6)
        } else if hover || selected {
            colors().accent
        } else {
            colors().text
        };
        self.draw(p, r.left_center() + vec2(side / 2., 0.), size, color);
        if !label.is_empty() {
            p.text(
                r.left_center() + vec2(side + 1., 0.),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(ui_size()),
                color,
            );
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, tip));
        response.on_hover_text(tip)
    }
}
