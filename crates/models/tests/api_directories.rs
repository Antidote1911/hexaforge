use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{
        self,
        EntryKind::{Directory, File},
        Language, Request,
    },
};
use std::sync::Arc;

fn listing() -> Request {
    let mut request = Request::new(Language::Template, 0..1);
    Arc::make_mut(&mut request.resources).listing = Some(
        [
            ("fête.cpp".into(), File),
            ("capteur.h".into(), File),
            ("autre.txt".into(), File),
            ("bilan[1].txt".into(), File),
            ("archive".into(), Directory),
            ("notes.cpp".into(), Directory),
        ]
        .into(),
    );
    request
}
fn evaluate(source: &str, request: Request) -> Result<Report, language::Error> {
    language::evaluate(
        &format!("{source} ubyte sentinel;"),
        &Snapshot::bytes(vec![0]),
        request,
        &mut |_, _| true,
    )
}
#[test]
fn files_and_folders_are_direct_sorted_names_with_unicode_wildcards() {
    evaluate(
        r#"
        Assert(GetWorkingDirectory()=="/" && GetWorkingDirectoryW()==L"/");
        local TFileList fl = FindFiles(".", "*.h;f?te.cpp");
        Assert(fl.filecount==2 && fl.dircount==2);
        Assert(fl.file[0].filename=="capteur.h" && fl.file[1].filename=="fête.cpp");
        Assert(fl.dir[0].dirname=="archive" && fl.dir[1].dirname=="notes.cpp");
        local int n;
        for(n=0;n<fl.filecount;n++) Assert(FileExists(fl.file[n].filename));
        fl=FindFiles("/", "bilan[1].txt");
        Assert(fl.filecount==1 && fl.file[0].filename=="bilan[1].txt");
        Assert(fl.dircount==2);
        fl=FindFiles("archive","*");
        Assert(fl.filecount==0 && fl.dircount==0);
    "#,
        listing(),
    )
    .unwrap();
}

#[test]
fn working_directory_temp_names_and_make_dir_are_scoped_to_one_run() {
    let resources = listing();
    evaluate(
        r#"
        Assert(DirectoryExists("/") && !DirectoryExists("capteur.h"));
        Assert(!MakeDir("capteur.h/backup") && !MakeDir("../escape"));
        Assert(MakeDir("données\\a") && DirectoryExists("données") && DirectoryExists("données/a"));
        Assert(SetWorkingDirectory("données/a")==0 && GetWorkingDirectory()=="/données/a/");
        Assert(SetWorkingDirectoryW(L"..")==0 && GetWorkingDirectoryW()==L"/données/");
        Assert(!FileExists("capteur.h") && FileExists("../capteur.h"));
        Assert(SetWorkingDirectory("../absent")<0 && GetWorkingDirectory()=="/données/");
        local string folder=GetTempDirectory();
        local string temp=GetTempFileName();
        Assert(DirectoryExists(folder) && !FileExists(temp));
        Assert(Strstr(temp,folder)==0 && temp!=GetTempFileName());
    "#,
        resources.clone(),
    )
    .unwrap();
    evaluate(
        r#"Assert(!DirectoryExists("données") && GetWorkingDirectory()=="/");"#,
        resources,
    )
    .unwrap();
}

#[test]
fn changes_affect_only_the_virtual_names_and_snapshots_keep_the_previous_order() {
    let r = listing();
    evaluate(
        r#"
        local TFileList before=FindFiles("/", "*.h");
        Assert(RenameFile("capteur.h","autre.txt")<0 && FileExists("capteur.h"));
        Assert(RenameFile("capteur.h","archive/a.h")==0);
        Assert(before.file[0].filename=="capteur.h" && !FileExists("capteur.h"));
        Assert(DeleteFile("archive")<0 && DeleteFile("capteur.h")<0);
        local TFileList now;
        now=FindFiles("archive","*.h");
        Assert(now.filecount==1 && now.file[0].filename=="a.h");
        Assert(DeleteFile("archive/a.h")==0 && !FileExists("archive/a.h"));
        Assert(now.filecount==1 && now.file[0].filename=="a.h");
    "#,
        r.clone(),
    )
    .unwrap();
    evaluate(
        r#"Assert(FileExists("capteur.h") && !FileExists("archive/a.h"));"#,
        r,
    )
    .unwrap();
}

#[test]
fn unknown_or_missing_grants_and_protected_lists_never_access_the_host() {
    let r = Request::new(Language::Template, 0..1);
    evaluate(
        r#"
        local TFileList none=FindFiles("/","*");
        Assert(!DirectoryExists("/home") && !FileExists("unknown") && none.filecount==0);
        Assert(!DirectoryExists("D:\\racine") && SetWorkingDirectory("../../")<0);
    "#,
        r,
    )
    .unwrap();
    for code in [
        r#"local TFileList l=FindFiles("/","*.cpp"); local string s=l.file[1].filename;"#,
        r#"local TFileList l=FindFiles("/","*"); local string s=l.dir[9].dirname;"#,
        r#"local const TFileList l=FindFiles("/","*"); l=FindFiles("/","*.bt");"#,
        r#"local TFileList l=FindFiles("/");"#,
        r#"local TFileList l=FindFiles("/", "*"); l.filecount=0;"#,
        r#"MakeDir();"#,
    ] {
        assert!(evaluate(code, listing()).is_err(), "{code}");
    }
}
