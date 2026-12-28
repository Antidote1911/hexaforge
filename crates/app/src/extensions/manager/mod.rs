//! Optional functionality is enabled by the local profile, never by a project.
//! The .NET setting starts the loader only. Each execution is reviewed again.
mod dotnet;
#[cfg(test)]
mod tests;
mod ui;
use super::*;
use crate::config;
use crate::interface::tr;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    atelier: bool,
    pairs: bool,
    dotnet: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            atelier: true,
            pairs: false,
            dotnet: false,
        }
    }
}

impl Settings {
    fn read(path: &Path, safe: bool) -> io::Result<Self> {
        if safe {
            return Ok(Self::default());
        }
        match path.symlink_metadata() {
            Ok(meta) if !meta.is_file() || meta.len() > 4096 => {
                Err(invalid(tr("Configuration des extensions incorrecte")))
            }
            Ok(_) => config::load(path),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    fn registry(self) -> io::Result<Registry> {
        let mut registry = Registry::default();
        if self.atelier {
            let mut module = atelier::module();
            if self.pairs {
                module.entries.push(atelier::pairs());
            }
            registry.register(module)?;
        }
        Ok(registry)
    }
}

#[derive(Default)]
pub(super) struct Manager {
    open: bool,
    safe: bool,
    active: Settings,
    draft: Settings,
    scripts: bool,
    loader: dotnet::Loader,
    error: String,
}

impl Panel {
    pub(crate) fn load(&mut self, safe: bool) -> io::Result<()> {
        self.manager.safe = safe;
        let settings = Settings::read(&config::path("extensions.json")?, safe)?;
        self.install(settings, settings.registry()?);
        Ok(())
    }

    fn install(&mut self, settings: Settings, registry: Registry) {
        self.manager.active = settings;
        self.manager.draft = settings;
        self.registry = registry;
        self.selected = 0;
        self.argument.clear();
        self.direction = Direction::Encode;
        self.execution = Execution::default();
        if !settings.dotnet {
            self.manager.scripts = false;
            self.manager.loader = dotnet::Loader::default();
        }
    }

    fn save_extensions(&mut self) -> io::Result<()> {
        if self.manager.safe {
            return Err(invalid("Réglages indisponibles en mode de secours."));
        }
        let settings = self.manager.draft;
        let registry = settings.registry()?;
        config::save(&config::path("extensions.json")?, &settings)?;
        self.install(settings, registry);
        Ok(())
    }

    pub(crate) fn manage(&mut self) {
        if self.manager.open {
            self.manager.close();
        } else {
            self.manager.open = true;
        }
    }
}

impl Manager {
    fn close(&mut self) {
        self.loader.close();
        self.open = false;
        self.draft = self.active;
        self.error.clear();
    }
}
