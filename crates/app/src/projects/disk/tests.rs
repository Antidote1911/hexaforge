use super::*;
use crate::{
    App,
    projects::{Command, Folder, explorer, storage},
};
use eframe::egui::Context;

struct Example {
    _temp: tempfile::TempDir,
    root: Root,
    app: App,
}
impl Example {
    fn new() -> io::Result<Self> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(&Context::default());
        let project = dir.path().join("Atelier.hfproj");
        app.create_project(project, None, false)?;
        let root = Root::new(app.projects.current_mut()?)?;
        Ok(Self {
            _temp: dir,
            root,
            app,
        })
    }
    fn run(&self, task: Action) -> io::Result<Change> {
        self.root.execute(task, &mut |_, _| true)
    }
}

#[test]
fn create_copy_cut_nested_directories_and_empty_files() -> io::Result<()> {
    let e = Example::new()?;
    let root = &e.root.path;
    let input = root.join("Entrée");
    e.run(Action::Create(input.clone(), true))?;
    let child = input.join("vide");
    e.run(Action::Create(child.clone(), false))?;
    fs::create_dir(input.join("dossier vide"))?;
    fs::write(input.join("mesures"), [0, 255, 1])?;
    let copy = root.join("Copie");
    e.run(Action::Paste(Item::read(&input)?, copy.clone(), false))?;
    assert_eq!(fs::read(copy.join("mesures"))?, [0, 255, 1]);
    assert!(copy.join("dossier vide").is_dir());
    assert_eq!(fs::metadata(copy.join("vide"))?.len(), 0);
    let renamed = copy.join("nouveau nom");
    e.run(Action::Paste(Item::read(&child)?, renamed.clone(), true))?;
    assert!(!child.exists());
    assert!(renamed.is_file());
    assert!(
        e.run(Action::Paste(
            Item::read(&input)?,
            input.join("cycle"),
            false
        ))
        .is_err()
    );
    assert!(
        e.run(Action::Paste(Item::read(&copy)?, input.clone(), true))
            .is_err()
    );
    assert!(e.run(Action::Create(input.join("mesures"), false)).is_err());
    assert_eq!(fs::read(input.join("mesures"))?, [0, 255, 1]);
    Ok(())
}

#[test]
fn cancellation_and_destination_race_do_not_publish_partial_copies() -> io::Result<()> {
    let e = Example::new()?;
    let root = &e.root.path;
    let source = root.join("source");
    fs::write(&source, vec![42; 2 << 20])?;
    let target = root.join("cible");
    let task = Action::Paste(Item::read(&source)?, target.clone(), false);
    assert!(
        e.root
            .execute(task.clone(), &mut |done, _| done == 0)
            .is_err()
    );
    assert!(!target.exists());
    assert_eq!(fs::read_dir(root)?.count(), 2);
    let result = e.root.execute(task, &mut |done, total| {
        if done == total && !target.exists() {
            fs::write(&target, b"autre").unwrap();
        }
        true
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&target)?, b"autre");
    assert_eq!(fs::read_dir(root)?.count(), 3);
    Ok(())
}

#[test]
fn restore_survives_reopen_in_reverse_order_and_honours_collisions() -> io::Result<()> {
    let e = Example::new()?;
    let root = &e.root.path;
    let a = root.join("a");
    let b = root.join("répertoire");
    fs::write(&a, b"premier")?;
    fs::create_dir(&b)?;
    fs::write(b.join("nom"), "deuxième")?;
    e.run(Action::Trash(Item::read(&a)?))?;
    let stale = e.root.last(&mut |_, _| true)?.unwrap();
    e.run(Action::Trash(Item::read(&b)?))?;
    assert!(e.run(Action::Restore(stale)).is_err());
    let mut folder = Folder::new(root.clone());
    folder.recursive = true;
    assert!(explorer::list(&folder, &mut |_, _| true)?.paths.is_empty());
    let (data, version) = storage::read(&e.root.manifest)?;
    let next = Root::new(&Session::new(e.root.manifest.clone(), data, version))?;
    let ticket = next.list(root, &mut |_, _| true)?.last.unwrap();
    assert_eq!(ticket.to, b);
    fs::write(&b, b"original sur disque")?;
    assert!(next.restore(&ticket).is_err());
    assert_eq!(fs::read(&b)?, b"original sur disque");
    fs::remove_file(&b)?;
    next.restore(&ticket)?;
    assert_eq!(fs::read_to_string(b.join("nom"))?, "deuxième");
    next.restore(&next.last(&mut |_, _| true)?.unwrap())?;
    assert_eq!(fs::read(&a)?, b"premier");
    assert!(next.last(&mut |_, _| true)?.is_none());
    Ok(())
}

#[test]
fn protected_paths_and_modified_entries_are_refused() -> io::Result<()> {
    let e = Example::new()?;
    let root = &e.root.path;
    for name in [
        "",
        ".",
        "..",
        "a/b",
        "a\\b",
        "/dossier",
        "nom\n",
        ".git",
        ".hexaforge-corbeille",
        "autre.hfproj",
        "A.1PJ",
        "f.1wk",
    ] {
        assert!(checked_name(name).is_err(), "{name}");
    }
    assert!(e.run(Action::Trash(Item::read(&e.root.manifest)?)).is_err());
    assert!(e.run(Action::Trash(Item::read(root)?)).is_err());
    assert!(
        e.run(Action::Create(root.join("../extérieur"), true))
            .is_err()
    );
    let file = root.join("trame");
    fs::write(&file, b"aaa")?;
    let item = Item::read(&file)?;
    fs::write(&file, b"bbbb")?;
    assert!(e.run(Action::Trash(item)).is_err());
    assert_eq!(fs::read(&file)?, b"bbbb");
    Ok(())
}

#[cfg(unix)]
#[test]
fn links_are_neither_followed_nor_copied_and_forged_records_are_ignored() -> io::Result<()> {
    use std::os::unix::fs::symlink;
    let e = Example::new()?;
    let outside = tempfile::tempdir()?;
    let root = &e.root.path;
    fs::create_dir(root.join("sub"))?;
    symlink(outside.path(), root.join("sub/lien"))?;
    symlink(outside.path(), root.join(TRASH))?;
    assert!(
        e.run(Action::Create(root.join("sub/lien/test"), false))
            .is_err()
    );
    assert!(
        e.run(Action::Paste(
            Item::read(&root.join("sub"))?,
            root.join("copie"),
            false
        ))
        .is_err()
    );
    assert!(!root.join("copie").exists());
    let file = root.join("source");
    fs::write(&file, b"origin")?;
    assert!(e.run(Action::Trash(Item::read(&file)?)).is_err());
    assert_eq!(fs::read_dir(outside.path())?.count(), 0);
    fs::remove_file(root.join(TRASH))?;
    let slot = root.join(TRASH).join("entree-01");
    fs::create_dir_all(&slot)?;
    fs::write(slot.join("contenu"), b"other")?;
    for path in ["../cible", "/cible", ".git/config", "Atelier.hfproj"] {
        fs::write(
            slot.join("origine.json"),
            serde_json::to_vec(&("Atelier.hfproj", path))?,
        )?;
        assert!(e.root.last(&mut |_, _| true)?.is_none());
    }
    Ok(())
}

#[test]
fn project_rename_redirects_members_and_synchronized_roots_while_views_survive() -> io::Result<()> {
    let mut e = Example::new()?;
    let old = e.root.path.join("A");
    let new = e.root.path.join("B");
    fs::create_dir(&old)?;
    let src = old.join("entrée");
    fs::write(&src, b"abcdef")?;
    let s = e.app.projects.current_mut()?;
    s.data.folders.push(Folder::new(old.clone()));
    let i = s.data.add(src.clone(), None)?;
    s.data.members[i].view = Some(storage::View::positioned(3, Some(1), true));
    e.app.project_command(Command::ManageFiles)?;
    let mut manager = e.app.projects.manager.take().unwrap();
    let action = Action::Paste(Item::read(&old)?, new.clone(), true);
    e.app.check_disk_action(&action)?;
    let change = e.run(action)?;
    e.app.disk_changed(&mut manager, change);
    e.app.flush_project()?;
    let (manifest, _) = storage::read(&e.root.manifest)?;
    assert_eq!(manifest.folders[0].path, new);
    assert_eq!(manifest.members[i].path, new.join("entrée"));
    assert_eq!(
        manifest.members[i].view.as_ref().unwrap().position(),
        (3, Some(1), true)
    );
    e.app.open(new.join("entrée"));
    assert!(
        e.app
            .check_disk_action(&Action::Trash(Item::read(&new)?))
            .is_err()
    );
    e.app.tabs[0].doc.replace(0..1, b"X".to_vec(), "Essai")?;
    assert!(
        e.app
            .check_disk_action(&Action::Paste(Item::read(&new)?, old, false))
            .is_err()
    );
    Ok(())
}
