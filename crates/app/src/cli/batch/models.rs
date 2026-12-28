use super::*;
use crate::cli::{pl, tools::prepare_010 as prepare};
use crate::interface::say;
use crate::interface::tr;
use hexaforge_models::language::{self, Language, include::Expanded, script};
use std::sync::Arc;

pub(super) struct Call {
    pub path: PathBuf,
    pub script: bool,
    pub args: Vec<String>,
    pub bind: Option<PathBuf>,
    pub listing: Option<PathBuf>,
}

// Only direct, regular directory entries. The interpreter gets basenames,
// never a handle to the host directory, its contents or a writable path.
fn directory_listing(
    path: &Path,
) -> io::Result<std::collections::BTreeMap<String, language::EntryKind>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_dir() {
        return Err(io::Error::other(tr(
            "Dossier ordinaire attendu pour --list-directory",
        )));
    }
    let mut names = std::collections::BTreeMap::new();
    for (i, entry) in path.read_dir()?.enumerate() {
        if i >= 1024 {
            return Err(io::Error::other(tr(
                "--list-directory est limité à 1 024 entrées",
            )));
        }
        let entry = entry?;
        let ty = entry.file_type()?;
        let kind = if ty.is_file() {
            language::EntryKind::File
        } else if ty.is_dir() {
            language::EntryKind::Directory
        } else {
            continue;
        };
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::Error::other(tr("Nom de fichier non UTF-8")))?;
        if !language::valid_virtual_name(&name) {
            return Err(io::Error::other(tr(
                "Nom incompatible avec le dossier virtuel",
            )));
        }
        names.insert(name, kind);
    }
    Ok(names)
}

pub(super) struct Template {
    path: PathBuf,
    source: Expanded,
}

fn failure(error: language::Error) -> io::Error {
    if let Some(console) = &error.output {
        eprint!("{}", console.text);
    }
    io::Error::other(error)
}

fn console(log: &language::Output, out: &mut dyn Write) -> io::Result<()> {
    for msg in &log.warnings {
        eprintln!("{msg}");
    }
    if let Some(msg) = &log.status {
        eprintln!("{msg}");
    }
    out.write_all(log.text.as_bytes())?;
    if !log.text.is_empty() && !log.text.ends_with('\n') {
        writeln!(out)?;
    }
    Ok(())
}

impl Batch {
    pub(super) fn invoke(&mut self, call: Call, out: &mut dyn Write) -> io::Result<()> {
        let n = self.docs.len();
        if n == 0 && call.script {
            self.docs.push(Window::default());
        }
        let count = self.docs.len();
        let window = self
            .docs
            .get_mut(self.active)
            .ok_or_else(|| io::Error::other(tr("Aucun document actif")))?;
        let doc = &mut window.doc;
        let mut req = pl::request(doc.path(), &call.path, doc.len());
        if let Some(path) = call.listing {
            Arc::make_mut(&mut req.resources).listing = Some(directory_listing(&path)?);
        }
        let host = Arc::make_mut(&mut req.editor);
        host.information
            .insert("has_target".into(), language::EnvValue::Boolean(n > 0));
        if let Some(meta) = doc.file_metadata() {
            crate::models::environment::file_attributes(&mut host.information, meta);
        }
        host.file_index = self.active;
        host.file_count = count;
        host.read_only = !doc.capabilities().overwrite;
        host.resizable = doc.capabilities().resize;
        host.modified = doc.dirty();
        if window.text {
            host.text = Some(hexaforge_editor::lines::Layout {
                encoding: hexaforge_editor::text::Encoding::detect(&doc.snapshot().preview(0, 4)?)
                    .unwrap_or_default(),
                ..Default::default()
            });
        }
        host.arguments = call.args;
        req.revision = doc.revision();
        req.language = Language::Template;
        if call.script {
            let code = prepare(&call.path, true)?;
            let bound = call
                .bind
                .map(|path| prepare(&path, false).map(|source| Template { path, source }))
                .transpose()?;
            let template = bound.as_ref().or(window.template.as_ref());
            host.template =
                template.map_or_else(String::new, |t| t.path.to_string_lossy().into_owned());
            let invocation = script::Input {
                filename: &call.path.to_string_lossy(),
                script: &code,
                template: template.map(|t| &t.source),
                run_before: false,
            };
            let result =
                script::run(invocation, doc.snapshot(), req, &mut |_, _| true).map_err(failure)?;
            console(&result.output, out)?;
            if result.code < 0 {
                return Err(io::Error::other(say!(
                    "Arrêt du script · code {}" => "Script stopped · code {}",
                    result.code
                )));
            }
            if !result.changes.is_empty() {
                result.apply(doc, tr("Script du lot"))?;
                self.equal = None;
            }
            self.code = Some(result.code);
            writeln!(
                out,
                "Script · {} · code {}",
                call.path.display(),
                result.code
            )
        } else {
            let language = Language::from_path(&call.path)
                .ok_or_else(|| io::Error::other(tr("Modèle .bt, .hexpat ou .pat attendu")))?;
            req.language = language;
            let (report, template) = match language {
                Language::Template => {
                    let source = prepare(&call.path, false)?;
                    let report = language::evaluate_prepared(
                        &source,
                        doc.snapshot(),
                        req,
                        &mut |_, _| true,
                        None,
                    )
                    .map_err(failure)?;
                    (
                        report,
                        Some(Template {
                            path: call.path.clone(),
                            source,
                        }),
                    )
                }
                Language::Pattern => {
                    let source = pl::source(&call.path)?;
                    (
                        language::evaluate(&source, doc.snapshot(), req, &mut |_, _| true)
                            .map_err(failure)?,
                        None,
                    )
                }
            };
            for warning in &report.variables.warnings {
                eprintln!("{warning}");
            }
            console(&report.variables.output, out)?;
            let count = report.root.children.len();
            let suffix = if count > 1 { "s" } else { "" };
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("Modèle · {} · {count} champ{suffix} de premier niveau" => "Template · {} · {count} top-level field{suffix}",
                    call.path.display()
                )
            )?;
            window.template = template;
            Ok(())
        }
    }
}
