use super::super::{
    Editor,
    data::{Key, Kind, Sheet},
};
use super::{Config, Mode};
use crate::{interface::tr, theme::colors, transfer::format::Format};
use eframe::egui::{ComboBox, TextEdit, Ui};
use std::{collections::BTreeMap, sync::Arc};
use zeroize::{Zeroize, Zeroizing};

pub(in crate::graph) type Keys = Arc<BTreeMap<Key, Arc<Zeroizing<Vec<u8>>>>>;

#[derive(Default)]
pub(in crate::graph) struct Session {
    pub(in crate::graph) keys: Keys,
    draft: Zeroizing<String>,
}
impl Session {
    pub(in crate::graph) fn clear_draft(&mut self) {
        self.draft.zeroize();
    }

    pub(in crate::graph) fn retain(&mut self, old: &Sheet, next: &Sheet) {
        if self.keys.is_empty() {
            return;
        }
        Arc::make_mut(&mut self.keys).retain(|k,_| {
            matches!((old.nodes.get(k),next.nodes.get(k)),(Some(a),Some(b)) if a.kind==Kind::Aes && b.kind==Kind::Aes && a.text==b.text)
        });
    }

    fn set(&mut self, key: Key, config: Config) -> Result<(), &'static str> {
        let invalid = tr("Clé hexadécimale de la longueur choisie attendue.");
        let value = Zeroizing::new(Format::Hex.decode(&self.draft).map_err(|_| invalid)?);
        if value.len() != config.bits / 8 {
            return Err(invalid);
        }
        Arc::make_mut(&mut self.keys).insert(key, Arc::new(value));
        self.clear_draft();
        Ok(())
    }
}

impl Editor {
    pub(in crate::graph) fn aes_settings(&mut self, ui: &mut Ui, k: Key) {
        let Some(initial) = Config::read(&self.sheet.nodes[&k].text) else {
            return;
        };
        let mut cfg = initial;
        ComboBox::from_id_salt(("aes-mode", k))
            .width(90.)
            .selected_text(cfg.mode.name())
            .show_ui(ui, |ui| {
                for m in Mode::ALL {
                    ui.selectable_value(&mut cfg.mode, m, m.name());
                }
            });
        ComboBox::from_id_salt(("aes-key-size", k))
            .width(84.)
            .selected_text(format!("{} bits", cfg.bits))
            .show_ui(ui, |ui| {
                for bits in Config::BITS {
                    ui.selectable_value(&mut cfg.bits, bits, format!("{bits} bits"));
                }
            });
        if cfg != initial {
            self.secrets.clear_draft();
            let old = self.sheet.clone();
            self.sheet.nodes.get_mut(&k).unwrap().text = cfg.label();
            self.commit(old);
            self.status.clear();
        }
        let hint = match cfg.mode {
            Mode::Ecb => tr("Blocs de 16 octets, sans IV ni authentification."),
            Mode::Cbc => tr("IV de 16 octets et blocs entiers, sans authentification."),
            Mode::Gcm => tr("IV de 12 ou 16 octets, étiquette de 16 octets. AAD facultatives."),
            Mode::Ccm => tr("Nonce de 7 à 13 octets, étiquette de 16 octets. AAD facultatives."),
            _ => tr("IV de 16 octets, sans authentification."),
        };
        if self.secrets.keys.contains_key(&k) {
            ui.colored_label(colors().value, tr("Clé fournie"));
            if ui.button(tr("Oublier la clé")).clicked() {
                Arc::make_mut(&mut self.secrets.keys).remove(&k);
                self.run.invalidate();
                self.status.clear();
            }
        } else {
            let mut field = TextEdit::singleline(&mut *self.secrets.draft)
                .id_salt(("aes-session-key", k))
                .password(true)
                .desired_width(216.)
                .char_limit(95)
                .hint_text(format!(
                    "{} · {} {}",
                    tr("Clé"),
                    cfg.bits / 4,
                    tr("chiffres hex.")
                ))
                .show(ui);
            // A masked edit still records undo snapshots unless explicitly cleared.
            field.state.clear_undoer();
            field.state.store(ui.ctx(), field.response.id);
            if ui.button(tr("Utiliser la clé")).clicked()
                || (field.response.lost_focus()
                    && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter)))
            {
                match self.secrets.set(k, cfg) {
                    Ok(()) => {
                        self.run.invalidate();
                        self.status.clear();
                    }
                    Err(e) => self.status = e.to_owned(),
                }
            }
        }
        ui.label(hint).on_hover_text(tr(
            "Clé réservée à ce nœud, oubliée à la fermeture du graphe.",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{Item, Kind};
    #[test]
    fn undo_import_reuse_and_close_cannot_restore_an_old_key() {
        let mut editor = Editor {
            open: true,
            ..Default::default()
        };
        editor.add(Kind::Aes);
        let prepare = |editor: &mut Editor| {
            let config = Config::read(&editor.sheet.nodes[&1].text).unwrap();
            editor.secrets.draft.push_str("00");
            assert!(editor.secrets.set(1, config).is_err());
            editor.secrets.draft.push_str(&"12".repeat(31));
            editor.secrets.set(1, config).unwrap();
            assert!(editor.secrets.draft.is_empty());
        };
        prepare(&mut editor);
        editor.select(Some(Item::Node(1)));
        editor.delete();
        assert!(editor.secrets.keys.is_empty());
        editor.history(false);
        assert!(editor.secrets.keys.is_empty());
        prepare(&mut editor);
        editor.example(editor.sheet.clone());
        assert!(editor.secrets.keys.is_empty());
        prepare(&mut editor);
        editor.toggle();
        assert!(editor.secrets.keys.is_empty());
    }
}
