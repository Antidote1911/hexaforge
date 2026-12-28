//! Values explicitly supplied to a pattern. There is no process environment fallback.
use super::{Error, Result};
use hexaforge_core::language::tr;
use std::collections::BTreeMap;

pub type Environment = BTreeMap<String, EnvValue>;

#[derive(Debug, Clone, PartialEq)]
pub enum EnvValue {
    Integer(i128),
    Unsigned(u128),
    Float(f64),
    Boolean(bool),
    Text(String),
    /// Opaque Pattern strings with bytes that need not form UTF-8.
    Bytes(std::sync::Arc<[u8]>),
}

impl std::fmt::Display for EnvValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Integer(v) => v.fmt(f),
            Self::Unsigned(v) => v.fmt(f),
            Self::Float(v) => v.fmt(f),
            Self::Boolean(v) => v.fmt(f),
            Self::Text(v) => v.fmt(f),
            Self::Bytes(v) => {
                for byte in v.iter() {
                    write!(f, "\\x{byte:02X}")?;
                }
                Ok(())
            }
        }
    }
}

impl EnvValue {
    pub(super) fn bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Text(s) => Some(s.as_bytes()),
            Self::Bytes(data) => Some(data),
            _ => None,
        }
    }

    pub(super) fn preview(&self) -> Option<String> {
        match self {
            Self::Text(s) => Some(format!("{s:?}")),
            Self::Bytes(_) => Some(format!("b\"{self}\"")),
            _ => None,
        }
    }
    pub fn validate(&self, name: &str) -> std::result::Result<(), &'static str> {
        if name.trim().is_empty() || name.len() > 64 || name.chars().any(char::is_control) {
            return Err(tr("Nom de variable attendu sur 1 à 64 octets"));
        }
        match self {
            Self::Float(value) if !value.is_finite() => Err(tr("Nombre réel fini attendu")),
            Self::Text(value) if value.len() > 1024 => Err(tr("Texte limité à 1 024 octets")),
            Self::Bytes(_) => Err(tr("Données binaires internes au modèle")),
            _ => Ok(()),
        }
    }

    pub const MAX_ENTRIES: usize = 64;
}

pub(super) fn validate(environment: &Environment) -> Result<()> {
    if environment.len() > EnvValue::MAX_ENTRIES {
        return Err(Error::new(1, tr("Environnement limité à 64 variables")));
    }
    for (name, value) in environment {
        value.validate(name).map_err(|msg| Error::new(1, msg))?;
    }
    Ok(())
}
