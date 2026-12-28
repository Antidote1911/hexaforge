use super::*;
use crate::interface::tr;
use hexaforge_core::checksum::{Extra, Parameters};
use zeroize::Zeroizing;

#[derive(Default)]
pub(super) struct Keys {
    hmac: Zeroizing<String>,
    hex: bool,
    sip: Zeroizing<String>,
}

pub(super) struct InputKeys {
    pub seed: u64,
    hmac: Option<Zeroizing<Vec<u8>>>,
    sip: Option<Zeroizing<[u8; 16]>>,
}

impl InputKeys {
    pub fn parameters(&self) -> Parameters<'_> {
        Parameters {
            seed: self.seed,
            hmac: self.hmac.as_deref().map(Vec::as_slice),
            sip: self.sip.as_deref(),
        }
    }
}

fn password(ui: &mut Ui, input: &mut String, hint: &str) -> bool {
    let output = TextEdit::singleline(input)
        .password(true)
        .desired_width(258.)
        .hint_text(hint)
        .char_limit(4096)
        .show(ui);
    // Keep the text editor's undo stack from retaining previous key material.
    let mut state = output.state;
    state.clear_undoer();
    state.store(ui.ctx(), output.response.id);
    output.response.changed()
}

fn bytes(text: &str) -> io::Result<Zeroizing<Vec<u8>>> {
    hexaforge_editor::parse_bytes(text)
        .map(Zeroizing::new)
        .map_err(|_| io::Error::other(tr("La clé doit contenir des paires hexadécimales.")))
}

impl Keys {
    pub fn read(&self, profile: &Profile) -> io::Result<InputKeys> {
        let mut sip = None;
        if profile.uses(Extra::sip) && !self.sip.trim().is_empty() {
            let decoded = bytes(&self.sip)?;
            let array = decoded
                .as_slice()
                .try_into()
                .map_err(|_| io::Error::other(tr("SipHash attend une clé de 16 octets.")))?;
            sip = Some(Zeroizing::new(array));
        }
        let mut hmac = None;
        if profile.uses(Extra::hmac) {
            if self.hmac.is_empty() {
                return Err(io::Error::other(tr(
                    "Indiquez la clé HMAC ou décochez les calculs HMAC.",
                )));
            }
            hmac = Some(if self.hex {
                bytes(&self.hmac)?
            } else {
                Zeroizing::new(self.hmac.as_bytes().to_vec())
            });
        }
        Ok(InputKeys {
            hmac,
            sip,
            seed: profile.seed_value()?,
        })
    }

    pub fn show(&mut self, ui: &mut Ui, profile: &mut Profile) -> bool {
        let mut changed = false;
        if profile.uses(Extra::seeded) {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Graine"));
                field(ui, &mut profile.seed, 145.);
                ui.label(small(tr(
                    "Murmur, Jenkins3 et xxHash · bits de poids faible selon la variante",
                )));
            });
        }
        if profile.uses(Extra::sip) {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Clé SipHash"));
                changed |= password(ui, &mut self.sip, tr("16 octets hexadécimaux"));
                ui.label(small(tr("Vide pour la clé de test 00 01 … 0F")));
            });
        } else {
            self.sip = Default::default();
        }
        if profile.uses(Extra::hmac) {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Clé HMAC"));
                changed |= password(ui, &mut self.hmac, tr("Clé requise"));
                changed |= ui.selectable_value(&mut self.hex, false, "UTF-8").changed();
                changed |= ui.selectable_value(&mut self.hex, true, "Hex").changed();
            });
        } else {
            self.hmac = Default::default();
        }
        if profile.uses(Extra::sip) || profile.uses(Extra::hmac) {
            ui.horizontal_wrapped(|ui| {
                ui.label(small(tr(
                    "Les clés restent en mémoire jusqu’à la fermeture de cette fenêtre.",
                )));
                if ui.small_button(tr("Effacer les clés")).clicked() {
                    *self = Self::default();
                    changed = true;
                }
            });
        }
        if profile.uses(Extra::buffered) {
            ui.label(small(tr("Les méthodes marquées ¹ gardent l’entrée en mémoire et acceptent jusqu’à 16 Mio après exclusions.")));
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn enable(profile: &mut Profile, kind: Extra) {
        profile.enabled[NAMES.len() + Extra::ALL.iter().position(|v| *v == kind).unwrap()] = true;
    }
    #[test]
    fn keyed_methods_use_only_transient_keys_and_validate_hex() {
        let mut profile = Profile::default();
        let mut keys = Keys::default();
        enable(&mut profile, Extra::HmacSha256);
        assert!(keys.read(&profile).is_err());
        keys.hmac = Zeroizing::new("été".into());
        assert_eq!(
            keys.read(&profile).unwrap().parameters().hmac,
            Some("été".as_bytes())
        );
        assert!(!serde_json::to_string(&profile).unwrap().contains("été"));
        keys.hex = true;
        assert!(keys.read(&profile).is_err());
        keys.hmac = Zeroizing::new("41 42".into());
        enable(&mut profile, Extra::Sip128);
        keys.sip = Zeroizing::new("AB".into());
        assert!(keys.read(&profile).is_err());
        keys.sip = Zeroizing::new("AB".repeat(16));
        let input = keys.read(&profile).unwrap();
        assert_eq!(input.parameters().hmac, Some(b"AB".as_slice()));
        assert_eq!(input.parameters().sip, Some(&[0xAB; 16]));
    }
}
