use super::*;

fn file_name(t: &Tab) -> String {
    t.source_path()
        .map_or_else(|| t.title(), |path| path.to_string_lossy().into_owned())
}

pub(crate) fn file_attributes(info: &mut language::Environment, meta: &std::fs::Metadata) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        info.insert(
            "permissions".into(),
            language::EnvValue::Integer((meta.mode() & 0o777).into()),
        );
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        info.insert(
            "windows_attributes".into(),
            language::EnvValue::Integer(meta.file_attributes().into()),
        );
    }
}

fn information(t: &Tab) -> language::Environment {
    use language::EnvValue::{Integer, Text};
    let mut info = language::Environment::new();
    let provider = if let Some(map) = &t.process_map {
        info.insert("pid".into(), Integer(map.pid().into()));
        "process"
    } else if let Some(device) = &t.device {
        let kind = if device.kind == "disk" {
            "physical"
        } else {
            "logical"
        };
        info.insert("drive_kind".into(), Text(kind.into()));
        "disk"
    } else if t.doc.path().is_some() {
        "file"
    } else if t.mapping.is_some() {
        "mapped"
    } else {
        "memory"
    };
    info.insert("provider_type".into(), Text(provider.into()));
    if let Some((mime, description)) = t.detection.description(t.doc.snapshot()) {
        info.insert("mime".into(), Text(mime.into()));
        info.insert("description".into(), Text(description.into()));
    }
    if let Some(meta) = t.doc.file_metadata() {
        for (key, time) in [
            ("creation_time", meta.created()),
            ("modification_time", meta.modified()),
            ("access_time", meta.accessed()),
        ] {
            if let Ok(time) = time {
                let seconds = match time.duration_since(std::time::UNIX_EPOCH) {
                    Ok(d) => i128::from(d.as_secs()),
                    Err(e) => {
                        -i128::from(e.duration().as_secs())
                            - i128::from(e.duration().subsec_nanos() != 0)
                    }
                };
                info.insert(key.into(), Integer(seconds));
            }
        }
        file_attributes(&mut info, meta);
    }
    info
}

impl Input {
    // Capture only when starting a run. Repainting or moving the caret while
    // browsing the result must not rebuild the bookmark list or rerun a model.
    pub(super) fn capture_editor(&mut self, tabs: &[Tab]) {
        let Some(index) = find(tabs, Some(self.target)) else {
            return;
        };
        let source = self.source.as_ref().map(|(id, _)| *id);
        self.request.editor =
            std::sync::Arc::new(capture(tabs, index, source, &self.request.range));
    }
}

pub(crate) fn capture(
    tabs: &[Tab],
    index: usize,
    source: Option<TabId>,
    range: &Range<u64>,
) -> language::EditorState {
    let t = &tabs[index];
    let selection = t.cursor.selection(t.doc.len()).and_then(|r| {
        let start = range.start.max(r.start);
        let end = range.end.min(r.end);
        (start < end).then(|| start - range.start..end - range.start)
    });
    let template = find(tabs, source).map_or_else(String::new, |i| file_name(&tabs[i]));
    language::EditorState {
        document: file_name(t),
        text: t.text.model_layout(),
        information: information(t),
        process_regions: t
            .process_map
            .as_ref()
            .map(|map| map.for_template(range))
            .unwrap_or_default(),
        template,
        selection,
        cursor: t
            .cursor
            .pos
            .saturating_sub(range.start)
            .min(range.end.saturating_sub(range.start)),
        starting_address: t.base.display(range.start),
        columns: if t.grid.cols == 0 { 16 } else { t.grid.cols },
        sector_size: t.nav.sector_size().unwrap_or(512),
        file_count: tabs.len(),
        file_index: index,
        read_only: !t.doc.capabilities().editable(),
        resizable: t.doc.capabilities().resize,
        modified: t.doc.dirty(),
        interactive: true,
        bookmarks: t.book.for_template(t.cursor.pos, range),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    #[test]
    fn process_template_sees_only_readable_intersections() -> io::Result<()> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/sources/station.hfproc");
        let tab = crate::process_map::open(crate::cli::Process::Capture(path))
            .join()?
            .tab();
        let run = |source: &str, range: Range<u64>| {
            let editor = capture(std::slice::from_ref(&tab), 0, None, &range);
            let mut request = Request::new(Language::Template, range);
            request.editor = std::sync::Arc::new(editor);
            language::evaluate(source, tab.doc.snapshot(), request, &mut |_, _| true).unwrap()
        };
        run(
            r#"
            Assert(IsProcess() && GetReadOnly() && ProcessGetNumHeaps() == 2);
            Assert(ProcessGetHeapModule(0) == L"capteur" && ProcessGetHeapModule(1) == L"station");
            Assert(ProcessGetHeapLocalAddress(0) == 0 && ProcessGetHeapSize(0) == 14);
            Assert(ProcessGetHeapLocalAddress(1) == 41 && ProcessGetHeapSize(1) == 1);
            Assert(ProcessGetHeapStartAddress(0) == 0x100002001);
            Assert(ProcessGetHeapStartAddress(1) == 0x7fff0000fe00);
            Assert(ProcessLocalToHeapAddress(13) == 0x10000200e);
            Assert(ProcessLocalToHeapAddress(14) == -1 && ProcessLocalToHeapAddress(42) == -1);
            Assert(ProcessHeapToLocalAddress(0x100002000) == -1);
            Assert(ProcessHeapToLocalAddress(0x100002100) == -1);
            Assert(ProcessHeapToLocalAddress(0x7fff0000fe00) == 41);
            Assert(ProcessHeapToLocalAddress(-1) == -1 && ProcessGetHeapModule(2) == L"");
            Assert(ProcessGetHeapSize(-1) == -1 && ProcessGetHeapStartAddress(2) == -1);
            ubyte debut;
        "#,
            44..86,
        );
        let report = run(
            include_str!("../../../../examples/models/regions.bt"),
            0..tab.doc.len(),
        );
        assert_eq!(report.variables.output.text.lines().count(), 4);
        assert!(
            report
                .variables
                .output
                .text
                .contains("capteur · 0x2B → 0x100002000 · 15 octets")
        );
        Ok(())
    }

    #[test]
    fn provider_information_belongs_to_the_open_snapshot() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("mesures.json");
        std::fs::write(&path, b"[]")?;
        let mut app = App::new(&Context::default());
        app.tabs[0].doc = Document::open(&path)?;
        let info = capture(&app.tabs, 0, None, &(0..2));
        use language::EnvValue::{Integer, Text};
        app.model_command(Command::New(Language::Pattern))?;
        app.models.launch(&mut app.tabs, false)?;
        let captured = &app.models.last.as_ref().unwrap().request.editor;
        assert!(captured.document.ends_with("mesures.json"));
        assert_eq!(captured.information, info.information);
        assert_eq!(info.information["provider_type"], Text("file".into()));
        assert!(matches!(info.information["modification_time"], Integer(_)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(
                info.information["permissions"],
                Integer((path.metadata()?.mode() & 0o777).into())
            );
        }
        std::fs::rename(&path, dir.path().join("renomme.json"))?;
        assert_eq!(information(&app.tabs[0]), info.information);
        Ok(())
    }

    #[test]
    fn captures_a_clipped_selection_and_bookmarks_for_the_entire_run() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let t = &mut app.tabs[0];
        t.doc = Document::from_bytes(vec![0; 30], Access::Resizable);
        t.base = crate::addressing::Base(0x400);
        t.cursor.pos = 2;
        t.toggle_mark()?;
        t.cursor.pos = 12;
        t.toggle_mark()?;
        t.cursor.select(8..19);
        app.model_command(Command::New(Language::Template))?;
        app.models.scope = Some(10..20);
        let mut input = app.models.capture(&app.tabs)?;
        input.capture_editor(&app.tabs);
        let info = &input.request.editor;
        assert_eq!(info.cursor, 0);
        assert_eq!(info.selection, Some(0..9));
        assert_eq!(info.starting_address, 0x40a);
        assert_eq!(info.bookmarks.len(), 1);
        assert_eq!(info.bookmarks[0].position, 2);
        assert!(info.template.ends_with(".bt"));
        assert_eq!(info.file_index, 0);
        assert_eq!(info.file_count, 2);
        app.tabs[0].cursor.go(14, false, 30);
        assert!(input.same(&app.models.capture(&app.tabs)?));
        assert_eq!(input.request.editor.cursor, 0);
        Ok(())
    }
}
