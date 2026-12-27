use super::*;
use std::fs;

const DATA: &[u8] = include_bytes!("../../../../examples/models/station.sav");

fn setup() -> (tempfile::TempDir, Model, Session) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("station.sav");
    fs::write(&path, DATA).unwrap();
    let model = Model {
        path: "sauvegarde.hexpat".into(),
        code: include_str!("../../../../examples/models/sauvegarde.hexpat").into(),
        remote: None,
    };
    let s = model.open(&path, &mut |_, _| true).unwrap();
    (dir, model, s)
}

fn apply(s: &mut Session, model: &Model, update: Update) -> io::Result<()> {
    let done = s.validate(model.clone(), update)?.join()?;
    s.commit(done)
}

#[test]
fn edits_are_validated_before_commit_and_history_is_recomputed() -> io::Result<()> {
    let (_dir, m, mut s) = setup();
    assert_eq!(s.table.fields.len(), 7);
    assert_eq!(s.table.fields[1].label(), "Énergie");
    assert!(s.proposal(1, "260").is_err());
    let invalid = s.proposal(1, "101")?;
    assert!(apply(&mut s, &m, invalid).is_err());
    assert_eq!(s.doc.history_len(), 1);
    assert!(!s.doc.dirty());
    let valid = s.proposal(2, "513")?;
    apply(&mut s, &m, valid)?;
    assert_eq!(s.doc.snapshot().slice(2..4)?, [1, 2]);
    assert!(s.table.console.contains("513 cristaux"));
    assert_eq!(fs::read(s.doc.path().unwrap())?, DATA);
    apply(&mut s, &m, Update::Restore(0))?;
    assert!(!s.doc.dirty());
    assert!(s.table.console.contains("420 cristaux"));
    apply(&mut s, &m, Update::Restore(1))?;
    let saved = s.save(m.clone(), None)?.join()?;
    s.commit(saved)?;
    assert!(!s.doc.dirty());
    let path = s.doc.path().unwrap().to_owned();
    assert_eq!(&fs::read(&path)?[2..4], &[1, 2]);
    apply(&mut s, &m, Update::Restore(0))?;
    assert!(s.doc.dirty());
    assert_eq!(s.doc.snapshot().slice(0..s.doc.len())?, DATA);
    Ok(())
}

#[test]
fn save_as_never_replaces_an_existing_destination_even_after_planning() -> io::Result<()> {
    let (dir, m, mut s) = setup();
    let old = s.doc.path().unwrap().to_owned();
    let new = dir.path().join("copie.sav");
    fs::write(&new, "autre progression")?;
    assert!(s.save(m.clone(), Some(new.clone())).is_err());
    assert_eq!(fs::read(&new)?, b"autre progression");
    let late = dir.path().join("intervenu");
    let plan = s.doc.save_plan(&late)?.require_new()?;
    fs::write(&late, b"intervenu")?;
    assert!(plan.run(|_, _| true).is_err());
    assert_eq!(fs::read(&late)?, b"intervenu");
    let edit = s.proposal(0, "19")?;
    apply(&mut s, &m, edit)?;
    let target = dir.path().join("nouveau.sav");
    let saved = s.save(m, Some(target.clone()))?.join()?;
    s.commit(saved)?;
    assert_eq!(fs::read(&old)?, DATA);
    assert_eq!(fs::read(&target)?[0], 19);
    assert_eq!(s.doc.path().unwrap(), target.canonicalize()?);
    Ok(())
}

#[test]
fn stale_edits_and_external_changes_do_not_replace_the_save() -> io::Result<()> {
    let (_dir, m, mut s) = setup();
    let stale = s.validate(m.clone(), s.proposal(0, "12")?)?.join()?;
    let other = s.proposal(0, "13")?;
    apply(&mut s, &m, other)?;
    assert!(s.commit(stale).is_err());
    let path = s.doc.path().unwrap();
    fs::write(path, "progression externe")?;
    assert!(s.save(m, None).is_err());
    assert_eq!(fs::read(path)?, b"progression externe");
    Ok(())
}

#[test]
fn fields_without_a_direct_numeric_encoding_remain_read_only() -> io::Result<()> {
    let (_dir, mut m, mut s) = setup();
    m.code = "char titre[3] @ 0; be u16 compteur @ 3;".into();
    s.table = m.read(s.doc.path().unwrap(), s.doc.snapshot(), &mut |_, _| true)?;
    assert!(s.proposal(0, "ABC").is_err());
    let valid = s.proposal(1, "513")?;
    apply(&mut s, &m, valid)?;
    assert_eq!(s.doc.snapshot().slice(3..5)?, [2, 1]);
    Ok(())
}
