use super::*;
use crate::cli::tools::text;
use crate::interface::say;
use crate::interface::tr;
use compare::Pair;
use models::Call;
use replace::Rule;

fn legacy_call(raw: &str, script: bool) -> io::Result<Step> {
    let (path, args) = if let Some((name, rest)) = raw.rsplit_once(":(") {
        let args = rest
            .strip_suffix(')')
            .ok_or_else(|| io::Error::other(tr("Parenthèse manquante après les arguments")))?;
        (
            name,
            if args.is_empty() {
                vec![]
            } else {
                args.split(',').map(String::from).collect()
            },
        )
    } else {
        (raw, vec![])
    };
    if path.is_empty()
        || path
            .rsplit_once('@')
            .is_some_and(|(_, s)| s.parse::<usize>().is_ok())
    {
        return Err(io::Error::other(tr(
            "Nom de modèle ou de script attendu sans numéro de ligne",
        )));
    }
    Ok(Step::Model(Call {
        path: path.into(),
        script,
        args,
        bind: None,
        listing: None,
    }))
}
fn condition(raw: &str) -> io::Result<Condition> {
    Ok(match raw {
        "equal" => Condition::Equal(true),
        "different" => Condition::Equal(false),
        "changed" => Condition::Changed(true),
        "unchanged" => Condition::Changed(false),
        "zero" => Condition::Zero(true),
        "nonzero" => Condition::Zero(false),
        _ => return Err(io::Error::other(tr("Condition inconnue · --batch --help"))),
    })
}

pub(super) fn steps(input: &[OsString]) -> io::Result<Vec<Step>> {
    let mut args = input.iter();
    let mut result = Vec::new();
    while let Some(arg) = args.next() {
        let token = arg.to_str().unwrap_or_default();
        let mut next = || {
            args.next().ok_or_else(|| {
                io::Error::other(
                    say!("Argument attendu après {token}" => "Expected an argument after {token}"),
                )
            })
        };
        let step = match token {
            "--open" | "--read-only" => Step::Open(next()?.into(), token == "--read-only"),
            "--new" => Step::New,
            "--text" | "--hex" => Step::Text(token == "--text"),
            "--use" => Step::Use(text(next()?)?.parse::<usize>().map_err(io::Error::other)?),
            "--template" | "--script" => Step::Model(Call {
                path: next()?.into(),
                script: token == "--script",
                args: vec![],
                bind: None,
                listing: None,
            }),
            "--arg" | "--with-template" | "--list-directory" => {
                let Some(Step::Model(call)) = result.last_mut() else {
                    return Err(io::Error::other(say!(
                        "{token} doit suivre un modèle ou un script" => "{token} must follow a template or script"
                    )));
                };
                if token == "--arg" {
                    call.args.push(text(next()?)?.into());
                } else if token == "--list-directory" {
                    if call.listing.replace(next()?.into()).is_some() {
                        return Err(io::Error::other(tr(
                            "Un seul dossier de noms par exécution",
                        )));
                    }
                } else if call.script && call.bind.is_none() {
                    call.bind = Some(next()?.into());
                } else {
                    return Err(io::Error::other(tr(
                        "--with-template accepte un seul modèle par script",
                    )));
                }
                continue;
            }
            "--replace" | "--replace-hex" => Step::Replace(Rule::new(
                text(next()?)?,
                text(next()?)?,
                token == "--replace-hex",
            )?),
            "--all-files" => {
                let Some(Step::Replace(rule)) = result.last_mut() else {
                    return Err(io::Error::other(tr(
                        "--all-files doit suivre un remplacement",
                    )));
                };
                rule.all = true;
                continue;
            }
            "--compare" => Step::Compare(Pair::new(None, next()?.into())),
            "--compare-files" => Step::Compare(Pair::new(Some(next()?.into()), next()?.into())),
            "--require-equal" => Step::RequireEqual,
            "--save" | "-save" => Step::Save(None),
            "--save-as" => Step::Save(Some(next()?.into())),
            "--save-all" | "-saveall" => Step::SaveAll,
            "--close" | "-close" => Step::Close(false),
            "--discard" => Step::Close(true),
            "--exit-if" => Step::Exit(condition(text(next()?)?)?),
            "--exit" | "--exit-no-errors" | "-exit" | "-exitnoerrors" => {
                Step::Exit(Condition::Always)
            }
            s if s.starts_with("-script:") => legacy_call(&s[8..], true)?,
            s if s.starts_with("-template:") => legacy_call(&s[10..], false)?,
            s if s.starts_with("-save:") && s.len() > 6 => Step::Save(Some(s[6..].into())),
            s if s.starts_with("-replace:") => Step::Replace(Rule::legacy(&s[9..])?),
            s if s.starts_with("-compare:") => Step::Compare(Pair::legacy(&s[9..])?),
            s if s.starts_with('-') => {
                return Err(io::Error::other(
                    say!("Étape inconnue · {s}" => "Unknown step · {s}"),
                ));
            }
            _ => Step::Open(arg.into(), false),
        };
        result.push(step);
    }
    for step in &result {
        if let Step::Model(call) = step {
            if call.listing.is_some()
                && !call.script
                && hexaforge_models::language::Language::from_path(&call.path)
                    != Some(hexaforge_models::language::Language::Template)
            {
                return Err(io::Error::other(tr(
                    "--list-directory attend un modèle .bt ou un script .1sc",
                )));
            }
            if call.args.len() > 256 || call.args.iter().map(String::len).sum::<usize>() > 65536 {
                return Err(io::Error::other(tr(
                    "Arguments limités à 256 valeurs et 64 Kio",
                )));
            }
            if call.bind.as_ref().is_some_and(|p| {
                hexaforge_models::language::Language::from_path(p)
                    != Some(hexaforge_models::language::Language::Template)
            }) {
                return Err(io::Error::other(tr(
                    "--with-template attend un fichier .bt",
                )));
            }
        }
    }
    Ok(result)
}
