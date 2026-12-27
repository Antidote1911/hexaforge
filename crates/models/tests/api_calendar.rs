use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes(data.to_vec()),
        Request::new(Language::Template, 0..data.len() as u64),
        &mut |_, _| true,
    )
}
fn check(code: &str) {
    run(&format!("{code} ubyte sentinel;"), &[0]).unwrap();
}

#[test]
fn station_preserves_the_utc_value_in_three_encodings() {
    let report = run(
        include_str!("../../../examples/models/dates.bt"),
        include_bytes!("../../../examples/models/horodatage.bin"),
    )
    .unwrap();
    assert_eq!(report.root.children.len(), 1);
    assert_eq!(
        report.variables.output.text,
        "Relevé UTC   2024-02-29 à 12:34:56\nFormat DOS   29/02/2024 à 12:34:56\nFILETIME     Thursday 29 February 2024 12:34:56 PM\n"
    );
}

#[test]
fn current_clock_uses_the_same_masks_as_default_getters() {
    check(
        r#"
        Assert(GetDefaultDateFormat()=="MM/dd/yyyy");
        Assert(GetDefaultTimeFormat()=="hh:mm:ss");
        Assert(GetDefaultDateTimeFormat()==GetDefaultDateFormat()+" "+GetDefaultTimeFormat());
        Assert(Strlen(GetCurrentDate())==10 && Strlen(GetCurrentTime())==8);
        Assert(Strlen(GetCurrentDateTime())==19);
        Assert(GetCurrentTime("'AP' % é")=="AP % é");
        local time64_t stamp;
        local string mask="yyyyMMdd'T'hhmmss.zzz";
        local string now=GetCurrentDateTime(mask);
        Assert(StringToTime64T(now, stamp, mask)==0);
        Assert(Time64TToString(stamp, "yyyyMMdd'T'hhmmss")==SubStr(now,0,15));
    "#,
    );
}

#[test]
fn seconds_are_signed_and_a_failed_parse_never_overwrites_the_destination() {
    check(
        r#"
        local time_t narrow;
        Assert(StringToTimeT("12/31/1969 23:59:59", narrow)==0 && narrow==-1);
        Assert(TimeTToString(narrow)=="12/31/1969 23:59:59");
        Assert(StringToTimeT("01/19/2038 03:14:08", narrow)<0 && narrow==-1);
        Assert(StringToTimeT("02/29/2023 18:02:09", narrow)<0 && narrow==-1);
        Assert(StringToTimeT("12/31/1969 23:59:60", narrow)<0 && narrow==-1);
        local time64_t large;
        Assert(StringToTime64T("01/19/2038 03:14:08", large)==0 && large==2147483648);
        Assert(StringToTime64T("01/19/2038 03:14:08!", large)<0 && large==2147483648);
    "#,
    );
}

#[test]
fn clock_modes_named_dates_quoted_literals_and_fractional_seconds() {
    check(
        r#"
        local FILETIME ft;
        local string mask="ddd, d MMM yyyy 'à' h:m:s.z ap";
        local string start="Thu, 1 Jan 1970 à 12:0:0.7 am";
        Assert(StringToFileTime(start,ft,mask)==0 && ft==116444736000070000);
        Assert(FileTimeToString(ft,mask)==start);
        Assert(FileTimeToString(ft,"MM/dd/yy hh:mm:ss.zzz AP")=="01/01/70 12:00:00.007 AM");
        Assert(StringToFileTime("Wed, 1 Jan 1970 à 12:0:0.7 am",ft,mask)<0);
        Assert(StringToFileTime("12/31/1600 23:59:59",ft)<0 && ft==116444736000070000);
        Assert(StringToFileTime("01/01/1601 00:00:00",ft)==0 && ft==0);
        Assert(StringToFileTime("Thursday 29 February 2024 12 PM",ft,"dddd d MMMM yyyy hh AP")==0);
        Assert(FileTimeToString(ft,"d/M/yyyy hh:mm:ss")=="29/2/2024 12:00:00");
    "#,
    );
}

#[test]
fn dos_year_boundaries_two_second_resolution_and_references() {
    check(
        r#"
        int save(DOSDATE &day) { return StringToDosDate("12/31/2107", day); }
        local DOSDATE day;
        local DOSTIME clock;
        Assert(StringToDosDate("01/01/1980",day)==0 && day==33);
        Assert(save(day)==0 && DosDateToString(day)=="12/31/2107");
        Assert(StringToDosDate("01/01/2108",day)<0 && DosDateToString(day)=="12/31/2107");
        Assert(StringToDosDate("12/31/1979",day)<0);
        Assert(StringToDosTime("23:59:59",clock)==0 && DosTimeToString(clock)=="23:59:58");
        Assert(StringToDosTime("24:00:00",clock)<0 && DosTimeToString(clock)=="23:59:58");
    "#,
    );
}

#[test]
fn mapped_and_local_ole_values_use_absolute_fractions_before_the_epoch() {
    run(
        r#"
        BigEndian();
        OLETIME input;
        local OLETIME result;
        Assert(OleTimeToString(input)=="12/29/1899 06:00:00");
        Assert(StringToOleTime(OleTimeToString(input),result)==0 && result==-1.25);
        Assert(StringToOleTime("12/30/1899 12:00:00",result)==0 && result==0.5);
        Assert(StringToOleTime("31/12/1899 23:59:59.999",result,"dd/MM/yyyy hh:mm:ss.zzz")==0);
        Assert(OleTimeToString(result,"hh:mm:ss.zzz")=="23:59:59.999");
    "#,
        &(-1.25f64).to_be_bytes(),
    )
    .unwrap();
}

#[test]
fn wrong_types_constants_mapped_fields_and_unbounded_masks_are_rejected() {
    for s in [
        r#"local int x; StringToTimeT("01/01/1970 00:00:00",x);"#,
        r#"local const DOSDATE x=33; StringToDosDate("01/01/1980",x);"#,
        r#"DOSDATE x; StringToDosDate("01/01/1980",x);"#,
        r#"local string s=GetDefaultTimeFormat("hh");"#,
        r#"local string s=GetCurrentDate("'abc");"#,
        r#"local string s=DosDateToString(0);"#,
        r#"local string s=TimeTToString(2147483648);"#,
        &format!("local string s=GetCurrentDate(\"{}\");", "M".repeat(1025)),
    ] {
        assert!(
            run(&format!("{s} ubyte sentinel;"), &[0; 16]).is_err(),
            "{s}"
        );
    }
}
