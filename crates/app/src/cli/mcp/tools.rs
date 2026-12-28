use crate::interface::tr;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy)]
pub(super) enum Tool {
    Open,
    List,
    Select,
    Read,
    Run,
    Console,
    Patterns,
}

impl Tool {
    pub const ALL: [Self; 7] = [
        Self::Open,
        Self::List,
        Self::Select,
        Self::Read,
        Self::Run,
        Self::Console,
        Self::Patterns,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open_file",
            Self::List => "list_open_data_sources",
            Self::Select => "select_data_source",
            Self::Read => "read_data",
            Self::Run => "execute_pattern_code",
            Self::Console => "get_pattern_console_content",
            Self::Patterns => "get_patterns",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Open => {
                tr("Sélectionner un fichier partagé par son chemin exact fourni au lancement.")
            }
            Self::List => {
                tr("Lister les sources ouvertes en lecture seule et leur droit d’exécution.")
            }
            Self::Select => tr("Choisir la source active par son identifiant."),
            Self::Read => {
                tr("Lire au maximum 65 536 octets à une adresse physique. Résultat en Base64.")
            }
            Self::Run => {
                tr("Interpréter un modèle Pattern autonome sur la source active autorisée.")
            }
            Self::Console => tr("Lire la console de la dernière évaluation de cette source."),
            Self::Patterns => {
                tr("Consulter les champs de la dernière évaluation réussie de cette source.")
            }
        }
    }

    fn arguments(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Open => &[("file_path", "string")],
            Self::Select => &[("handle", "integer")],
            Self::Read => &[("address", "integer"), ("size", "integer")],
            Self::Run => &[("source_code", "string")],
            _ => &[],
        }
    }

    pub fn valid(self, args: &Value) -> bool {
        args.as_object()
            .is_some_and(|map| map.len() == self.arguments().len())
            && self.arguments().iter().all(|&(key, ty)| match ty {
                "integer" => args[key].is_u64(),
                _ => args[key].is_string(),
            })
    }

    pub fn schema(self) -> Value {
        let mut properties = Map::new();
        let mut required = vec![];
        for &(name, ty) in self.arguments() {
            let mut field = json!({"type":ty});
            if ty == "integer" {
                field["minimum"] = json!(0);
            }
            if name == "size" {
                field["maximum"] = json!(65536);
            }
            properties.insert(name.to_owned(), field);
            required.push(name);
        }
        json!({"name":self.name(),"description":self.description(),
            "inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}})
    }
}
