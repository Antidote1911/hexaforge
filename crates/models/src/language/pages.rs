//! Rebuild a requested window from the approved, expanded model and the same
//! immutable document revision. Never resolves includes or reads the model file.
use super::*;
use hexaforge_core::language::tr;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone)]
pub struct Page {
    pub array: bool,
    /// Scalar type for a numeric array, even before its first page is loaded.
    pub element_kind: Option<hexaforge_editor::inspector::Kind>,
    pub total: u64,
    pub stride: u64,
    pub loaded: Range<u64>,
}

pub(super) type Windows = BTreeMap<String, Range<u64>>;

pub(super) struct Replay {
    pub code: Arc<str>,
    pub data: Snapshot,
    pub request: Request,
    pub windows: Windows,
}

impl fmt::Debug for Replay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Replay")
            .field("windows", &self.windows)
            .finish_non_exhaustive()
    }
}

impl Field {
    pub(super) fn has_pages(&self) -> bool {
        self.page.is_some() || self.children.iter().any(Field::has_pages)
    }
    fn find_page(&self, path: &str) -> Option<&Page> {
        if self.path == path
            && let Some(page) = &self.page
        {
            return Some(page);
        }
        self.children.iter().find_map(|f| f.find_page(path))
    }
}

impl Report {
    pub fn has_pages(&self) -> bool {
        self.variables.replay.is_some()
    }

    /// The new report replaces the old one only after a successful evaluation.
    pub fn load_page(
        &self,
        path: &str,
        first: u64,
        count: u64,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Result<Self> {
        let replay = self
            .variables
            .replay
            .as_ref()
            .ok_or_else(|| Error::new(1, tr("Aucun champ différé")))?;
        let page = self
            .root
            .find_page(path)
            .ok_or_else(|| Error::new(1, tr("Champ différé introuvable")))?;
        if first >= page.total || !(1..=1024).contains(&count) {
            return Err(Error::new(1, tr("Page hors limites")));
        }
        let mut windows = replay.windows.clone();
        let end = first.saturating_add(count).min(page.total);
        // Drop descendant windows that are no longer in the requested array.
        if page.array {
            windows.retain(|key, _| {
                key.strip_prefix(path)
                    .and_then(|s| s.strip_prefix('['))
                    .and_then(|s| s.split_once(']'))
                    .and_then(|(i, _)| i.parse::<u64>().ok())
                    .is_none_or(|i| (first..end).contains(&i))
            });
        }
        windows.insert(path.to_owned(), first..end);
        if windows.len() > 128 {
            return Err(Error::new(
                1,
                tr("Limite de 128 pages ouvertes, relancez le modèle"),
            ));
        }
        let mut next = evaluate_window(
            &replay.code,
            &replay.data,
            replay.request.clone(),
            progress,
            None,
            None,
            windows,
        )?;
        next.variables.sources = self.variables.sources.clone();
        next.variables.warnings.clone_from(&self.variables.warnings);
        Ok(next)
    }
}
