use crate::interface::tr;
use crate::{config, query, theme::*};
use eframe::egui::*;
use hexaforge_editor::text::Encoding;
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct List {
    favorites: Vec<String>,
    recent: Vec<String>,
    #[serde(skip)]
    error: String,
}
impl List {
    fn load() -> Self {
        config::path("encodings.json")
            .and_then(|path| config::load(&path))
            .unwrap_or_else(|e| Self {
                error: e.to_string(),
                ..Default::default()
            })
    }
    fn save(&mut self) -> io::Result<()> {
        self.error.clear();
        config::save(&config::path("encodings.json")?, self)
    }
    fn pin(&mut self, name: &str) {
        if let Some(i) = self.favorites.iter().position(|v| v == name) {
            self.favorites.remove(i);
        } else {
            self.favorites.push(name.into());
        }
    }
    fn choose(&mut self, name: &str) {
        self.recent.retain(|v| v != name);
        self.recent.insert(0, name.into());
        self.recent.truncate(5);
    }
    fn entries(&self, choices: &[Encoding], filter: &str) -> Vec<(&'static str, Encoding)> {
        let mut items = Vec::new();
        let needle = filter.trim().to_lowercase();
        let mut add = |group, e: Encoding| {
            if !items.iter().any(|&(_, v)| v == e)
                && (e.name().to_lowercase().contains(&needle)
                    || tr(e.name()).to_lowercase().contains(&needle))
            {
                items.push((group, e));
            }
        };
        for (group, names) in [(tr("FAVORIS"), &self.favorites), ("RÉCENTS", &self.recent)] {
            for name in names {
                if let Some(&v) = choices.iter().find(|e| e.name() == name) {
                    add(group, v)
                }
            }
        }
        for &v in choices {
            add(tr("ENCODAGES"), v);
        }
        items
    }
}
fn favorite(ui: &mut Ui, active: bool) -> bool {
    let (area, r) = ui.allocate_exact_size(vec2(21., 21.), Sense::click());
    let tint = if active {
        colors().warning
    } else if r.hovered() {
        colors().accent
    } else {
        colors().muted
    };
    let pts = (0..10)
        .map(|i| {
            let angle = (i as f32 - 2.5) * std::f32::consts::PI / 5.;
            area.center() + Vec2::angled(angle) * if i % 2 == 0 { 8. } else { 3.9 }
        })
        .collect();
    ui.painter().add(Shape::closed_line(
        pts,
        (if active { 2.1 } else { 1.1 }, tint),
    ));
    r.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if active {
            "Retirer des favoris"
        } else {
            "Ajouter aux favoris"
        })
        .clicked()
}
pub(crate) fn invalidate(ctx: &Context) {
    ctx.data_mut(|data| data.remove::<List>(Id::unique("encoding-list")));
}

pub fn menu(ui: &mut Ui, selected: Option<Encoding>, choices: &[Encoding]) -> Option<Encoding> {
    let id = Id::unique("encoding-list");
    let filter_id = ui.make_persistent_id("filter");
    let mut list = ui
        .data(|d| d.get_temp::<List>(id))
        .unwrap_or_else(List::load);
    let mut filter = ui
        .data(|d| d.get_temp::<String>(filter_id))
        .unwrap_or_default();
    ui.set_min_width(268.);
    ui.set_min_height(172.);
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut filter)
                .desired_width(218.)
                .hint_text(tr("Filtrer les encodages…"))
                .char_limit(64),
        );
        if ui
            .small_button("×")
            .on_hover_text(tr("Effacer le filtre"))
            .clicked()
        {
            filter.clear()
        }
    });
    let mut changed = false;
    let mut selected_now = None;
    let entries = list.entries(choices, &filter);
    if entries.is_empty() {
        ui.label(small(tr("Aucun encodage correspondant")));
    }
    ScrollArea::vertical()
        .id_salt(("pages", &filter))
        .max_height(280.)
        .show(ui, |ui| {
            let mut previous = "";
            for (group, e) in entries {
                if group != previous {
                    if !previous.is_empty() {
                        ui.separator();
                    }
                    ui.label(small(group));
                    previous = group;
                }
                ui.push_id(e.name(), |ui| {
                    ui.horizontal(|ui| {
                        if favorite(ui, list.favorites.iter().any(|v| v == e.name())) {
                            list.pin(e.name());
                            changed = true;
                        }
                        if ui
                            .selectable_label(selected == Some(e), tr(e.name()))
                            .clicked()
                        {
                            selected_now = Some(e);
                            list.choose(e.name());
                            changed = true;
                            ui.close();
                        }
                    });
                });
            }
        });
    if selected_now.is_some() {
        filter.clear();
    }
    if changed && let Err(e) = list.save() {
        list.error = e.to_string()
    }
    if !list.error.is_empty() {
        ui.colored_label(colors().warning, &list.error);
    }
    ui.data_mut(|d| {
        d.insert_temp(filter_id, filter);
        d.insert_temp(id, list);
    });
    selected_now
}
pub fn chooser(id: &str, width: f32, label: &str) -> ComboBox<'static> {
    ComboBox::from_id_salt(id)
        .width(width)
        .height(380.)
        .truncate()
        .selected_text(label.to_owned())
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
}
pub fn select(ui: &mut Ui, id: &str, width: f32, value: &mut Encoding) {
    chooser(id, width, tr(value.name()))
        .show_ui(ui, |ui| {
            if let Some(e) = menu(ui, Some(*value), &Encoding::ALL) {
                *value = e;
            }
        })
        .response
        .on_hover_text(tr(value.name()));
}
pub fn search(ui: &mut Ui, id: &str, width: f32, value: &mut query::Encoding) {
    chooser(id, width, value.label())
        .show_ui(ui, |ui| {
            let choices = query::Encoding::ALL.map(query::Encoding::text);
            if let Some(e) = menu(ui, Some(value.text()), &choices)
                && let Some(v) = query::Encoding::ALL.into_iter().find(|v| v.text() == e)
            {
                *value = v;
            }
        })
        .response
        .on_hover_text(value.label());
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn favorites_keep_their_rank_without_duplicates_after_restart() {
        let mut list = List::default();
        for e in Encoding::ALL {
            list.choose(e.name())
        }
        list.pin("UTF-8");
        list.choose("UTF-8");
        let s = serde_json::to_string(&list).unwrap();
        let mut list: List = serde_json::from_str(&s).unwrap();
        let v = list.entries(&Encoding::ALL, "");
        assert_eq!(v.len(), Encoding::ALL.len());
        assert_eq!(list.recent.len(), 5);
        assert_eq!(v[0], ("FAVORIS", Encoding::Utf8));
        list.pin("UTF-8");
        assert_eq!(
            list.entries(&Encoding::ALL, "utf-8"),
            [("RÉCENTS", Encoding::Utf8)]
        );
        assert_eq!(list.entries(&Encoding::ALL, "japonais").len(), 2);
    }
}
