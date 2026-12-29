use crate::interface::say;
use crate::interface::tr;
mod service;
use crate::{Action, App, toolbar};
use eframe::egui::{Context, ViewportCommand};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::mpsc::{self, Receiver, SyncSender};

const GROUPS: &[(&str, &[&str])] = &[
    (
        "Fichier",
        &[
            "new",
            "open",
            "save",
            "save_as",
            "save-all",
            "save-copy",
            "properties",
            "close",
        ],
    ),
    (
        "Édition",
        &[
            "undo",
            "redo",
            "cut",
            "copy",
            "paste",
            "select_all",
            "insert",
            "rectangle",
            "history",
        ],
    ),
    (
        "Recherche",
        &[
            "find", "replace", "prev", "next", "goto", "back", "forward", "strings",
        ],
    ),
    (
        "Signets",
        &[
            "bookmarks",
            "add-bookmark",
            "prev-bookmark",
            "next-bookmark",
        ],
    ),
    (
        "Affichage",
        &[
            "text-view",
            "inspector",
            "structure",
            "mini-map",
            "color-rules",
            "appearance",
            "workspaces",
            "fullscreen",
        ],
    ),
    (
        "Outils",
        &[
            "palette",
            "comparison",
            "relocate",
            "identify",
            "analysis",
            "checksums",
            "models",
            "calculate",
            "settings",
        ],
    ),
    ("Projet", &["projects", "open-project", "new-project"]),
    (
        "Fenêtre",
        &[
            "window-settings",
            "duplicate-view",
            "split-right",
            "split-below",
            "sync-views",
            "detach-view",
            "merge-views",
            "previous-view",
            "next-view",
        ],
    ),
    ("Aide", &["home", "manual"]),
];
#[derive(Clone, Debug)]
struct Entry {
    parent: i32,
    label: &'static str,
    command: Option<Action>,
}
fn entries() -> Vec<Entry> {
    let mut list = vec![Entry {
        parent: -1,
        label: "",
        command: None,
    }];
    for &(label, items) in GROUPS {
        let parent = list.len() as i32;
        list.push(Entry {
            parent: 0,
            label: tr(label),
            command: None,
        });
        for id in items {
            if let Some((_, label, _, command)) = toolbar::commands().find(|t| t.0 == *id) {
                list.push(Entry {
                    parent,
                    label: crate::interface::command(label),
                    command: Some(command),
                });
            }
        }
    }
    list
}
enum Message {
    Action(Action),
    Error(String),
}
struct Link {
    refresh: SyncSender<Vec<bool>>,
    events: Receiver<Message>,
    enabled: Vec<bool>,
    rows: Vec<Entry>,
}
#[derive(Default)]
pub struct Desktop {
    window: Option<u32>,
    link: Option<Link>,
    requested: bool,
    language: crate::interface::Language,
}
impl Desktop {
    pub fn init(&mut self, cc: &eframe::CreationContext<'_>) -> &'static str {
        let (window, backend) = match cc.window_handle().map(|w| w.as_raw()) {
            Ok(RawWindowHandle::Xlib(h)) => (u32::try_from(h.window).ok(), "X11"),
            Ok(RawWindowHandle::Xcb(h)) => (Some(h.window.get()), "X11"),
            Ok(RawWindowHandle::Wayland(_)) => (None, "Wayland"),
            _ => (None, "Système de fenêtres inconnu"),
        };
        self.window = window;
        backend
    }
    fn start(&mut self, ctx: &Context) -> Result<(), String> {
        let window = self.window.ok_or("AppMenu demande une fenêtre X11")?;
        let (refresh, updates) = mpsc::sync_channel(1);
        let (send, events) = mpsc::sync_channel(16);
        let rows = entries();
        let data = rows.clone();
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("appmenu".into())
            .spawn(move || {
                if let Err(e) = service::serve(window, data, updates, send.clone(), ctx.clone()) {
                    let _ =
                        send.try_send(Message::Error(say!("Menu du bureau indisponible — {e}" => "Desktop menu unavailable — {e}")));
                    ctx.request_repaint();
                }
            })
            .map_err(|e| e.to_string())?;
        self.link = Some(Link {
            refresh,
            events,
            rows,
            enabled: vec![],
        });
        Ok(())
    }
}
impl App {
    pub fn desktop_menu(&mut self, ctx: &Context) {
        let show = self.appearance.desktop_menu();
        if show != self.desktop.requested || self.desktop.language != self.views.language() {
            self.desktop.language = self.views.language();
            self.desktop.requested = show;
            self.desktop.link = None;
            if show && let Err(e) = self.desktop.start(ctx) {
                self.message = e;
            }
        }
        let blocked = self.input_blocked();
        let Some(link) = &mut self.desktop.link else {
            return;
        };
        let tab = &self.tabs[self.active];
        let enabled: Vec<_> = link
            .rows
            .iter()
            .map(|e| {
                e.command
                    .is_none_or(|a| !blocked && toolbar::available(a, tab))
            })
            .collect();
        if enabled != link.enabled {
            match link.refresh.try_send(enabled.clone()) {
                Ok(()) => link.enabled = enabled,
                Err(mpsc::TrySendError::Full(_)) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(80))
                }
                Err(mpsc::TrySendError::Disconnected(_)) => {}
            }
        }
        match link.events.try_recv() {
            Ok(Message::Action(action)) if !blocked && toolbar::available(action, tab) => {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                self.run(action, ctx);
            }
            Ok(Message::Error(reason)) => {
                self.message = reason;
                self.desktop.link = None;
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_items_share_stable_commands_and_no_filenames() {
        let list = entries();
        assert_eq!(
            list.len(),
            1 + GROUPS.iter().map(|g| 1 + g.1.len()).sum::<usize>()
        );
        for (i, e) in list.iter().enumerate().skip(1) {
            assert!(e.parent >= 0 && e.parent < i as i32);
            assert!(!e.label.is_empty());
            assert!(list[e.parent as usize].command.is_none());
        }
    }
}
