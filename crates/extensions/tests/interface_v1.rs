//! A consumer outside the library, with no GUI dependency.
use hexaforge_extensions::v1::*;
use std::{io, sync::Arc};

struct Test;
impl Command for Test {
    fn execute(&self, input: &mut Input<'_>) -> io::Result<Effect> {
        Ok(Effect::Select(
            0..input.argument.parse::<usize>().unwrap_or(1),
        ))
    }
}
impl Renderer for Test {
    fn render(&self, _: &mut Input<'_>) -> io::Result<Image> {
        Ok(Image {
            width: 3,
            height: 2,
            rgba: vec![0; 23],
        })
    }
}
impl View for Test {
    fn build(&self, _: &mut Input<'_>) -> io::Result<Table> {
        Ok(Table {
            columns: vec!["A".into(), "B".into()],
            rows: vec![vec!["1".into()]],
        })
    }
}
fn command(id: &'static str) -> Entry {
    Entry {
        id,
        label: "Premier octet",
        argument: Some("Longueur"),
        description: "Sélection",
        feature: Feature::Command(Arc::new(Test)),
    }
}
fn sample(entries: Vec<Entry>) -> Module {
    Module {
        id: "sample",
        api: API,
        entries,
    }
}
#[test]
fn rejects_major_and_future_minor_versions_and_duplicate_identifiers_atomically() {
    let mut registry = Registry::default();
    for version in [
        Version { major: 0, minor: 0 },
        Version {
            major: 1,
            minor: API.minor + 1,
        },
        Version { major: 2, minor: 0 },
    ] {
        let mut m = sample(vec![command("first")]);
        m.api = version;
        assert!(registry.register(m).is_err());
    }
    for key in ["First", "bad..id", "not a key", "-id", ""] {
        assert!(registry.register(sample(vec![command(key)])).is_err());
    }
    assert!(
        registry
            .register(sample(vec![command("first"), command("first")]))
            .is_err()
    );
    assert_eq!(registry.entries().count(), 0);
    registry.register(sample(vec![command("first")])).unwrap();
    let mut another = sample(vec![command("second"), command("first")]);
    another.id = "other";
    assert!(registry.register(another).is_err());
    assert!(registry.get("second").is_none());
    assert!(registry.get("first").is_some());
    assert_eq!(registry.modules().len(), 1);
}

fn invoke(entry: &Entry, data: &[u8], argument: &str) -> io::Result<Output> {
    entry.run(
        Input {
            bytes: data,
            offset: 12,
            big_endian: false,
            argument,
            progress: &mut |_, _| true,
        },
        Direction::Encode,
    )
}
#[test]
fn host_checks_offsets_ranges_images_tables_input_limits_and_cancellation() {
    let mut entry = command("test");
    assert_eq!(
        invoke(&entry, &[1], "1").unwrap(),
        Output::Effect(Effect::Select(0..1))
    );
    assert!(invoke(&entry, &[1], "2").is_err());
    assert!(invoke(&entry, &[1], "0").is_err());
    assert!(invoke(&entry, &vec![0; MAX_INPUT + 1], "1").is_err());
    assert!(invoke(&entry, &[1], &"x".repeat(MAX_ARGUMENT + 1)).is_err());
    let mut stop = |_, _| false;
    let input = Input {
        bytes: &[1],
        offset: 0,
        big_endian: false,
        argument: "",
        progress: &mut stop,
    };
    assert_eq!(
        entry.run(input, Direction::Encode).unwrap_err().kind(),
        io::ErrorKind::Interrupted
    );
    let input = Input {
        bytes: &[1],
        offset: u64::MAX,
        big_endian: false,
        argument: "",
        progress: &mut |_, _| true,
    };
    assert!(entry.run(input, Direction::Encode).is_err());
    entry.feature = Feature::Renderer(Arc::new(Test));
    assert!(invoke(&entry, &[1], "").is_err());
    entry.feature = Feature::View(Arc::new(Test));
    assert!(invoke(&entry, &[1], "").is_err());
}
