use super::*;
use hexaforge_core::{Access, Document, Snapshot};
use std::fs;

fn sample() -> Source {
    let mut tab = Tab {
        doc: Document::from_bytes((0..=255).cycle().take(5760).collect(), Access::Resizable),
        alias: "été ({page}).bin".into(),
        ..Default::default()
    };
    tab.base.0 = 0x40_0000;
    tab.cursor.select(13..1043);
    Source::capture(&tab)
}

fn pages(first: u64, last: u64) -> Batch {
    Batch {
        first,
        last,
        copies: 1,
        collate: true,
    }
}

#[test]
fn selection_uses_physical_bytes_and_display_addresses_across_page_breaks() -> io::Result<()> {
    let source = sample();
    let settings = Settings {
        selection: true,
        ..Default::default()
    };
    let layout = settings.layout(&source)?;
    assert_eq!(layout.pages, 2);
    assert_eq!(layout.rows, 58);
    let first = layout.page(&source, &settings, 1)?;
    let last = layout.page(&source, &settings, 2)?;
    assert_eq!(first.range, 13..941);
    assert_eq!(last.range, 941..1043);
    assert!(first.lines[0].1.contains("été ({page}).bin"));
    assert!(first.lines[0].1.contains("0x40000D"));
    assert!(first.lines[1].1.starts_with("0040000D  0D 0E 0F "));
    assert!(last.lines[1].1.starts_with("004003AD  AD AE AF "));
    assert!(last.lines[last.lines.len() - 2].1.ends_with("|......|"));
    assert!(last.lines.last().unwrap().1.ends_with("Page 2 / 2"));
    assert!(layout.page(&source, &settings, 0).is_err());
    assert!(layout.page(&source, &settings, 3).is_err());
    Ok(())
}

#[test]
fn preview_reads_one_page_above_four_gib_and_marks_unmapped_bytes() -> io::Result<()> {
    let mut source = sample();
    source.base.0 = 0;
    let n = 1u64 << 32;
    source.data = Snapshot::from_regions(vec![(n, vec![65, 66]), (n + 4, vec![67])])?;
    source.selection = Some(n..n + 5);
    let mut settings = Settings::default();
    let all = settings.layout(&source)?;
    let last = all.page(&source, &settings, all.pages)?;
    assert_eq!(last.range.end, n + 5);
    assert!(last.range.start + all.per_page >= n + 5);
    assert!(pages(1, all.pages).sheets(all.pages).is_err());
    let last_pdf = output::render(
        &source,
        &settings,
        pages(all.pages, all.pages),
        &mut |_, _| true,
    )?;
    assert!(last_pdf.len() < 32 * 1024);
    settings.selection = true;
    let selected = settings.layout(&source)?.page(&source, &settings, 1)?;
    assert!(
        selected.lines[1]
            .1
            .starts_with("0000000100000000  41 42 ?? ?? 43")
    );
    assert!(selected.lines[1].1.ends_with("|AB??C|"));
    Ok(())
}

#[test]
fn orientation_margins_and_templates_govern_capacity() -> io::Result<()> {
    let source = sample();
    let mut settings = Settings::default();
    let portrait = settings.layout(&source)?;
    settings.landscape = true;
    let landscape = settings.layout(&source)?;
    assert_eq!(portrait.width, landscape.height);
    assert!(portrait.rows > landscape.rows);
    settings.header.clear();
    settings.footer.clear();
    assert_eq!(settings.layout(&source)?.rows, landscape.rows + 4);
    settings.columns = 64;
    assert!(settings.layout(&source).is_err());
    settings.columns = 8;
    settings.margins[2] = 250.;
    assert!(settings.layout(&source).is_err());
    settings.margins[2] = f32::NAN;
    assert!(settings.layout(&source).is_err());
    Ok(())
}

#[test]
fn pdf_is_a_snapshot_and_never_overwrites_a_file() -> io::Result<()> {
    let mut tab = Tab::default();
    tab.doc.replace(0..0, b"avant".to_vec(), "avant")?;
    let source = Source::capture(&tab);
    tab.doc.replace(0..5, b"apres".to_vec(), "apres")?;
    let settings = Settings::default();
    let pdf = output::render(&source, &settings, pages(1, 1), &mut |_, _| true)?;
    assert!(pdf.starts_with(b"%PDF-"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("|avant|"));
    assert!(!text.contains("|apres|"));
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("aperçu.pdf");
    output::save_new(&file, &pdf)?;
    assert!(output::save_new(&file, b"autre contenu").is_err());
    assert_eq!(fs::read(&file)?, pdf);
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}

#[test]
fn pdf_collation_and_content_are_readable_by_a_pdf_reader_when_available() -> io::Result<()> {
    let source = sample();
    let settings = Settings {
        header: "{file}    {address}".into(),
        footer: "Page {page} / {pages}".into(),
        ..Default::default()
    };
    for (collate, order) in [(true, [2, 3, 2, 3]), (false, [2, 2, 3, 3])] {
        let batch = Batch {
            copies: 2,
            collate,
            ..pages(2, 3)
        };
        let bytes = output::render(&source, &settings, batch, &mut |_, _| true)?;
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Count 4"));
        assert_eq!(text.matches("endstream").count(), 2);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("ordre.pdf");
        output::save_new(&path, &bytes)?;
        let result = std::process::Command::new("pdftotext")
            .arg("-layout")
            .arg(path)
            .arg("-")
            .output();
        let reply = match result {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            other => other?,
        };
        assert!(
            reply.status.success(),
            "{}",
            String::from_utf8_lossy(&reply.stderr)
        );
        let txt = String::from_utf8_lossy(&reply.stdout);
        let parsed: Vec<_> = txt.split_terminator('\x0c').collect();
        assert_eq!(parsed.len(), 4);
        for (page, n) in parsed.iter().zip(order) {
            assert!(page.contains("été ({page}).bin"));
            assert!(page.contains(&format!("Page {n} / 7")));
            let start = 0x400000 + (n - 1) * 928;
            assert!(page.contains(&format!("{start:08X}")));
        }
    }
    Ok(())
}

#[test]
fn print_job_rejects_bad_ranges_and_observes_cancellation() {
    for batch in [
        pages(0, 1),
        pages(5, 2),
        pages(1, 8),
        Batch {
            copies: 0,
            ..pages(1, 1)
        },
    ] {
        assert!(batch.sheets(7).is_err());
    }
    let result = output::render(&sample(), &Settings::default(), pages(1, 5), &mut |i, _| {
        i < 2
    });
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
}

#[cfg(target_os = "linux")]
#[test]
fn spooling_cleans_up_on_success_and_failure() -> io::Result<()> {
    let pdf = output::render(&sample(), &Settings::default(), pages(1, 2), &mut |_, _| {
        true
    })?;
    let mut captured = PathBuf::new();
    for success in [true, false] {
        let result = output::spool(&pdf, |path| {
            captured = path.to_owned();
            assert_eq!(fs::read(path)?, pdf);
            if success {
                Ok(12)
            } else {
                Err(io::Error::other("File d’attente indisponible"))
            }
        });
        assert_eq!(result.is_ok(), success);
        assert!(!captured.exists());
    }
    Ok(())
}

#[test]
fn cancel_after_rendering_but_before_dispatch_does_not_publish_the_job() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("late.pdf");
    let file = path.clone();
    let mut tool = Tool {
        job: Some(Job::spawn(move |_| {
            Ok(Outcome::Prepared(Target::File(file), vec![42]))
        })),
        ..Default::default()
    };
    tool.job.as_ref().unwrap().cancel();
    let mut status = String::new();
    let ctx = Context::default();
    let start = std::time::Instant::now();
    while tool.job.is_some() {
        tool.poll(&ctx, &mut status);
        assert!(start.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(status, tr("Impression annulée."));
    assert!(!path.exists());
    Ok(())
}
