use hexaforge_core::Snapshot;
use hexaforge_models::language::{self, Language, Request};
use std::time::{SystemTime, UNIX_EPOCH};

fn output(code: &str) -> Result<String, language::Error> {
    let source =
        Snapshot::bytes(include_bytes!("../../../examples/models/horodatage.bin").to_vec());
    let r = language::evaluate(
        code,
        &source,
        Request::new(Language::Pattern, 0..8),
        &mut |_, _| true,
    )?;
    Ok(r.variables.output.text)
}

#[test]
fn leap_day_example_and_local_round_trip() {
    let text = output(include_str!("../../../examples/models/horodatage.hexpat")).unwrap();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("Heure UTC     2024-02-29 12:34:56"));
    assert!(lines.next().unwrap().starts_with("Heure locale  "));
    assert_eq!(lines.next(), Some("Secondes Unix 1709210096"));
}

#[test]
fn packed_date_matches_the_calendar_layout_in_both_byte_orders() {
    for (order, packed) in [
        ("little", "16D02007C0B1F173B3B"),
        ("big", "3B3B171F0B007C02016D000000000000"),
    ] {
        let body = r#"
          u8 first @ 0;
          auto date = builtin::std::time::to_utc(1735689599.75);
          str stamp = builtin::std::time::format("%F %T %j %w",date);
          builtin::std::print("{:X} {}",date,stamp);
          builtin::std::print("{}", builtin::std::time::format("%F",builtin::std::time::to_utc(-1)));
        "#;
        let s = output(&format!("#pragma endian {order}\n{body}")).unwrap();
        assert_eq!(
            s,
            format!("{packed} 2024-12-31 23:59:59 366 2\n1969-12-31\n")
        );
    }
}

#[test]
fn invalid_calendar_text_and_out_of_range_times_have_sentinels() {
    let s = output(r#"
      u8 first @ 0;
      auto date = builtin::std::time::to_utc(0);
      builtin::std::print("{} {}",builtin::std::time::format("%Y",0),builtin::std::time::format("%",date));
      builtin::std::print("{} {}",builtin::std::time::to_utc(u128(-1)),builtin::std::time::to_local(1e40));
      builtin::std::print("{} {}",builtin::std::time::to_epoch(0),builtin::std::time::format("%F",date));
    "#).unwrap();
    assert_eq!(s, "Invalid Invalid\n0 0\n-1 1970-01-01\n");
    for call in [
        "epoch(1)",
        "to_epoch(1.0)",
        "to_local()",
        "format(42,0)",
        "to_utc(1,2)",
        "format(1)",
    ] {
        let code = format!("u8 first @ 0; auto x = builtin::std::time::{call};");
        assert!(output(&code).is_err(), "{call}");
    }
}

#[test]
fn clock_returns_whole_seconds() {
    let now = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let start = now();
    let s =
        output(r#"u8 first @ 0; builtin::std::print("{}",builtin::std::time::epoch());"#).unwrap();
    assert!((start..=now()).contains(&s.trim().parse::<u64>().unwrap()));
}
