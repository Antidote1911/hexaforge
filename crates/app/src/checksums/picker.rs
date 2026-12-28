use super::*;
use crate::interface::tr;
use hexaforge_core::checksum::Extra;

fn normalized(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn group(i: usize) -> &'static str {
    match i {
        0..=6 => tr("Sommes"),
        7..=10 | CUSTOM => tr("CRC et Adler"),
        16..=18 | 21..=23 => "SHA-2",
        24..=27 => "SHA-3",
        28..=32 => "Keccak",
        33..=36 => "BLAKE2",
        57..=64 => tr("Avec graine"),
        65..=66 => "SipHash",
        67..=85 => tr("Hachages simples"),
        86.. => "HMAC",
        _ => tr("Empreintes historiques"),
    }
}

fn filtered(query: &str) -> Vec<usize> {
    let query = normalized(query);
    let exact = (0..COUNT).any(|i| normalized(group(i)) == query);
    let mut ids: Vec<_> = (0..COUNT)
        .filter(|&i| {
            if exact {
                return normalized(group(i)) == query;
            }
            query.is_empty()
                || normalized(label(i)).contains(&query)
                || normalized(group(i)).contains(&query)
        })
        .collect();
    // Display families together while keeping the on-disk order unchanged.
    ids.sort_by_key(|&i| match i {
        CUSTOM => 10,
        11..=15 | 19 => 37,
        _ => i,
    });
    ids
}

impl Checksums {
    pub(super) fn picker(&mut self, ui: &mut Ui) {
        ui.set_min_width(268.);
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .hint_text(tr("Nom ou famille"))
                    .desired_width(228.)
                    .char_limit(64),
            );
            if ui
                .button("×")
                .on_hover_text(tr("Effacer le filtre"))
                .clicked()
            {
                self.filter.clear();
            }
        });
        let ids = filtered(&self.filter);
        ui.horizontal(|ui| {
            for (name, on) in [(tr("Tous"), true), (tr("Aucun"), false)] {
                if ui
                    .button(name)
                    .on_hover_text(tr("Modifier les calculs visibles"))
                    .clicked()
                {
                    for &i in &ids {
                        self.profile.enabled[i] = on;
                    }
                }
            }
            if ui
                .button(tr("Usuels"))
                .on_hover_text(tr("Rétablir les cinq calculs par défaut"))
                .clicked()
            {
                self.profile.enabled = Profile::default().enabled;
                self.filter.clear();
            }
            ui.label(small(format!("{} / {COUNT}", ids.len())));
        });
        ui.separator();
        if ids.is_empty() {
            ui.label(tr("Aucun calcul correspondant"));
        }
        let custom = self.profile.enabled[CUSTOM];
        ScrollArea::vertical()
            .id_salt(("algorithms", &self.filter))
            .max_height(380.)
            .show(ui, |ui| {
                let mut last = "";
                for i in ids {
                    if last != group(i) {
                        if !last.is_empty() {
                            ui.add_space(5.);
                        }
                        last = group(i);
                        ui.label(small(last.to_uppercase()));
                    }
                    if extra_at(i).is_some_and(Extra::buffered) {
                        ui.checkbox(&mut self.profile.enabled[i], format!("{} ¹", label(i)))
                            .on_hover_text(tr("Entrée limitée à 16 Mio après exclusions"));
                    } else {
                        ui.checkbox(&mut self.profile.enabled[i], label(i));
                    }
                }
            });
        if !custom && self.profile.enabled[CUSTOM] {
            self.advanced = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_and_group_names_preserve_saved_positions() {
        let mut ids = filtered("");
        ids.sort_unstable();
        assert_eq!(ids, (0..COUNT).collect::<Vec<_>>());
        for i in 0..COUNT {
            let extra = extra_at(i);
            assert_eq!(group(i) == "HMAC", extra.is_some_and(Extra::hmac));
            assert_eq!(group(i) == "SipHash", extra.is_some_and(Extra::sip));
            assert_eq!(group(i) == "Avec graine", extra.is_some_and(Extra::seeded));
        }
        assert_eq!(filtered("sha_2").len(), 6);
        assert_eq!(filtered("SHA 3").len(), 4);
        assert!(filtered("crc").contains(&CUSTOM));
        assert_eq!(filtered("blake2S").len(), 2);
    }
}
