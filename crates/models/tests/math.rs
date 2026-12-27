use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{
        self, EnvValue,
        Language::{self, Pattern, Template},
        Request,
    },
};

fn run(lang: Language, code: &str, data: &[u8]) -> Result<Report, language::Error> {
    let source = Snapshot::bytes([&[255][..], data, &[254]].concat());
    let mut request = Request::new(lang, 1..1 + data.len() as u64);
    std::sync::Arc::make_mut(&mut request.environment).insert("gain".into(), EnvValue::Float(1.25));
    language::evaluate(code, &source, request, &mut |_, _| true)
}

#[test]
fn both_languages_compute_the_same_length_from_float_fields() {
    let data = include_bytes!("../../../examples/models/vecteur.hfv");
    for (lang, code, expected) in [
        (
            Template,
            include_str!("../../../examples/models/vecteur.bt"),
            "Longueur 5.000 mm\n",
        ),
        (
            Pattern,
            include_str!("../../../examples/models/vecteur.hexpat"),
            "Longueur 5.000 mm\nAngle 0.9273 rad\n",
        ),
    ] {
        let r = run(lang, code, data).unwrap();
        assert_eq!(r.variables.output.text, expected);
        assert_eq!(r.root.children[0].range, 1..5);
        assert_eq!(r.root.children[1].range, 5..9);
        let value = r
            .variables
            .locals
            .iter()
            .find(|l| l.path == "longueur")
            .unwrap();
        assert_eq!(value.text.as_deref(), Some("5"));
    }
}

#[test]
fn real_parameters_references_scientific_notation_and_explicit_integer_conversion() {
    let r = run(
        Template,
        r#"
        double scale(double &value, double factor = 1.25e1) {
            value *= factor;
            return value;
        }
        local double n = .2;
        local double total = scale(n);
        local int entier = (int)total;
        local double other = (double)entier / 4;
        Printf("%.2f %08.2f %.1e %.1E %d %.3f",n,-total,1.25e-2,2.0e2,entier,other);
        ubyte value;
    "#,
        &[42],
    )
    .unwrap();
    assert_eq!(
        r.variables.output.text,
        "2.50 -0002.50 1.3e-02 2.0E+02 2 0.500"
    );
    assert_eq!(r.root.children[0].integer, Some(42));
}

#[test]
fn all_real_math_builtins_accept_their_documented_arities() {
    let functions = [
        ("floor", "-1.25", -2.0),
        ("ceil", "-1.25", -1.0),
        ("round", "-1.5", -2.0),
        ("trunc", "1.9", 1.0),
        ("log10", "100", 2.0),
        ("log2", "8", 3.0),
        ("ln", "1", 0.0),
        ("fmod", "5.5, 2", 1.5),
        ("pow", "2, 3", 8.0),
        ("exp", "0", 1.0),
        ("sqrt", "6.25", 2.5),
        ("cbrt", "-8", -2.0),
        ("sin", "0", 0.0),
        ("cos", "0", 1.0),
        ("tan", "0", 0.0),
        ("asin", "0", 0.0),
        ("acos", "1", 0.0),
        ("atan", "0", 0.0),
        ("atan2", "1,0", std::f64::consts::FRAC_PI_2),
        ("sinh", "0", 0.0),
        ("cosh", "0", 1.0),
        ("tanh", "0", 0.0),
        ("asinh", "0", 0.0),
        ("acosh", "1", 0.0),
        ("atanh", "0", 0.0),
    ];
    for (name, args, expected) in functions {
        let code = format!(
            r#"u8 a @ 0; builtin::std::print("{{}}", builtin::std::math::{name}({args}));"#
        );
        let r = run(Pattern, &code, &[5]).unwrap();
        let actual = r.variables.output.text.trim().parse::<f64>().unwrap();
        assert!((actual - expected).abs() < 1e-12, "{name} = {actual}");
    }
    let r=run(Template,r#"
        Printf("%.1f %.1f %.1f %.1f %.1f %.1f %.1f ",Abs(-.5),Ceil(1.5),Cos(0),Exp(0),Floor(2.5),Log(1),Log10(100));
        Printf("%.1f %.1f %.1f %.1f %.1f %.1f",Max(1,2),Min(1,2),Pow(2,3),Sin(0),Sqrt(9),Tan(0));
        ubyte value;
    "#,&[1]).unwrap();
    assert_eq!(
        r.variables.output.text,
        "0.5 2.0 1.0 1.0 2.0 0.0 2.0 2.0 1.0 8.0 0.0 3.0 0.0"
    );
}

#[test]
fn decimal_fields_preserve_the_cursor_and_read_each_precision_in_both_orders() {
    for big in [true, false] {
        let parts = [
            0x3e00u16.to_le_bytes().to_vec(),
            (-2.25f32).to_le_bytes().to_vec(),
            3.75f64.to_le_bytes().to_vec(),
        ];
        let bytes: Vec<_> = parts
            .into_iter()
            .flat_map(|mut v| {
                if big {
                    v.reverse();
                }
                v
            })
            .collect();
        let start = if big {
            "BigEndian();"
        } else {
            "LittleEndian();"
        };
        let code = format!(
            r#"{start}
            Printf("%.2f %.2f %.2f %d ", ReadHFloat(),ReadFloat(2),ReadDouble(6),FTell());
            hfloat h; float f; double d;
            Printf("%.2f %.2f %.2f %d",h,f,d,FTell());
        "#
        );
        let r = run(Template, &code, &bytes).unwrap();
        assert_eq!(
            r.variables.output.text,
            "1.50 -2.25 3.75 0 1.50 -2.25 3.75 14"
        );
    }
}

#[test]
fn integer_paths_stay_exact_and_lazy_branches_skip_invalid_real_operations() {
    let r = run(
        Pattern,
        r#"
        u8 a @ 0;
        auto gain = builtin::std::env("gain");
        auto v = gain * builtin::std::string::parse_float("2.5");
        builtin::std::print("{} {:.3f} {} {} {} {}",9007199254740993+2,v,
            1 ? .5 : builtin::std::math::sqrt(-1), 0 && (1.0/0), 5/2, 5/2.0);
    "#,
        &[42],
    )
    .unwrap();
    assert_eq!(
        r.variables.output.text,
        "9007199254740995 3.125 0.5 0 2 2.5\n"
    );
    let r = run(
        Template,
        r#"ubyte v; Printf("%.2f %.1f", Atof("-12.5"), Atof("abc"));"#,
        &[1],
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "-12.50 0.0");
}

#[test]
fn accumulation_stays_inside_the_selection_and_the_requested_computed_section() {
    let r = run(
        Pattern,
        r#"
        u8 v[4] @ 0;
        auto id = builtin::std::mem::create_section("tmp");
        builtin::std::mem::set_section_size(id, 4);
        builtin::std::mem::copy_to_section(0, 0, id, 0, 4);
        builtin::std::print("{} {} {}",
            builtin::std::math::accumulate(0,4,1,0),
            builtin::std::math::accumulate(0,4,2,0,0,1),
            builtin::std::math::accumulate(0,4,2,id,4,2));
        builtin::std::print("{} {} {}",
            builtin::std::math::accumulate(1,3,1,0,1),
            builtin::std::math::accumulate(1,3,1,0,2),
            builtin::std::math::accumulate(1,3,1,0,3));
    "#,
        &[1, 2, 3, 4],
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "10 1030 1027\n0 0 0\n");
}

#[test]
fn invalid_domains_ranges_and_conversions_never_leak_a_partial_result() {
    for bad in [
        "sqrt(-1)",
        "log10(0)",
        "asin(2)",
        "atanh(1)",
        "exp(1e9)",
        "fmod(1,0)",
        "atan2(0)",
        "pow(1,2,3)",
        "accumulate(0,1,0,0)",
        "accumulate(0,1,2,0)",
        "accumulate(0,2,1,0)",
        "accumulate(0,1,1,0,2)",
        "accumulate(0,1,1,0,0,7)",
    ] {
        let code = format!("u8 a @ 0;\nauto n = builtin::std::math::{bad};");
        let err = run(Pattern, &code, &[0]).unwrap_err();
        assert_eq!(err.line, 2, "{bad} · {err}");
    }
    for bad in [
        "u8 a[1.2] @ 0;",
        "u8 a @ 0.5;",
        "u8 a @ 0; auto x = 1e500;",
        "u8 a @ 0; auto x = 2.5 & 1;",
    ] {
        assert!(run(Pattern, bad, &[0]).is_err(), "{bad}");
    }
}

#[test]
fn template_trigonometry_uses_degrees_and_patterns_use_radians() {
    let code = r#"ubyte a; Printf("%.4f %.4f %.4f",Sin(30),Cos(60),Tan(45));"#;
    assert_eq!(
        run(Template, code, &[0]).unwrap().variables.output.text,
        "0.5000 0.5000 1.0000"
    );
    let code =
        r#"u8 a @ 0; builtin::std::print("{:.4f}",builtin::std::math::sin(1.5707963267948966));"#;
    assert_eq!(
        run(Pattern, code, &[0]).unwrap().variables.output.text,
        "1.0000\n"
    );
}

#[test]
fn swapping_bytes_preserves_the_declared_width_and_sign() {
    let r=run(Template,r#"
        ushort first;
        local int v = 0x12345678;
        local short small = 255;
        local float f = 1.25;
        Assert(SwapBytes(ReadUShort(0)) == 0x0104);
        Assert(SwapBytes(SwapBytes(first)) == first);
        Printf("%X %X %d %X %.2f",SwapBytes(first),SwapBytes(v),SwapBytes(small),SwapBytes((ushort)0xabc),SwapBytes((float)SwapBytes(f)));
    "#,&[0x01,0x04]).unwrap();
    assert_eq!(r.variables.output.text, "104 78563412 -256 BC0A 1.25");
}

#[test]
fn simulation_seeds_are_local_and_each_distribution_is_checked() {
    let code = r#"ubyte a;
        SRand(7); local int n=Random(10000); local int m=Random(10000);
        SRand(7); Assert(n==Random(10000)); Assert(m==Random(10000));
        Printf("%d %d %d",n,m,Random(1));"#;
    let first = run(Template, code, &[0]).unwrap().variables.output.text;
    assert!(first.ends_with(" 0"));
    assert_eq!(
        first,
        run(Template, code, &[0]).unwrap().variables.output.text
    );
    for (kind, (a, b)) in [
        ("1", "5"),
        ("0", "1"),
        ("1", "0"),
        ("2", "0.1"),
        ("1", "2"),
        ("0", "1"),
        ("2", "0"),
        ("0", "1"),
        ("2", "3"),
        ("5", "0"),
        ("0", "1"),
        ("0.4", "0"),
        ("4", "0.5"),
        ("4", "0.5"),
        ("0.8", "0"),
        ("2", "0"),
    ]
    .into_iter()
    .enumerate()
    {
        let code = format!(
            r#"u8 a @ 0;
            builtin::std::random::set_seed(124);
            auto n = builtin::std::random::generate({kind},{a},{b});
            builtin::std::random::set_seed(124);
            auto m = builtin::std::random::generate({kind},{a},{b});
            builtin::std::print("{{}} {{}}",n,m);"#
        );
        let r = run(Pattern, &code, &[0]).unwrap();
        let data = r
            .variables
            .output
            .text
            .split_whitespace()
            .map(|s| s.parse::<f64>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(data[0], data[1], "distribution {kind}");
        assert!(data[0].is_finite());
    }
    for bad in [
        "0,9,3", "1,0,0", "9,-1,0", "11,2,0", "12,-1,1", "13,0,1", "14,0,0", "15,-1,0", "16,1,1",
    ] {
        let code = format!("u8 a @ 0; auto n=builtin::std::random::generate({bad});");
        assert!(run(Pattern, &code, &[0]).is_err(), "{bad}");
    }
    assert!(run(Template, "ubyte a; Random(0);", &[0]).is_err());
}
