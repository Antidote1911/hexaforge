//! Independent scratch tools. They can sample the active document, never modify it.
mod ascii;
mod colors;
mod division;
mod euclid;
mod float;
pub(crate) mod insert;
mod permissions;
mod replace;
mod swap;
pub(crate) mod symbols;

use crate::{Tab, interface::tr, secondary, theme::*};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Permissions,
    Float,
    Swap,
    Ascii,
    Color,
    Regex,
    Symbol,
    Euclid,
    Division,
}

use Kind::*;

impl Kind {
    pub(crate) const ALL: [Kind; 9] = [
        Permissions,
        Float,
        Swap,
        Ascii,
        Color,
        Regex,
        Symbol,
        Euclid,
        Division,
    ];
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Permissions => "Droits UNIX",
            Float => "Flottants IEEE 754",
            Swap => "Permutation d’octets",
            Ascii => "Table ASCII",
            Color => "Sélecteur de couleur",
            Regex => "Test de remplacement regex",
            Symbol => "Décoder un symbole",
            Euclid => "PGCD, PPCM et Bézout",
            Division => "Division par multiplication",
        }
    }
}

#[derive(Default)]
pub(crate) struct Tools {
    permissions: Tool<permissions::Mode>,
    float: Tool<float::Float>,
    swap: Tool<swap::Bytes>,
    ascii: Tool<ascii::AsciiTable>,
    color: Tool<colors::Picker>,
    regex: Tool<replace::Tester>,
    symbol: Tool<symbols::Decoder>,
    euclid: Tool<euclid::Euclid>,
    division: Tool<division::Decoder>,
    insertion: insert::Options,
}

#[derive(Default)]
struct Tool<T> {
    open: bool,
    state: T,
}

impl Tools {
    pub fn toggle(&mut self, kind: Kind) {
        let open = match kind {
            Permissions => &mut self.permissions.open,
            Float => &mut self.float.open,
            Swap => &mut self.swap.open,
            Ascii => &mut self.ascii.open,
            Color => &mut self.color.open,
            Regex => &mut self.regex.open,
            Symbol => &mut self.symbol.open,
            Euclid => &mut self.euclid.open,
            Division => &mut self.division.open,
        };
        *open = !*open;
    }
    pub fn show(&mut self, ctx: &Context, tab: &Tab, enabled: bool) {
        self.euclid
            .show(ctx, Euclid, 520., enabled, |state, ui| state.edit(ui));
        self.division
            .show(ctx, Division, 525., enabled, |state, ui| state.edit(ui));
        self.permissions
            .show(ctx, Permissions, 450., enabled, |state, ui| state.edit(ui));
        self.float
            .show(ctx, Float, 512., enabled, |state, ui| state.edit(ui, tab));
        self.ascii
            .show(ctx, Ascii, 640., enabled, |state, ui| state.edit(ui, tab));
        self.color
            .show(ctx, Color, 490., enabled, |state, ui| state.edit(ui, tab));
        self.symbol
            .show(ctx, Symbol, 540., enabled, |state, ui| state.edit(ui, tab));
        self.regex
            .show(ctx, Regex, 560., enabled, |state, ui| state.edit(ui, tab));
        self.swap
            .show(ctx, Swap, 490., enabled, |state, ui| state.edit(ui, tab));
    }
}

impl<T> Tool<T> {
    fn show(
        &mut self,
        ctx: &Context,
        kind: Kind,
        width: f32,
        enabled: bool,
        mut edit: impl FnMut(&mut T, &mut Ui),
    ) {
        secondary::tool(
            ctx,
            Id::unique(("converter", kind.title())),
            kind.title(),
            &mut self.open,
            enabled,
            |window| window.default_width(width).resizable(true),
            |ui| {
                ui.set_min_width(width - 24.);
                edit(&mut self.state, ui);
            },
        );
    }
}

fn copy(ui: &mut Ui, value: &str) {
    if ui.small_button(tr("Copier")).clicked() {
        ui.ctx().copy_text(value.to_owned());
    }
}

fn warning(ui: &mut Ui, message: &str) {
    ui.colored_label(colors().warning, tr(message));
}

fn sample(tab: &Tab, width: usize) -> Option<Vec<u8>> {
    let len = tab.doc.len();
    let pos = tab
        .cursor
        .selection(len)
        .map_or(tab.cursor.pos, |r| r.start);
    let bytes = tab.doc.snapshot().preview(pos, width as u64).ok()?;
    (bytes.len() == width).then_some(bytes)
}
