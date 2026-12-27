use super::*;
use crate::{Tab, identify, interface::tr, theme::*};
use eframe::egui::*;
use std::sync::Weak;

const SETTINGS: &str = "catalogue-suggestions-off.json";

#[derive(Default)]
pub(crate) struct Offer {
    ignored: bool,
    later: bool,
    index: usize,
    source: Weak<Contents>,
    loading: Option<Job<Vec<Candidate>>>,
    matches: Vec<Candidate>,
}

struct Candidate {
    row: usize,
    reason: String,
}

fn candidates(
    data: &Contents,
    name: &str,
    source: &Snapshot,
    origin: u64,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Vec<Candidate>> {
    let mut list = Vec::new();
    for (row, item) in data.rows.iter().enumerate() {
        if row.is_multiple_of(32) && !progress(row as u64, data.rows.len() as u64) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Recherche interrompue",
            ));
        }
        let release = &item.entry.releases[0];
        if item.entry.key.kind != Kind::Model
            || item.local.status != Status::Available
            || !release.available()
        {
            continue;
        }
        let info = &release.info;
        if let Some(reason) =
            identify::catalogue_reason(&info.masks, &info.signature, name, source, origin)
        {
            list.push(Candidate { row, reason });
        }
    }
    Ok(list)
}

impl Catalogue {
    pub fn load_settings(&mut self) -> io::Result<()> {
        self.suggestions_off = config::load(&config::path(SETTINGS)?)?;
        self.monitor.restore(&config::path("")?)?;
        Ok(())
    }
    fn save_suggestions(&mut self, disabled: bool) -> io::Result<()> {
        config::save(&config::path(SETTINGS)?, &disabled)?;
        self.suggestions_off = disabled;
        Ok(())
    }
    pub(super) fn preference(&mut self, ui: &mut Ui) {
        let mut enabled = !self.suggestions_off;
        if ui
            .checkbox(&mut enabled, tr("Suggestions à l’ouverture"))
            .changed()
            && let Err(e) = self.save_suggestions(!enabled)
        {
            self.errors.push(e.to_string());
        }
    }

    pub fn suggest(&mut self, ui: &mut Ui, tab: &mut Tab, message: &mut String) {
        if self.suggestions_off
            || self.open
            || self.loading.is_some()
            || self.working.is_some()
            || tab.loading
            || tab.doc.is_empty()
            || tab.doc.dirty()
            || tab.source_path().is_none()
            || tab.language.is_some()
            || tab.profile.model_tab.is_some()
            || tab.offer.ignored
            || tab.section.is_some()
            || tab.doc.following()
        {
            return;
        }
        let Some(data) = self.data.clone() else {
            if self.errors.is_empty() {
                self.load(Source::BuiltIn);
            }
            return;
        };
        if !Weak::ptr_eq(&tab.offer.source, &Arc::downgrade(&data)) {
            let source = tab.doc.snapshot().clone();
            let origin = tab.mapping.as_ref().map_or(0, |m| m.regions[0].start);
            let name = tab.source_name();
            let job_data = data.clone();
            tab.offer.source = Arc::downgrade(&data);
            tab.offer.index = 0;
            tab.offer.matches.clear();
            tab.offer.loading = Some(Job::spawn(move |progress| {
                candidates(&job_data, &name, &source, origin, progress)
            }));
        }
        let offer = &mut tab.offer;
        if let Some(result) = Job::poll(&mut offer.loading) {
            offer.matches = result.unwrap_or_default();
        }
        if offer.loading.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(45));
        }
        if offer.matches.is_empty() || (offer.later && !tab.detection.visible) {
            return;
        }
        Panel::top("catalogue-offer")
            .frame(strip(colors().surface))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(colors().accent, tr("Modèle compatible"));
                    ComboBox::from_id_salt(("suggestion", tab.id))
                        .width(166.)
                        .selected_text(
                            &data.rows[offer.matches[offer.index].row].entry.key.filename,
                        )
                        .show_ui(ui, |ui| {
                            for (n, item) in offer.matches.iter().enumerate() {
                                ui.selectable_value(
                                    &mut offer.index,
                                    n,
                                    &data.rows[item.row].entry.key.filename,
                                );
                            }
                        });
                    let choice = &offer.matches[offer.index];
                    ui.add_sized([220., 20.], Label::new(small(&choice.reason)).truncate())
                        .on_hover_text(&choice.reason);
                    if ui.button(tr("Installer…")).clicked() {
                        self.filters = Filters::default();
                        self.selected = choice.row;
                        self.release = 0;
                        self.plan = Some(Plan {
                            action: Action::Install,
                            merged: None,
                            items: vec![(choice.row, 0)],
                        });
                        self.open = true;
                        offer.later = true;
                    }
                    if !offer.later
                        && ui
                            .button(tr("Plus tard"))
                            .on_hover_text(tr(
                                "Retrouver la proposition dans Format et modèles suggérés",
                            ))
                            .clicked()
                    {
                        offer.later = true;
                        *message = tr(
                            "Proposition disponible dans Affichage → Format et modèles suggérés.",
                        )
                        .into();
                    }
                    if ui
                        .button(tr("Ignorer ici"))
                        .on_hover_text(tr("Ne plus proposer de modèle dans cet onglet"))
                        .clicked()
                    {
                        offer.ignored = true;
                    }
                    if ui.button(tr("Désactiver les suggestions")).clicked()
                        && let Err(e) = self.save_suggestions(true)
                    {
                        *message = e.to_string();
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_full_match_can_offer_an_install_and_existing_files_are_skipped() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let roots = Roots {
            profile: dir.path().to_owned(),
            other: vec![],
        };
        let load = || Contents::load(Source::BuiltIn, roots.clone(), &mut |_, _| true);
        let data = load()?;
        let hits = |data: &Contents, name: &str, bytes: &[u8], origin: u64| {
            candidates(
                data,
                name,
                &Snapshot::bytes(bytes.to_vec()),
                origin,
                &mut |_, _| true,
            )
        };
        let offers = hits(&data, "a.BMP", b"BM", 0)?;
        assert_eq!(offers.len(), 2);
        assert!(offers.iter().all(|c| c.reason.contains("42 4D")));
        assert!(hits(&data, "fake.bmp", b"ZZ", 0)?.is_empty());
        assert!(hits(&data, "wrong.txt", b"BM", 0)?.is_empty());
        assert_eq!(hits(&data, "mapped.bmp", b"..BM", 2)?.len(), 2);
        fs::create_dir(dir.path().join("models"))?;
        fs::write(dir.path().join("models/bitmap.bt"), b"already here")?;
        let refreshed = load()?;
        let offers = hits(&refreshed, "a.bmp", b"BM", 0)?;
        assert_eq!(offers.len(), 1);
        assert_eq!(
            refreshed.rows[offers[0].row].entry.key.filename,
            "bitmap.hexpat"
        );
        let row = &refreshed.rows[offers[0].row];
        store::apply(&roots, &row.entry, 0, &row.local, Action::Install, None)?;
        assert!(hits(&load()?, "a.bmp", b"BM", 0)?.is_empty());
        assert!(
            candidates(
                &data,
                "a.bmp",
                &Snapshot::bytes(b"BM".to_vec()),
                0,
                &mut |_, _| false
            )
            .is_err()
        );
        Ok(())
    }
    #[test]
    fn wildcard_only_entries_unknown_signatures_and_injected_headers_do_not_generate_offers() {
        let src = Snapshot::bytes(b"BM".to_vec());
        for (masks, sig) in [
            ("*", ""),
            ("*.bin, *.dat, *.*", ""),
            ("*.bmp", "GG"),
            ("*.bmp\n// ID Bytes: AA", ""),
            ("*.bmp", "42 4D\n// File Mask: *.bmp"),
        ] {
            assert!(identify::catalogue_reason(masks, sig, "a.bmp", &src, 0).is_none());
        }
        assert!(identify::catalogue_reason("*.bin", "42 4D // BM", "d.bin", &src, 0).is_some());
    }
}
