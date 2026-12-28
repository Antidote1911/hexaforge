mod header;

pub(crate) use header::{Header, menu_for};
pub(crate) use hexaforge_core::{
    language::{Language, tr},
    say,
};

// These verbs also occur on Cancel and Reset buttons, or on the Slice graph node.
pub(crate) fn command(label: &str) -> &str {
    match (Language::current(), label) {
        (Language::En, "Annuler") => "Undo",
        (Language::En, "Rétablir") => "Redo",
        (Language::En, "Extraire") => "Extract",
        _ => tr(label),
    }
}

pub(crate) fn shortcut(combo: &str) -> String {
    if Language::current() == Language::Fr || combo.is_empty() {
        return combo.to_owned();
    }
    combo
        .split('+')
        .map(|key| match key {
            "Maj" => "Shift",
            "Inser" => "Insert",
            "Suppr" => "Delete",
            "Entrée" => "Enter",
            "Espace" => "Space",
            "Haut" => "Up",
            "Bas" => "Down",
            _ => key,
        })
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_builtin_command_has_an_english_label_and_a_stable_binding() {
        let keys = crate::shortcuts::Keys::default();
        let initial = keys.label(crate::Action::Open);
        let _en = Language::En.enter();
        for (id, label, _) in keys.catalog() {
            assert_ne!(command(label), label, "Missing label for {id}");
        }
        assert_eq!(keys.label(crate::Action::Open), initial);
        assert_eq!(shortcut("Ctrl+Maj+S"), "Ctrl+Shift+S");
        assert_eq!(keys.label(crate::Action::SaveAs), "Ctrl+Shift+S");
        assert_eq!(tr("Annuler"), "Cancel");
        assert_eq!(command("Annuler"), "Undo");
    }

    #[test]
    fn translation_falls_back_and_scopes_do_not_leak() {
        let french = tr("Fichier");
        {
            let _en = Language::En.enter();
            assert_eq!(tr("Fichier"), "File");
            assert_eq!(tr("Étiquette absente"), "Étiquette absente");
            {
                let _fr = Language::Fr.enter();
                assert_eq!(tr("Fichier"), french);
            }
            assert_eq!(tr("Fichier"), "File");
        }
        assert_eq!(tr("Fichier"), french);
    }
}
