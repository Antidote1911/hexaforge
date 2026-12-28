use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::structure::Format;
use hexaforge_models::{Field, Report};
use serde_json::Value;

pub(in crate::cli) fn object(field: &Field) -> io::Result<Value> {
    let mut map = serde_json::Map::new();
    for child in &field.children {
        if map.insert(child.name.clone(), value(child)?).is_some() {
            return Err(io::Error::other(say!(
                "Nom répété « {} » · utilisez --metadata pour conserver tous les champs" => "Duplicate name “{}” · use --metadata to keep all fields",
                child.name
            )));
        }
    }
    Ok(Value::Object(map))
}

fn value(f: &Field) -> io::Result<Value> {
    if f.pointer_target.is_some()
        && let [target] = f.children.as_slice()
    {
        return value(target);
    }
    if f.type_name == "Array"
        || f.type_name.ends_with("[0]") && f.value.is_empty()
        || f.type_name != "Object" && f.children.first().is_some_and(|c| c.name == "[0]")
    {
        return f
            .children
            .iter()
            .map(value)
            .collect::<io::Result<Vec<_>>>()
            .map(Value::Array);
    }
    if f.type_name == "Object" || !f.children.is_empty() {
        return object(f);
    }
    if let Some(n) = f.integer {
        return Ok(if f.type_name == "bool" {
            Value::Bool(n != 0)
        } else {
            serde_json::Number::from_i128(n)
                .map_or_else(|| Value::String(n.to_string()), Value::Number)
        });
    }
    if f.type_name == "null" {
        return Ok(Value::Null);
    }
    if matches!(
        f.type_name.as_str(),
        "float" | "double" | "f32" | "f64" | "f16"
    ) && let Ok(number) = f.value.parse::<serde_json::Number>()
    {
        return Ok(Value::Number(number));
    }
    Ok(Value::String(f.value.clone()))
}

fn listing(out: &mut dyn Write, parent: &Field, base: Base, metadata: bool) -> io::Result<()> {
    for f in &parent.children {
        if metadata {
            write!(
                out,
                "0x{:X}\t{}\t{}\t",
                base.display(f.range.start),
                f.range.end - f.range.start,
                f.type_name
            )?;
        }
        writeln!(out, "{} = {}", f.path, f.value)?;
        listing(out, f, base, metadata)?;
    }
    Ok(())
}

pub(super) fn write(
    out: &mut dyn Write,
    report: &Report,
    base: Base,
    name: &str,
    metadata: bool,
) -> io::Result<()> {
    if report.has_pages() {
        return Err(io::Error::other(tr(
            "Champs différés · réduisez le tableau ou la plage pour éviter un export incomplet",
        )));
    }
    match name {
        "default" | "text" => listing(out, &report.root, base, metadata),
        "json" | "yaml" if !metadata => {
            let result = object(&report.root)?;
            if name == "yaml" {
                writeln!(out, "---")?;
            }
            serde_json::to_writer_pretty(&mut *out, &result)?;
            writeln!(out)
        }
        _ => {
            let format = Format::ALL
                .into_iter()
                .find(|f| f.label().eq_ignore_ascii_case(name))
                .ok_or_else(|| {
                    io::Error::other(tr("Format attendu · default, json, yaml, csv, html ou xml"))
                })?;
            format.write(out, report, base, &mut |_, _| true)
        }
    }
}
