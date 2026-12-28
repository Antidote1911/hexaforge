//! Native position options apply to subsequent documents. The colon forms
//! used by 010 apply only to the document immediately preceding them.
use super::*;
use crate::interface::say;
use crate::interface::tr;

impl Location {
    pub(super) fn at_line(&mut self, value: &str) -> io::Result<()> {
        let (row, col) = value.split_once(':').unwrap_or((value, "1"));
        let (row, col) = (number(row)?, number(col)?);
        if row == 0 || col == 0 {
            return Err(io::Error::other(tr(
                "Ligne et colonne numérotées à partir de 1",
            )));
        }
        self.line = Some((row, col));
        self.text = Some(true);
        self.offset = None;
        Ok(())
    }
    pub(super) fn at_offset(&mut self, n: u64) {
        self.offset = Some(n);
        self.line = None;
    }
}

impl Request {
    fn position(&mut self) -> Option<&mut Location> {
        match self {
            Self::File { location, .. }
            | Self::Process { location, .. }
            | Self::Drive { location, .. }
            | Self::Decode { location, .. }
            | Self::Blank { new: location } => Some(location),
            Self::Project { .. } | Self::Model { .. } => None,
        }
    }
}

pub(super) fn postfix(s: &str) -> bool {
    s == "-readonly"
        || ["-line:", "-goto:", "-startaddress:", "-select:"]
            .iter()
            .any(|prefix| s.starts_with(prefix))
}

impl Args {
    pub(super) fn project(&mut self, name: OsString) -> io::Result<()> {
        let project = std::env::current_dir()?.join(name);
        if !crate::projects::is_project(&project) && !crate::workspace::is_layout(&project) {
            return Err(io::Error::other(tr(
                "Projet .hfproj, .hexproj, .1pj, .1wk ou disposition .hexlyt attendu",
            )));
        }
        self.requests.push_back(Request::Project { project });
        Ok(())
    }

    pub(super) fn lock_all(&mut self) -> io::Result<()> {
        let mut applied = false;
        for target in self.requests.iter_mut().filter_map(Request::position) {
            target.read_only = true;
            applied = true;
        }
        if !applied {
            return Err(io::Error::other(tr(
                "--read-only-all exige au moins un document",
            )));
        }
        Ok(())
    }

    pub(super) fn postfix(&mut self, s: &str) -> io::Result<()> {
        let target = self
            .requests
            .back_mut()
            .and_then(Request::position)
            .ok_or_else(|| {
                io::Error::other(
                    say!("Précisez le document avant {s}" => "Specify the document before {s}"),
                )
            })?;
        if let Some(value) = s.strip_prefix("-line:") {
            target.at_line(value)?;
        } else if let Some(value) = s.strip_prefix("-goto:") {
            target.at_offset(number(value)?);
        } else if let Some(value) = s.strip_prefix("-startaddress:") {
            target.base = Some(number(value)?);
        } else if let Some(value) = s.strip_prefix("-select:") {
            let (start, length) = value.split_once(':').ok_or_else(|| {
                io::Error::other(tr("Sélection attendue sous la forme -select:début:taille"))
            })?;
            if !start.is_empty() {
                target.at_offset(number(start)?);
            }
            target.length = Some(number(length)?);
        } else {
            target.read_only = true;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(items: &[&str]) -> io::Result<VecDeque<Request>> {
        Ok(parse(items.iter().map(OsString::from))?.unwrap().requests)
    }
    #[test]
    fn line_and_text_mode_follow_the_requested_scope() -> io::Result<()> {
        let mut v = args(&[
            "--line",
            "3:8",
            "--length",
            "7",
            "a.cpp",
            "b.cpp",
            "--hex",
            "-o",
            "0x20",
            "c.bin",
            "--reset",
            "d",
            "-readonly",
        ])?;
        for item in v.iter_mut().take(2) {
            let loc = item.position().unwrap();
            assert_eq!(loc.line, Some((3, 8)));
            assert_eq!(loc.length, Some(7));
            assert_eq!(loc.text, Some(true));
            assert!(!loc.read_only);
        }
        let third = v[2].position().unwrap();
        assert_eq!(third.offset, Some(32));
        assert_eq!(third.text, Some(false));
        assert_eq!(third.line, None);
        assert!(v[3].position().unwrap().read_only);
        assert_eq!(v[3].position().unwrap().length, None);
        let old: Location =
            serde_json::from_str(r#"{"offset":2,"length":null,"base":null,"read_only":false}"#)?;
        assert_eq!(old.text, None);
        let wire = serde_json::to_vec(&v)?;
        assert_eq!(serde_json::from_slice::<VecDeque<Request>>(&wire)?, v);
        Ok(())
    }
    #[test]
    fn postfix_forms_apply_only_to_the_last_document() -> io::Result<()> {
        let mut v = args(&[
            "a.bin",
            "-goto:0x12",
            "-select::4",
            "-startaddress:4000h",
            "-readonly",
            "b.txt",
            "-line:5",
            "c",
            "-select:10:2",
        ])?;
        assert_eq!(
            *v[0].position().unwrap(),
            Location {
                offset: Some(18),
                length: Some(4),
                base: Some(0x4000),
                read_only: true,
                ..Default::default()
            }
        );
        assert_eq!(
            *v[1].position().unwrap(),
            Location {
                line: Some((5, 1)),
                text: Some(true),
                ..Default::default()
            }
        );
        assert_eq!(
            *v[2].position().unwrap(),
            Location {
                offset: Some(10),
                length: Some(2),
                ..Default::default()
            }
        );
        for all in ["--read-only-all", "-readonlyall"] {
            let mut v = args(&["a", all, "--reset", "b"])?;
            assert!(v.iter_mut().all(|r| r.position().unwrap().read_only));
        }
        Ok(())
    }
    #[test]
    fn explicit_projects_and_invalid_positions() -> io::Result<()> {
        let v = args(&[
            "--project",
            "a.hfproj",
            "-project:b.1pj",
            "--project",
            "c.1wk",
        ])?;
        assert!(
            v.iter()
                .all(|r| matches!(r, Request::Project{project} if project.is_absolute()))
        );
        for invalid in [
            &["--line", "0", "a"][..],
            &["--line", "1:0", "a"],
            &["--line", "1:2:3", "a"],
            &["-readonly"],
            &["--read-only-all"],
            &["--text"],
            &["-line:1"],
            &["--project", "a.txt"],
            &["a", "-select:3"],
        ] {
            assert!(args(invalid).is_err(), "{invalid:?}");
        }
        Ok(())
    }
}
