use super::*;
use crate::language::{Bookmark, string::Units};
use hexaforge_core::language::tr;
use hexaforge_core::say;

pub(in super::super) fn constant(name: &str) -> Option<i128> {
    Some(match name.strip_prefix("FILEATTR_")? {
        "INVALID" => -1,
        "READ_USER" => 0o400,
        "WRITE_USER" => 0o200,
        "EXE_USER" => 0o100,
        "READ_GROUP" => 0o040,
        "WRITE_GROUP" => 0o020,
        "EXE_GROUP" => 0o010,
        "READ_OTHER" => 0o004,
        "WRITE_OTHER" => 0o002,
        "EXE_OTHER" => 0o001,
        "READONLY" => 1,
        "HIDDEN" => 2,
        "SYSTEM" => 4,
        "ARCHIVE" => 32,
        _ => return None,
    })
}

fn color(rgb: Option<[u8; 3]>) -> i128 {
    rgb.map_or(-1, |[r, g, b]| i128::from(u32::from_le_bytes([r, g, b, 0])))
}
fn arguments(name: &str, at: Place) -> Error {
    Error::new(
        at.line,
        say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
    )
}

impl Engine<'_, '_> {
    fn bookmark(&mut self, expr: &Value, parent: &str, at: Place) -> Result<&Bookmark> {
        let index = self.value(expr, parent, at)?;
        usize::try_from(index)
            .ok()
            .and_then(|i| self.request.editor.bookmarks.get(i))
            .ok_or_else(|| Error::new(at.line, say!("Indice de signet hors limites · {index}" => "Bookmark index out of range · {index}")))
    }

    pub(super) fn editor_text(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Units> {
        let host = &self.request.editor;
        let s = match (name.trim_end_matches('W'), args) {
            ("ProcessGetHeapModule", [arg]) => {
                let index = self.calculate(arg, parent, at)?;
                let module = usize::try_from(index)
                    .ok()
                    .and_then(|i| self.request.editor.process_regions.get(i))
                    .map_or("", |r| r.module.as_str());
                return Ok(Units::from_str(module, true));
            }
            ("GetClipboardString", []) => return self.clipboard_text(at),
            ("GetEnv", [arg]) => {
                let key = self.string_value(arg, parent, at)?.string();
                let text = self
                    .request
                    .environment
                    .get(&key)
                    .map(ToString::to_string)
                    .unwrap_or_default();
                return Ok(Units::from_str(&text, false));
            }
            ("GetWorkingDirectory" | "GetTempDirectory" | "GetTempFileName", []) => {
                return self.directory_text(name, at);
            }
            ("GetFileName", []) => host.document.as_str(),
            ("GetFileInterface", []) => charset::interface(host.text),
            ("GetScriptFileName", []) => self.script.as_ref().map_or("", |s| s.filename),
            ("GetScriptName", []) => self
                .script
                .as_ref()
                .and_then(|s| s.filename.rsplit(['/', '\\']).next())
                .unwrap_or_default(),
            ("GetTemplateFileName", []) => host.template.as_str(),
            ("GetTemplateName", []) => host.template.rsplit(['/', '\\']).next().unwrap_or_default(),
            ("GetArg", [value]) => {
                let index = self.calculate(value, parent, at)?;
                usize::try_from(index)
                    .ok()
                    .and_then(|i| self.request.editor.arguments.get(i))
                    .map_or("", String::as_str)
            }
            ("GetBookmarkName", [index]) => self.bookmark(index, parent, at)?.name.as_str(),
            ("GetBookmarkType", [index]) => self.bookmark(index, parent, at)?.ty.as_str(),
            _ => return Err(arguments(name, at)),
        };
        Ok(Units::from_str(s, name.ends_with('W')))
    }

    pub(super) fn editor_number(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let host = &self.request.editor;
        let base = i128::from(host.starting_address);
        let info = |key: &str| match host.information.get(key) {
            Some(EnvValue::Text(s)) => s.as_str(),
            _ => "",
        };
        Ok(match (name, args) {
            ("OffsetGetStart", []) => self.request.range.start.into(),
            ("OffsetGetLimitSize", []) => {
                let range = &self.request.range;
                if range.end == self.source.len() {
                    0
                } else {
                    (range.end - range.start).into()
                }
            }
            ("IsDrive", []) => (info("provider_type") == "disk").into(),
            ("IsLogicalDrive" | "IsPhysicalDrive", []) => {
                let physical = name == "IsPhysicalDrive";
                (info("provider_type") == "disk"
                    && info("drive_kind") == if physical { "physical" } else { "logical" })
                .into()
            }
            ("IsProcess", []) => (info("provider_type") == "process").into(),
            ("ProcessGetNumHeaps", []) => host.process_regions.len() as i128,
            (
                "ProcessGetHeapLocalAddress" | "ProcessGetHeapStartAddress" | "ProcessGetHeapSize",
                [arg],
            ) => {
                let index = self.calculate(arg, parent, at)?;
                usize::try_from(index)
                    .ok()
                    .and_then(|i| self.request.editor.process_regions.get(i))
                    .map_or(-1, |r| match name {
                        "ProcessGetHeapLocalAddress" => r.local.start.into(),
                        "ProcessGetHeapStartAddress" => r.address.into(),
                        _ => r.local.end.saturating_sub(r.local.start).into(),
                    })
            }
            ("ProcessHeapToLocalAddress" | "ProcessLocalToHeapAddress", [arg]) => {
                let value = self.calculate(arg, parent, at)?;
                let Ok(pos) = u64::try_from(value) else {
                    return Ok(-1);
                };
                let regions = &self.request.editor.process_regions;
                let local = name == "ProcessLocalToHeapAddress";
                let origin = |r: &crate::language::ProcessRegion| {
                    if local { r.local.start } else { r.address }
                };
                let Some(i) = regions.partition_point(|r| origin(r) <= pos).checked_sub(1) else {
                    return Ok(-1);
                };
                let r = &regions[i];
                let delta = pos - origin(r);
                if delta >= r.local.end.saturating_sub(r.local.start) {
                    return Ok(-1);
                }
                let target = if local { r.address } else { r.local.start };
                target.checked_add(delta).map_or(-1, i128::from)
            }
            ("GetFileAttributesUnix" | "GetFileAttributesWin", []) => {
                let key = if name == "GetFileAttributesUnix" {
                    "permissions"
                } else {
                    "windows_attributes"
                };
                match host.information.get(key) {
                    Some(EnvValue::Integer(value)) => *value,
                    _ => -1,
                }
            }
            ("RequiresFile", []) => {
                if matches!(
                    host.information.get("has_target"),
                    Some(EnvValue::Boolean(false))
                ) {
                    return Err(Error::new(at.line, tr("Ce script exige un document cible")));
                }
                0
            }
            ("RequiresVersion", [_, ..]) if args.len() <= 3 => {
                let mut version = [0u64; 3];
                for (n, arg) in version.iter_mut().zip(args) {
                    *n = self.value(arg, parent, at)?;
                }
                if version > [17, 0, 3] {
                    return Err(Error::new(
                        at.line,
                        tr("Version demandée plus récente que le catalogue 010 Editor 17.0.3"),
                    ));
                }
                0
            }
            ("SetEnv", [key, value]) => {
                let key = self.string_value(key, parent, at)?.string();
                let value = EnvValue::Text(self.string_value(value, parent, at)?.string());
                if key.contains('=')
                    || value.validate(&key).is_err()
                    || (self.request.environment.len() >= EnvValue::MAX_ENTRIES
                        && !self.request.environment.contains_key(&key))
                {
                    return Ok(-1);
                }
                if self.protected_scopes > 0 {
                    return Err(Error::new(
                        at.line,
                        tr("Environnement protégé pendant une lecture différée"),
                    ));
                }
                self.budget.charge(at.line, key.len() + 96)?;
                Arc::make_mut(&mut self.request.environment).insert(key, value);
                0
            }
            (
                "DirectoryExists"
                | "FileExists"
                | "MakeDir"
                | "SetWorkingDirectory"
                | "SetWorkingDirectoryW"
                | "RenameFile"
                | "DeleteFile",
                _,
            ) => self.directory_call(name, args, parent, at)?,
            ("AddressFileToLocal", [value]) => self
                .calculate(value, parent, at)?
                .checked_sub(base)
                .ok_or_else(|| Error::new(at.line, tr("Adresse hors limites")))?,
            ("AddressLocalToFile", [value]) => self
                .calculate(value, parent, at)?
                .checked_add(base)
                .ok_or_else(|| Error::new(at.line, tr("Adresse hors limites")))?,
            ("FileCount", []) => host.file_count as i128,
            ("GetFileNum", []) => host.file_index as i128,
            ("GetFileCharSet", []) => charset::current(host.text),
            ("GetNumArgs", []) => host.arguments.len() as i128,
            ("GetNumBookmarks", []) => host.bookmarks.len() as i128,
            ("GetBookmarkArraySize", [i]) => {
                self.bookmark(i, parent, at)?.array.map_or(-1, i128::from)
            }
            ("GetBookmarkBackColor", [i]) => color(self.bookmark(i, parent, at)?.background),
            ("GetBookmarkForeColor", [i]) => color(self.bookmark(i, parent, at)?.foreground),
            ("GetBookmarkMoveWithCursor", [i]) => i128::from(self.bookmark(i, parent, at)?.moving),
            ("GetBookmarkPos", [i]) => i128::from(self.bookmark(i, parent, at)?.position),
            ("GetCursorPos", []) => host.cursor.into(),
            ("GetBytesPerLine", []) => host.columns.into(),
            ("GetSectorSize", []) => host.sector_size.into(),
            ("GetStartingAddress", []) => base,
            ("GetSelStart", []) => host.selection.as_ref().map_or(0, |r| r.start.into()),
            ("GetSelSize", []) => host
                .selection
                .as_ref()
                .map_or(0, |r| r.end.saturating_sub(r.start).into()),
            ("GetReadOnly", []) => host.read_only.into(),
            ("IsModified", []) => host.modified.into(),
            ("IsNoUIMode", []) => i128::from(!host.interactive),
            ("Assert", [expr, rest @ ..]) if rest.len() <= 1 => {
                let test = self.calculate(expr, parent, at)?;
                let msg = match rest.first() {
                    Some(s) => self.string_value(s, parent, at)?.string(),
                    None => String::new(),
                };
                if test == 0 {
                    return Err(Error::new(
                        at.line,
                        if msg.is_empty() {
                            tr("Échec de l’assertion").into()
                        } else {
                            say!("Échec de l’assertion · {msg}" => "Assertion failed · {msg}")
                        },
                    ));
                }
                0
            }
            ("OutputPaneClear", []) => {
                self.output.text.clear();
                0
            }
            ("FPrintf", [index, format @ ..]) if !format.is_empty() => {
                if self.script.is_some()
                    || !self.request.editor.propose_output
                    || self.writing
                    || self.protected_scopes != 0
                {
                    return Err(Error::new(
                        at.line,
                        tr("FPrintf exige un modèle manuel et une destination autorisée"),
                    ));
                }
                let index = usize::try_from(self.value(index, parent, at)?)
                    .map_err(|_| arguments(name, at))?;
                if index >= self.request.editor.file_count
                    || index == self.request.editor.file_index
                {
                    return Err(Error::new(
                        at.line,
                        tr("FPrintf attend le numéro d’un autre document ouvert"),
                    ));
                }
                let text = self.format_string(format, parent, at)?.string();
                let (dest, data) = self
                    .output
                    .file
                    .get_or_insert_with(|| (index, String::new()));
                if *dest != index {
                    return Err(Error::new(
                        at.line,
                        tr("Une seule destination FPrintf par exécution"),
                    ));
                }
                if text.len() + data.len() > 65536 {
                    return Err(Error::new(at.line, tr("Sortie FPrintf limitée à 64 Kio")));
                }
                self.budget.charge(at.line, text.len() + 32)?;
                data.push_str(&text);
                text.len() as i128
            }
            ("Printf" | "Warning" | "StatusMessage", [_, ..]) => {
                let text = self.format_string(args, parent, at)?.string();
                self.budget.charge(at.line, text.len() + 32)?;
                match name {
                    "Printf" => {
                        if self.output.text.len() + text.len() > 65536 {
                            return Err(Error::new(at.line, tr("Sortie Printf limitée à 64 Kio")));
                        }
                        self.output.text.push_str(&text);
                        text.len() as i128
                    }
                    "Warning" => {
                        if self.output.warnings.len() >= 40 {
                            return Err(Error::new(
                                at.line,
                                tr("Plus de 40 avertissements du modèle"),
                            ));
                        }
                        self.output.warnings.push(text);
                        0
                    }
                    _ => {
                        self.output.status = Some(text);
                        0
                    }
                }
            }
            _ => return Err(arguments(name, at)),
        })
    }
}
