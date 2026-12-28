//! Local smoke test for the installed binary. The egui renderer below records
//! requested viewports. Actual compositor behaviour is tested separately.
use crate::App;
use eframe::egui::*;
use hexaforge_core::{Access, Document};
use std::{
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

fn frame(app: &mut App, ctx: &Context, hotkey: Option<(Key, bool)>) {
    let events = hotkey
        .into_iter()
        .map(|(key, shift)| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                ctrl: true,
                command: true,
                shift,
                ..Modifiers::NONE
            },
        })
        .collect();
    let input = RawInput {
        events,
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1230., 750.))),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
}

pub(super) fn run(out: &mut dyn Write) -> io::Result<()> {
    let profile = tempfile::tempdir()?;
    crate::config::portable::enable_in(profile.path())?;
    let ctx = Context::default();
    let opened = Arc::new(AtomicBool::new(false));
    let seen = opened.clone();
    ctx.set_embed_viewports(false);
    Context::set_immediate_viewport_renderer(move |ctx, viewport| {
        let id = viewport.ids.this;
        let size = viewport.builder.inner_size.unwrap_or(vec2(500., 350.));
        if id != ViewportId::ROOT
            && viewport.builder.decorations == Some(true)
            && viewport.builder.title.as_deref()
                == Some(
                    format!("{} — HexaForge", crate::interface::tr("Sélection décodée")).as_str(),
                )
            && size.x > 0.
            && size.y > 0.
        {
            seen.store(true, Ordering::Relaxed);
        }
        let mut input = RawInput {
            viewport_id: id,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        input.viewports.entry(id).or_default().parent = Some(viewport.ids.parent);
        ctx.run_ui(input, viewport.viewport_ui_cb)
            .textures_delta
            .clear();
    });
    let mut app = App::new(&ctx);
    let bytes = include_bytes!("../../../../examples/formatting/capteurs.cpp");
    app.tabs[0].doc = Document::from_bytes(bytes.to_vec(), Access::ReadOnly);
    frame(&mut app, &ctx, None);
    frame(&mut app, &ctx, Some((Key::E, false)));
    if !app.tabs[0].text.visible {
        return Err(io::Error::other("Ctrl+E · vue texte inaccessible"));
    }
    // Keep the text view open until the bundled C++ worker has returned its result.
    let start = Instant::now();
    while !app.tabs[0].code_tools() {
        if start.elapsed() >= Duration::from_secs(10) {
            return Err(io::Error::other("Analyse Tree-sitter C++ indisponible"));
        }
        std::thread::sleep(Duration::from_millis(10));
        frame(&mut app, &ctx, None);
    }
    frame(&mut app, &ctx, Some((Key::A, false)));
    frame(&mut app, &ctx, Some((Key::E, false)));
    let tab = &app.tabs[0];
    let len = bytes.len() as u64;
    if tab.text.visible || tab.cursor.selection(len) != Some(0..len) || tab.doc.dirty() {
        return Err(io::Error::other(
            "Sélection non conservée au retour dans la grille",
        ));
    }
    writeln!(
        out,
        "OK · Ctrl+E · Tree-sitter C++ · Ctrl+A · Ctrl+E · {len} octets"
    )?;
    frame(&mut app, &ctx, Some((Key::T, true)));
    frame(&mut app, &ctx, None);
    if !app.decoded.detached(&ctx) || !opened.load(Ordering::Relaxed) {
        return Err(io::Error::other(
            "Ctrl+Maj+T · fenêtre indépendante absente",
        ));
    }
    writeln!(
        out,
        "OK · Ctrl+Maj+T · Sélection décodée · fenêtre egui indépendante"
    )?;
    frame(&mut app, &ctx, Some((Key::T, true)));
    if app.decoded.visible
        || app.tabs.len() != 1
        || app.tabs[0].doc.snapshot().slice(0..len)? != bytes
    {
        return Err(io::Error::other(
            "Fermeture de la fenêtre secondaire incorrecte",
        ));
    }
    writeln!(out, "OK · fermeture locale · document intact")
}
