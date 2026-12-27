use super::*;

fn button(
    ui: &mut Ui,
    tab: &Tab,
    keys: &Keys,
    action: &mut Option<Action>,
    a: Action,
    label: &str,
    hint: &str,
) {
    let tip = format!("{}\n{}", keys.hint(a), hint);
    if ui
        .add_enabled(toolbar::available(a, tab), Button::new(label))
        .on_hover_text(&tip)
        .on_disabled_hover_text(tip)
        .clicked()
    {
        *action = Some(a);
    }
}

impl Guide {
    pub fn mode(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.progress.simple, tr("Mode simplifié"))
            .on_hover_text(tr("Afficher les commandes essentielles avec leur nom. Les menus et vos réglages restent accessibles."));
    }
    pub fn toolbar(&mut self, ui: &mut Ui, tab: &Tab, keys: &Keys, action: &mut Option<Action>) {
        use Action::*;
        Panel::top("simple-toolbar")
            .frame(strip(colors().panel))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut tool = |a, label: &'static str, hint| {
                        button(
                            ui,
                            tab,
                            keys,
                            action,
                            a,
                            crate::interface::command(label),
                            hint,
                        )
                    };
                    tool(
                        New,
                        "Nouveau",
                        tr("Créez un document vide dans un nouvel onglet."),
                    );
                    tool(
                        Open,
                        "Ouvrir",
                        tr("Ouvrez un fichier sans modifier les autres onglets."),
                    );
                    tool(Save, "Enregistrer", tr("Enregistrez le document actif."));
                    tool(
                        Undo,
                        "Annuler",
                        tr("Annulez la dernière modification du document actif."),
                    );
                    tool(
                        Redo,
                        "Rétablir",
                        tr("Rétablissez la dernière modification annulée."),
                    );
                    tool(Find, "Rechercher", Feature::Find.hint());
                    tool(
                        TextView,
                        if tab.text.visible {
                            "Vue hexadécimale"
                        } else {
                            "Vue texte"
                        },
                        Feature::Text.hint(),
                    );
                    tool(DecodeSelection, "Sélection décodée", Feature::Decode.hint());
                    tool(
                        Palette,
                        "Palette de commandes",
                        tr("Retrouvez une commande par son nom."),
                    );
                    if ui
                        .link(tr("Barre complète"))
                        .on_hover_text(tr("Retrouver votre barre d’outils personnalisée."))
                        .clicked()
                    {
                        self.progress.simple = false;
                    }
                });
            });
    }
    pub(super) fn chooser(&mut self, ui: &mut Ui, tab: &Tab, keys: &Keys) -> Option<(Topic, bool)> {
        let mut start = None;
        let usable = !tab.doc.is_empty() && !tab.doc.snapshot().has_gaps();
        self.use_current &= usable;
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Prise en main"));
            ui.separator();
            self.mode(ui);
            ui.separator();
            if ui.button(tr("Fermer")).clicked() {
                self.dismiss();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.use_current,
                false,
                tr("Exemple capteurs.cpp · lecture seule"),
            );
            ui.add_enabled_ui(usable, |ui| {
                ui.selectable_value(&mut self.use_current, true, tr("Document actif"));
            })
            .response
            .on_disabled_hover_text(tr(
                "Ouvrez un document non vide et continu pour l’utiliser ici.",
            ));
            ui.separator();
            for (topic, name) in [
                (Topic::Text, "Lire du code C++"),
                (Topic::Windows, "Utiliser plusieurs écrans"),
            ] {
                if ui.button(tr(name)).clicked() {
                    start = Some((topic, usable && self.use_current));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(small(format!(
                "{}  {}/{}",
                tr("Fonctions découvertes"),
                self.progress.discovered.len(),
                Feature::ALL.len()
            )));
            for f in Feature::ALL {
                let seen = self.progress.discovered.contains(&f);
                let label = if seen {
                    format!("✓ {}", f.label())
                } else {
                    f.label().to_owned()
                };
                let hint = f.action().map_or_else(
                    || f.hint().to_string(),
                    |a| format!("{}\n{}", keys.hint(a), f.hint()),
                );
                ui.label(small(label).color(if seen { colors().value } else { colors().muted }))
                    .on_hover_text(hint);
            }
            if !self.progress.discovered.is_empty()
                && ui
                    .small_button(tr("Effacer le suivi"))
                    .on_hover_text(tr(
                        "Efface seulement les coches de découverte de ce profil.",
                    ))
                    .clicked()
            {
                self.progress.discovered.clear();
            }
        });
        start
    }

    pub(super) fn lesson(
        &mut self,
        ui: &mut Ui,
        tab: &Tab,
        home: bool,
        keys: &Keys,
        action: &mut Option<Action>,
    ) {
        let tour = self.tour.as_ref().unwrap();
        let topic = tour.topic;
        let step = tour.step;
        let paused = home || tour.target != tab.id;
        let native = !ui.ctx().embed_viewports();
        let (index, label, command) = match step {
            Step::Text => (
                1,
                "Affichez les octets en texte. Pour un fichier .cpp, vérifiez le langage C / C++ dans la barre d’état.",
                Some(Action::TextView),
            ),
            Step::Select if topic == Topic::Text => (
                2,
                "Sélectionnez le texte pour retrouver les mêmes octets dans la grille.",
                Some(Action::All),
            ),
            Step::Select => (
                1,
                "Sélectionnez les octets à lire dans la fenêtre secondaire.",
                Some(Action::All),
            ),
            Step::Hex => (
                3,
                "Revenez à la grille. La sélection couvre les mêmes octets.",
                Some(Action::TextView),
            ),
            Step::Decode => (
                2,
                "Ouvrez Sélection décodée. Elle suivra les changements de sélection.",
                Some(Action::DecodeSelection),
            ),
            Step::Detach if native => (
                3,
                "Dans Sélection décodée, cliquez sur Détacher si la fenêtre est intégrée.",
                None,
            ),
            Step::Detach => (
                3,
                "Ce bureau intègre les fenêtres secondaires. Le déplacement sur un autre écran est indisponible.",
                None,
            ),
            Step::Move => (
                3,
                "Faites glisser la fenêtre Sélection décodée par sa barre de titre vers un autre écran, puis confirmez ici.",
                None,
            ),
            Step::Done => (
                3,
                "Visite terminée. Vous pouvez changer de vue sans convertir le fichier.",
                None,
            ),
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr(match topic {
                Topic::Text => "Lire du code C++",
                Topic::Windows => "Utiliser plusieurs écrans",
            }));
            ui.label(mono(format!("{index} / 3"), colors().accent));
            if paused {
                ui.label(tr(
                    "Visite en pause. Revenez à l’onglet de départ pour continuer.",
                ));
            } else {
                ui.label(tr(label));
                if let Some(a) = command {
                    let hint = keys.hint(a);
                    button(ui, tab, keys, action, a, &hint, tr(label));
                }
            }
            if matches!(step, Step::Done | Step::Move)
                && !paused
                && ui.button(tr("Terminer")).clicked()
            {
                self.dismiss();
            }
            if ui.link(tr("Toutes les visites")).clicked() {
                self.open();
            }
            if step != Step::Done
                && ui
                    .button(tr("Annuler la visite"))
                    .on_hover_text(tr("Échap arrête le guide et laisse vos onglets ouverts."))
                    .clicked()
            {
                self.dismiss();
            }
        });
    }
}
