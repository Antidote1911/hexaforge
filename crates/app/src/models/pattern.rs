use super::*;
use crate::interface::say;
use crate::interface::tr;
use language::{EnvValue, Environment};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Integer,
    Float,
    Text,
    Boolean,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Integer => "Entier",
            Self::Float => tr("Réel"),
            Self::Text => "Texte",
            Self::Boolean => "Booléen",
        }
    }
}

struct Row {
    name: String,
    kind: Kind,
    text: String,
    flag: bool,
}

impl Row {
    fn new(name: String, value: &EnvValue) -> Self {
        let kind = match value {
            EnvValue::Integer(_) | EnvValue::Unsigned(_) => Kind::Integer,
            EnvValue::Float(_) => Kind::Float,
            EnvValue::Text(_) | EnvValue::Bytes(_) => Kind::Text,
            EnvValue::Boolean(_) => Kind::Boolean,
        };
        Self {
            name,
            kind,
            text: value.to_string(),
            flag: matches!(value, EnvValue::Boolean(true)),
        }
    }

    fn value(&self) -> Result<EnvValue, &'static str> {
        let v = match self.kind {
            Kind::Integer => self
                .text
                .trim()
                .parse()
                .map(EnvValue::Integer)
                .or_else(|_| self.text.trim().parse().map(EnvValue::Unsigned))
                .map_err(|_| tr("Entier décimal attendu"))?,
            Kind::Float => EnvValue::Float(
                self.text
                    .trim()
                    .replace(',', ".")
                    .parse()
                    .map_err(|_| tr("Nombre réel attendu"))?,
            ),
            Kind::Text => EnvValue::Text(self.text.clone()),
            Kind::Boolean => EnvValue::Boolean(self.flag),
        };
        v.validate(self.name.trim())?;
        Ok(v)
    }
}

pub(super) struct Draft {
    source: TabId,
    inputs: bool,
    rows: Vec<Row>,
}

impl Draft {
    pub(super) fn new(tab: &Tab, inputs: bool) -> Self {
        let variables = if inputs {
            &tab.model_inputs
        } else {
            &tab.model_environment
        };
        let mut rows: Vec<_> = variables
            .iter()
            .map(|(key, value)| Row::new(key.clone(), value))
            .collect();
        if rows.is_empty() {
            rows.push(Row::new(String::new(), &EnvValue::Integer(0)));
        }
        Self {
            source: tab.id,
            inputs,
            rows,
        }
    }

    fn values(&self) -> Result<Environment, String> {
        let mut environment = Environment::new();
        for (i, row) in self.rows.iter().enumerate() {
            if row.name.trim().is_empty() && row.kind == Kind::Integer && row.text == "0" {
                continue;
            }
            let name = row.name.trim().to_owned();
            if self.inputs && !matches!(row.kind, Kind::Integer | Kind::Boolean) {
                return Err(say!(
                    "Ligne {} · Entrée entière ou booléenne attendue" => "Line {} · Expected an integer or Boolean input",
                    i + 1
                ));
            }
            let value = row
                .value()
                .map_err(|message| say!("Ligne {} · {message}" => "Line {} · {message}", i + 1))?;
            if environment.insert(name.clone(), value).is_some() {
                return Err(say!("Nom en double · {name}" => "Duplicate name · {name}"));
            }
        }
        Ok(environment)
    }

    fn table(&mut self, ui: &mut Ui) {
        let mut remove = None;
        ScrollArea::vertical()
            .max_height(240.)
            .min_scrolled_height(132.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Grid::new("environment-entries")
                    .striped(true)
                    .spacing([12., 8.])
                    .show(ui, |ui| {
                        ui.label(small(tr("NOM")));
                        ui.label(small("TYPE"));
                        ui.label(small(tr("VALEUR")));
                        ui.end_row();
                        for (i, row) in self.rows.iter_mut().enumerate() {
                            ui.add(
                                TextEdit::singleline(&mut row.name)
                                    .char_limit(64)
                                    .min_size(vec2(176., 24.))
                                    .desired_width(176.)
                                    .hint_text(tr("Nom de variable")),
                            );
                            ComboBox::from_id_salt(("type", i))
                                .selected_text(row.kind.label())
                                .width(95.)
                                .show_ui(ui, |ui| {
                                    for &kind in if self.inputs {
                                        &[Kind::Integer, Kind::Boolean][..]
                                    } else {
                                        &[Kind::Integer, Kind::Float, Kind::Text, Kind::Boolean][..]
                                    } {
                                        if ui
                                            .selectable_value(&mut row.kind, kind, kind.label())
                                            .changed()
                                            && kind == Kind::Text
                                            && row.text == "0"
                                        {
                                            row.text.clear();
                                        }
                                    }
                                });
                            if row.kind == Kind::Boolean {
                                ui.checkbox(&mut row.flag, tr("Vrai"));
                            } else {
                                ui.add(
                                    TextEdit::singleline(&mut row.text)
                                        .min_size(vec2(230., 24.))
                                        .desired_width(230.)
                                        .char_limit(1024),
                                );
                            }
                            if ui
                                .small_button("×")
                                .on_hover_text(tr("Supprimer cette variable"))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(index) = remove {
            self.rows.remove(index);
        }
        if ui
            .add_enabled(
                self.rows.len() < EnvValue::MAX_ENTRIES,
                Button::new(tr("+ Ajouter une variable")),
            )
            .clicked()
        {
            self.rows
                .push(Row::new(String::new(), &EnvValue::Integer(0)));
        }
    }
}

impl Runner {
    pub(crate) fn editing_environment(&self) -> bool {
        self.environment.is_some()
    }
}

impl App {
    pub(crate) fn environment_modal(&mut self, ctx: &Context) {
        let Some(mut draft) = self.models.environment.take() else {
            return;
        };
        let Some(i) = find(&self.tabs, Some(draft.source)) else {
            return;
        };
        let tab = &mut self.tabs[i];
        let mut closed = false;
        let title = if draft.inputs {
            "Entrées du modèle"
        } else {
            tr("Environnement du modèle")
        };
        let response = crate::secondary::modal(
            ctx,
            Id::unique(("pattern-environment", draft.inputs)),
            title,
            |ui| {
                ui.set_width(602.);
                ui.heading(title);
                ui.label(say!(
                    "{}  ·  Valeurs conservées jusqu’à la fermeture de l’onglet" => "{}  ·  Values kept until the tab is closed",
                    tab.title()
                ));
                if draft.inputs {
                    ui.label(small(tr("Pour « u32 nombre in = 8; », saisissez nombre. Supprimez la ligne pour reprendre la valeur par défaut.")));
                } else if tab.language == Some(Language::Template) {
                    ui.label(small(tr("Utilisez GetEnv(\"nom\") dans le modèle. SetEnv modifie seulement la copie de cette exécution.")));
                } else {
                    ui.label(small(tr("Utilisez builtin::std::env(\"nom\") dans le modèle. Seules les variables ci-dessous sont accessibles.")));
                }
                ui.separator();
                draft.table(ui);
                let values = draft.values();
                ui.separator();
                ui.horizontal(|ui| {
                    match &values {
                        Ok(vars) => ui.label(small(format!("{} / 64 variables", vars.len()))),
                        Err(message) => ui
                            .add_sized(
                                [360., 20.],
                                Label::new(RichText::new(message).color(colors().warning))
                                    .truncate(),
                            )
                            .on_hover_text(message),
                    };
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                values.is_ok(),
                                Button::new(tr("Appliquer")).fill(colors().selection),
                            )
                            .clicked()
                            && let Ok(environment) = values
                        {
                            if draft.inputs {
                                tab.model_inputs = environment.into();
                            } else {
                                tab.model_environment = environment.into();
                            }
                            closed = true;
                        }
                        closed |= ui.button(tr("Annuler")).clicked();
                    });
                });
            },
        );
        if !closed && !response.should_close() {
            self.models.environment = Some(draft);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};

    #[test]
    fn typed_edits_are_validated_before_the_tab_changes() {
        let tab = Tab::default();
        let mut draft = Draft::new(&tab, false);
        assert!(draft.values().unwrap().is_empty());
        draft.rows[0].name = "taille".into();
        draft.rows[0].text = "3".into();
        draft
            .rows
            .push(Row::new("taille ".into(), &EnvValue::Boolean(true)));
        assert!(draft.values().unwrap_err().contains("double"));
        draft.rows[1].name = "ok".into();
        draft
            .rows
            .push(Row::new("gain".into(), &EnvValue::Float(1.0)));
        draft.rows[2].text = "1,5".into();
        let values = draft.values().unwrap();
        assert_eq!(values["taille"], EnvValue::Integer(3));
        assert_eq!(values["ok"], EnvValue::Boolean(true));
        assert_eq!(values["gain"], EnvValue::Float(1.5));
        assert!(tab.model_environment.is_empty());
        draft.rows[2].text = "NaN".into();
        assert!(draft.values().is_err());
    }

    #[test]
    fn template_reads_the_source_tabs_environment_and_keeps_changes_local() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.tabs[0].doc = Document::from_bytes(vec![1], Access::Resizable);
        app.model_command(Command::New(Language::Template))?;
        let source = &mut app.tabs[1];
        source.doc = Document::from_bytes(
            include_bytes!("../../../../examples/models/station-env.bt").to_vec(),
            Access::Resizable,
        );
        source.model_environment =
            Environment::from([("station".into(), EnvValue::Text("Nice".into()))]).into();
        app.models.launch(&mut app.tabs, true)?;
        let start = Instant::now();
        while app.models.job.is_some() {
            app.models
                .poll(&mut app.tabs, &mut app.active, &mut app.inspector, &ctx);
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            app.models
                .console
                .iter()
                .any(|(s, err)| !err && s.contains("Station · Nice"))
        );
        assert_eq!(
            app.tabs[1].model_environment["station"],
            EnvValue::Text("Nice".into())
        );
        Ok(())
    }

    #[test]
    fn changing_only_the_inputs_invalidates_the_result_and_keeps_failed_output() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.tabs[0].doc = Document::from_bytes(vec![1, 2, 3, 4], Access::Resizable);
        app.model_command(Command::New(Language::Pattern))?;
        let source = &mut app.tabs[1];
        source.doc = Document::from_bytes(
            include_bytes!("../../../../examples/models/environnement.hexpat").to_vec(),
            Access::Resizable,
        );
        source.model_environment = Environment::from([
            ("lot".into(), EnvValue::Text("A".into())),
            ("nombre".into(), EnvValue::Integer(3)),
        ])
        .into();
        app.models.launch(&mut app.tabs, true)?;
        let wait = |app: &mut App| {
            let start = Instant::now();
            while app.models.job.is_some() {
                app.models
                    .poll(&mut app.tabs, &mut app.active, &mut app.inspector, &ctx);
                assert!(start.elapsed() < Duration::from_secs(3));
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        wait(&mut app);
        assert!(app.tabs[0].structure.report().is_some());
        assert!(app.tabs[0].model_environment.is_empty());
        std::sync::Arc::make_mut(&mut app.tabs[1].model_environment)
            .insert("nombre".into(), EnvValue::Integer(20));
        app.models
            .poll(&mut app.tabs, &mut app.active, &mut app.inspector, &ctx);
        assert!(app.tabs[0].structure.report().is_none());
        app.models.launch(&mut app.tabs, true)?;
        wait(&mut app);
        assert!(
            app.models
                .console
                .iter()
                .any(|(s, err)| !err && s.contains("Lot A · 20"))
        );
        assert!(
            app.models
                .console
                .iter()
                .any(|(s, err)| *err && s.contains("16 mesures"))
        );
        Ok(())
    }
}
