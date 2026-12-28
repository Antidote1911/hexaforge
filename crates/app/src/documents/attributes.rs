use super::*;
use crate::interface::tr;
use std::ffi::OsString;

#[derive(Default)]
pub(super) struct Details {
    page: usize,
    names: Option<io::Result<Vec<OsString>>>,
    selected: usize,
    value: Option<io::Result<Vec<u8>>>,
    hex: bool,
    offset: usize,
}
#[cfg(unix)]
fn rights(mode: u32, shift: u32) -> [bool; 3] {
    let bits = mode >> shift;
    [bits & 4 != 0, bits & 2 != 0, bits & 1 != 0]
}
#[cfg(unix)]
fn permissions(ui: &mut Ui, path: &Path) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let stat = path.metadata()?;
    let mode = stat.mode();
    ui.horizontal_wrapped(|ui| {
        ui.label(small("MODE UNIX"));
        ui.label(mono(format!("{:04o}", mode & 0o7777), colors().accent));
        ui.separator();
        ui.label(mono(
            format!("UID {}   GID {}", stat.uid(), stat.gid()),
            colors().text,
        ));
    });
    ui.add_space(6.);
    egui::Grid::new("unix-rights")
        .num_columns(4)
        .min_col_width(105.)
        .spacing(vec2(17., 8.))
        .striped(true)
        .show(ui, |ui| {
            for title in [tr("Classe"), tr("Lecture"), tr("Écriture"), tr("Exécution")] {
                ui.label(small(title));
            }
            ui.end_row();
            for (name, shift) in [
                (tr("Propriétaire"), 6),
                (tr("Groupe"), 3),
                (tr("Autres"), 0),
            ] {
                ui.label(name);
                for flag in rights(mode, shift) {
                    ui.label(mono(
                        if flag { tr("Oui") } else { tr("Non") },
                        if flag { colors().value } else { colors().muted },
                    ));
                }
                ui.end_row();
            }
        });
    ui.add_space(12.);
    ui.label(small(tr("BITS SPÉCIAUX")));
    ui.horizontal_wrapped(|ui| {
        for (bit, label) in [(0o4000, "setuid"), (0o2000, "setgid"), (0o1000, "sticky")] {
            let enabled = mode & bit != 0;
            ui.label(mono(
                format!("{label} · {}", if enabled { "oui" } else { "non" }),
                if enabled {
                    colors().accent
                } else {
                    colors().muted
                },
            ));
        }
    });
    ui.add_space(8.);
    ui.label(small(tr("Les listes de contrôle d’accès, le montage et les règles du système peuvent modifier les droits effectifs.")));
    Ok(())
}
#[cfg(not(unix))]
fn permissions(ui: &mut Ui, path: &Path) -> io::Result<()> {
    let ro = path.metadata()?.permissions().readonly();
    ui.label(if ro {
        tr("Fichier marqué en lecture seule")
    } else {
        tr("Attribut de lecture seule désactivé")
    });
    ui.label(small(tr(
        "Les classes de permissions Unix ne sont pas exposées par ce système.",
    )));
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple", target_os = "android"))]
mod native {
    use super::*;
    use rustix::fs;
    use std::os::unix::ffi::OsStringExt;
    const MAX: usize = 1 << 20;
    fn buffer(size: usize) -> io::Result<Vec<u8>> {
        if size > MAX {
            return Err(io::Error::other(tr(
                "Attribut ou liste de noms de plus de 1 Mio",
            )));
        }
        Ok(vec![0; size.max(1)])
    }
    pub(super) fn names(path: &Path) -> io::Result<Vec<OsString>> {
        let mut bytes = buffer(fs::listxattr_query(path)?)?;
        let n = fs::listxattr(path, bytes.as_mut_slice())?;
        let mut names: Vec<_> = bytes[..n]
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| OsString::from_vec(s.to_vec()))
            .collect();
        names.sort();
        Ok(names)
    }
    pub(super) fn get(path: &Path, name: &OsString) -> io::Result<Vec<u8>> {
        let mut data = buffer(fs::getxattr_query(path, name.as_os_str())?)?;
        let n = fs::getxattr(path, name.as_os_str(), data.as_mut_slice())?;
        data.truncate(n);
        Ok(data)
    }
}
#[cfg(not(any(target_os = "linux", target_vendor = "apple", target_os = "android")))]
mod native {
    use super::*;
    pub(super) fn names(_: &Path) -> io::Result<Vec<OsString>> {
        Err(io::Error::other(tr(
            "Attributs étendus indisponibles sur cette plateforme",
        )))
    }
    pub(super) fn get(_: &Path, _: &OsString) -> io::Result<Vec<u8>> {
        Err(io::Error::other(tr("Attribut indisponible")))
    }
}
fn as_text(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?;
    (!text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')))
    .then_some(text)
}
fn hex_rows(data: &[u8], start: usize) -> String {
    data.chunks(16)
        .enumerate()
        .map(|(i, row)| format!("{:06X}   {}", start + i * 16, tab::hex_string(row)))
        .collect::<Vec<_>>()
        .join("\n")
}
impl Details {
    pub fn tabs(&mut self, ui: &mut Ui) -> usize {
        ui.horizontal_wrapped(|ui| {
            for (page, label) in [tr("Général"), tr("Droits"), tr("Attributs étendus")]
                .into_iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.page, page, label);
            }
        });
        ui.separator();
        self.page
    }
    pub fn show(&mut self, ui: &mut Ui, path: &Path) {
        let result = if self.page == 1 {
            permissions(ui, path)
        } else {
            self.attributes(ui, path)
        };
        if let Err(e) = result {
            ui.colored_label(colors().warning, e.to_string());
        }
    }
    fn attributes(&mut self, ui: &mut Ui, path: &Path) -> io::Result<()> {
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("ATTRIBUTS DU FICHIER SUR DISQUE")));
            if ui.button(tr("Actualiser")).clicked() {
                self.names = None;
                self.value = None;
                self.selected = 0;
                self.offset = 0;
            }
        });
        let result = self.names.get_or_insert_with(|| native::names(path));
        let names = result
            .as_ref()
            .map_err(|e| io::Error::new(e.kind(), e.to_string()))?;
        if names.is_empty() {
            ui.label(tr("Aucun attribut étendu accessible."));
            return Ok(());
        }
        let before = self.selected;
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("xattr-name")
                .width((ui.available_width() - 122.).max(156.))
                .selected_text(names[self.selected].to_string_lossy())
                .show_ui(ui, |ui| {
                    for (i, key) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, i, key.to_string_lossy());
                    }
                });
            ui.label(small(format!("{} / {}", self.selected + 1, names.len())));
        });
        let key = &names[self.selected];
        if before != self.selected || self.value.is_none() {
            self.value = Some(native::get(path, key));
            self.offset = 0;
            self.hex = self
                .value
                .as_ref()
                .and_then(|v| v.as_ref().ok())
                .and_then(|b| as_text(b))
                .is_none();
        }
        let bytes = self
            .value
            .as_ref()
            .unwrap()
            .as_ref()
            .map_err(|e| io::Error::new(e.kind(), e.to_string()))?;
        let text = as_text(bytes);
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(format!("{} o", bytes.len()), colors().accent));
            ui.separator();
            ui.add_enabled_ui(text.is_some(), |ui| {
                ui.selectable_value(&mut self.hex, false, "UTF-8");
            });
            ui.selectable_value(&mut self.hex, true, tr("Hexadécimal"));
            if ui.button(tr("Copier le nom")).clicked() {
                ui.ctx().copy_text(key.to_string_lossy().to_string());
            }
            if ui.button(tr("Copier la valeur")).clicked() {
                ui.ctx().copy_text(if self.hex {
                    tab::hex_string(bytes)
                } else {
                    text.unwrap_or_default().into()
                });
            }
        });
        ui.add_space(5.);
        if bytes.is_empty() {
            ui.label(small(tr("Valeur vide")));
            return Ok(());
        }
        let page = if self.hex { 256 } else { 4096 };
        self.offset = self.offset / page * page;
        let mut end = (self.offset + page).min(bytes.len());
        let shown = if self.hex {
            hex_rows(&bytes[self.offset..end], self.offset)
        } else {
            let s = text.unwrap_or_default();
            let start = s.floor_char_boundary(self.offset);
            end = s.floor_char_boundary(end);
            s[start..end].to_owned()
        };
        Frame::new()
            .fill(colors().background)
            .inner_margin(8.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    Label::new(mono(shown, colors().text))
                        .selectable(true)
                        .wrap(),
                );
            });
        if bytes.len() > page {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.offset > 0, Button::new(tr("Précédent")))
                    .clicked()
                {
                    self.offset = self.offset.saturating_sub(page);
                }
                ui.label(mono(
                    format!(
                        "{} / {}",
                        1 + self.offset / page,
                        bytes.len().div_ceil(page)
                    ),
                    colors().muted,
                ));
                if ui
                    .add_enabled(end < bytes.len(), Button::new(tr("Suivant")))
                    .clicked()
                {
                    self.offset += page;
                }
            });
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(unix)]
    fn unix_classes_are_independent_of_special_bits() {
        assert_eq!(rights(0o6751, 6), [true, true, true]);
        assert_eq!(rights(0o6751, 3), [true, false, true]);
        assert_eq!(rights(0o6751, 0), [false, false, true]);
        assert_eq!(rights(0o7200, 6), [false, true, false]);
    }
    #[test]
    fn text_and_binary_are_distinct_and_hex_offsets_do_not_wrap() {
        assert_eq!(as_text("Été".as_bytes()), Some("Été"));
        assert_eq!(as_text(&[0, 1, 2]), None);
        assert_eq!(as_text(&[0xff]), None);
        assert!(hex_rows(&[0xab; 18], 256).ends_with("000110   AB AB"));
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn attributes_round_trip_empty_text_and_binary_data() -> io::Result<()> {
        use rustix::fs::{XattrFlags, setxattr};
        let tmp = tempfile::NamedTempFile::new()?;
        for (key, value) in [
            ("user.hexaforge.a", &[0, 1, 253, 254][..]),
            ("user.hexaforge.b", b""),
            ("user.hexaforge.c", "Mesures".as_bytes()),
        ] {
            match setxattr(tmp.path(), key, value, XattrFlags::empty()) {
                Err(rustix::io::Errno::NOTSUP | rustix::io::Errno::PERM) => return Ok(()),
                other => other?,
            }
            let name = OsString::from(key);
            assert!(native::names(tmp.path())?.contains(&name));
            assert_eq!(native::get(tmp.path(), &name)?, value);
        }
        Ok(())
    }
}
