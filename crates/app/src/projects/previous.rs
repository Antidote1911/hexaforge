use super::*;
use crate::interface::say;
use crate::interface::tr;
use std::fs;

#[derive(Default, Serialize, Deserialize)]
struct Previous {
    data: Manifest,
    #[serde(default, with = "config::portable")]
    project: Option<PathBuf>,
}

impl App {
    pub fn remember_session(&self, path: &Path) -> io::Result<()> {
        let mut data = Manifest::default();
        add_tabs(&mut data, &self.tabs)?;
        let index = |id| data.members.iter().position(|m| m.id == Some(id));
        data.active = index(self.tabs[self.active].id);
        data.model = self
            .models
            .link()
            .and_then(|(a, b)| Some((index(a)?, index(b)?)))
            .filter(|(a, b)| a != b);
        let project = self.projects.current.as_ref().map(|s| s.path.clone());
        for member in &mut data.members {
            config::portable::store(&mut member.path);
        }
        let previous = Previous { data, project };
        config::save(path, &previous)
    }
}
impl Projects {
    pub fn resume(&mut self, path: &Path) -> io::Result<bool> {
        if !path.try_exists()? {
            return Ok(false);
        }
        if fs::metadata(path)?.len() > 16 << 20 {
            return Err(io::Error::other(tr("Session supérieure à 16 Mio")));
        }
        let Previous { mut data, project } = config::load(path)?;
        for member in &mut data.members {
            config::portable::restore(&mut member.path)?;
        }
        data.validate()?;
        if data.members.is_empty() && project.is_none() {
            return Ok(false);
        }
        self.loading = Some(Job::named(
            tr("Restauration de la session"),
            move |progress| {
                let mut warning = None;
                let project = project.and_then(|path| match storage::read(&path) {
                Ok((data, version)) => Some(Session::new(path, data, version)),
                Err(e) => {
                    warning = Some(say!("Projet non restauré · {} — {e}" => "Project not restored · {} — {e}", path.display()));
                    None
                }
            });
                let sources = load_members(&mut data, progress)?;
                Ok(Loaded {
                    resume: Some(data),
                    project,
                    sources,
                    warning,
                })
            },
        ));
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn named_tabs_resume_independently_of_the_project() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let root = root.path();
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        for f in ["one", "two"] {
            fs::write(root.join(f), b"1234")?;
        }
        app.open(root.join("one"));
        app.create_project(root.join("session.hfproj"), None, false)?;
        app.open(root.join("two"));
        app.tabs[1].cursor.select(2..4);
        app.new_tab();
        app.active = 1;
        let session = root.join("last.json");
        app.remember_session(&session)?;
        for exists in [true, false] {
            if !exists {
                fs::remove_file(root.join("session.hfproj"))?;
            }
            let mut other = App::new(&ctx);
            assert!(other.projects.resume(&session)?);
            let loaded = other.projects.loading.take().unwrap().join()?;
            other.restore_project(loaded)?;
            assert_eq!(other.projects.active(), exists);
            assert_eq!(other.tabs.len(), 2);
            assert_eq!(other.active, 1);
            assert_eq!(other.tabs[1].cursor.selection(4), Some(2..4));
            if let Some(s) = other.projects.current {
                assert_eq!(s.data.members.len(), 1);
            }
        }
        Ok(())
    }
}
