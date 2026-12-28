use super::*;
use crate::interface::say;
use crate::interface::tr;
use zip::ZipArchive;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Source {
    #[default]
    BuiltIn,
    Inventory,
    Saved,
    File(PathBuf),
}

impl Source {
    #[cfg(test)]
    pub fn load(&self) -> io::Result<Vec<Entry>> {
        self.load_in(&Roots {
            profile: PathBuf::new(),
            other: vec![],
        })
    }

    pub fn load_in(&self, roots: &Roots) -> io::Result<Vec<Entry>> {
        match self {
            Self::BuiltIn => examples(),
            Self::Inventory => inventory::entries(roots),
            Self::Saved => watch::cached(roots),
            Self::File(path)
                if path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("hflist")) =>
            {
                lists::catalogue(path)
            }
            Self::File(path)
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("xml")) =>
            {
                let bytes = read_file(path, MAX_MANIFEST)?;
                let text = std::str::from_utf8(&bytes)
                    .map_err(|_| invalid(tr("Catalogue XML UTF-8 attendu")))?;
                let zip = path.with_extension("zip");
                let archive = zip
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= MAX_SOURCE)
                    .then(|| Arc::from(zip));
                legacy::parse(text, archive)
            }
            Self::File(path) => package(path),
        }
    }
}

fn examples() -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    macro_rules! add {
        ($kind:ident, $name:literal,$category:literal,$description:literal $(,$masks:literal,$magic:literal)?) => {{
            let key = Key{kind:Kind::$kind,filename:Path::new($name).file_name().unwrap().to_string_lossy().into_owned()};
            key.check()?;
            let bytes=include_bytes!(concat!("../../../../examples/",$name));
            let info = Info{
                version:"1.0".into(),date:"2026-12-27".into(),authors:"HexaForge".into(),
                category:tr($category).into(),description:tr($description).into(),
                $(masks:$masks.into(),signature:$magic.into(),)?
                ..Info::default()
            };
            let release = Release{info,digest:digest(bytes,Algorithm::Sha256)?,payload:Payload::Embedded(bytes)};
            entries.push(Entry{key,releases:vec![release]});
        }};
    }
    add!(
        Model,
        "models/bitmap.bt",
        "Image",
        "En-têtes BMP et DIB · Binary Template",
        "*.bmp, *.dib",
        "42 4D"
    );
    add!(
        Model,
        "models/bitmap.hexpat",
        "Image",
        "En-têtes BMP et DIB · Pattern Language",
        "*.bmp",
        "42 4D"
    );
    add!(
        Model,
        "models/mesures.hexpat",
        "Mesures",
        "Enregistrements de largeur variable"
    );
    add!(
        Model,
        "models/mesures.bt",
        "Mesures",
        "Lecture de mesures et contrôle du nombre"
    );
    add!(
        Model,
        "models/choix.hexpat",
        "Mesures",
        "Choix du format selon deux champs"
    );
    add!(
        Model,
        "models/lecture-optionnelle.hexpat",
        "Mesures",
        "Lecture facultative de la précision"
    );
    add!(
        Model,
        "models/directives.hexpat",
        "Encodage",
        "Nom UTF-16 et ordre des bits"
    );
    add!(
        Model,
        "models/arguments.hexpat",
        "Console",
        "Liste d’arguments et formatage"
    );
    add!(
        Model,
        "models/parametres.hexpat",
        "Mesures",
        "Entrées et sorties pour le graphe"
    );
    add!(
        Model,
        "models/series.hexpat",
        "Mesures",
        "Courbe, nuage de points et signal numérique"
    );
    add!(
        Model,
        "models/coordonnees.bt",
        "Géographie",
        "Coordonnées décimales et entières"
    );
    add!(
        Model,
        "models/maillage.bt",
        "Image",
        "Sommets, normales, texture et triangles"
    );
    add!(
        Model,
        "models/medias.bt",
        "Image",
        "Horodatage, image et audio PCM"
    );
    add!(
        Node,
        "graphes/lecture.hexnode",
        "Graphe",
        "Lire huit octets de la sélection"
    );
    add!(
        Node,
        "graphes/sortie.hexnode",
        "Graphe",
        "Lire une sortie entière d’un modèle"
    );
    add!(
        Constants,
        "constantes/formats.json",
        "Identification",
        "Signatures de formats de fichiers"
    );
    add!(
        Yara,
        "classification/formats.yar",
        "Identification",
        "Règles de classification locales"
    );
    Ok(entries)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    resources: Vec<Item>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    kind: Kind,
    filename: String,
    sha256: String,
    info: Info,
}

pub(super) fn manifest(key: &Key, sha256: &str, info: Info) -> io::Result<String> {
    let item = Item {
        kind: key.kind,
        filename: key.filename.clone(),
        sha256: sha256.to_owned(),
        info,
    };
    Ok(serde_json::to_string_pretty(&Manifest {
        format: 1,
        resources: vec![item],
    })?)
}

fn open_zip(path: &Path) -> io::Result<ZipArchive<fs::File>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > MAX_SOURCE {
        return Err(invalid(tr(
            "Archive ordinaire de 32 Mio au maximum attendue",
        )));
    }
    let zip = ZipArchive::new(fs::File::open(path)?)?;
    if zip.len() > MAX_VERSIONS + 1 {
        return Err(invalid(tr("Trop de fichiers dans l’archive")));
    }
    Ok(zip)
}

fn package(path: &Path) -> io::Result<Vec<Entry>> {
    members(open_zip(path)?, Some(Arc::from(path)))
}

pub(super) fn checked_package(bytes: &[u8]) -> io::Result<Vec<Entry>> {
    members(ZipArchive::new(io::Cursor::new(bytes))?, None)
}

fn members<R: Read + io::Seek>(
    mut zip: ZipArchive<R>,
    path: Option<Arc<Path>>,
) -> io::Result<Vec<Entry>> {
    if zip.len() > MAX_VERSIONS + 1 {
        return Err(invalid(tr("Trop de fichiers dans l’archive")));
    }
    let data = read_limited(zip.by_name("catalogue.json")?, MAX_MANIFEST)?;
    let manifest: Manifest = serde_json::from_slice(&data)?;
    if manifest.format != 1 || manifest.resources.is_empty() || manifest.resources.len() > MAX_ITEMS
    {
        return Err(invalid(tr(
            "Version ou nombre de ressources du paquet incorrect",
        )));
    }
    let mut decoded = 0;
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();
    for item in manifest.resources {
        let key = Key {
            kind: item.kind,
            filename: item.filename,
        };
        key.check()?;
        let member = format!("files/{}/{}", key.kind.folder(), key.filename);
        if !seen.insert(member.to_ascii_lowercase())
            || item.info.version.trim().is_empty()
            || item.info.version.len() > 100
            || item.info.permissions.len() > 32
            || item.sha256.len() != 64
            || !item.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(invalid(say!(
                "Entrée de paquet incorrecte ou en double · {}" => "Invalid or duplicate package entry · {}",
                key.filename
            )));
        }
        let file = zip.by_name(&member)?;
        if !file.is_file() || file.is_symlink() || file.size() > key.kind.limit() {
            return Err(invalid(say!(
                "Ressource incorrecte ou trop grande · {}" => "Resource is invalid or too large · {}",
                key.filename
            )));
        }
        let release = Release {
            info: item.info,
            digest: item.sha256.to_ascii_lowercase(),
            payload: if let Some(path) = &path {
                Payload::Archive {
                    path: path.clone(),
                    member,
                }
            } else {
                // Verify every attachment before replacing a usable offline copy.
                let bytes = read_limited(file, key.kind.limit())?;
                decoded += bytes.len() as u64;
                if decoded > 64 << 20
                    || digest(&bytes, Algorithm::Sha256)? != item.sha256.to_ascii_lowercase()
                {
                    return Err(invalid(tr(
                        "Empreinte incorrecte ou paquet décompressé supérieur à 64 Mio",
                    )));
                }
                Payload::Attached(bytes.into())
            },
        };
        entries.push(Entry {
            key,
            releases: vec![release],
        });
    }
    Ok(entries)
}

impl Release {
    pub fn read(&self, kind: Kind) -> io::Result<Vec<u8>> {
        let bytes = match &self.payload {
            Payload::Embedded(bytes) => bytes.to_vec(),
            Payload::Attached(bytes) => bytes.to_vec(),
            Payload::Archive { path, member } => {
                let mut zip = open_zip(path)?;
                let input = zip.by_name(member)?;
                if !input.is_file() || input.is_symlink() {
                    return Err(invalid(tr("Fichier ordinaire requis dans le paquet")));
                }
                read_limited(input, kind.limit())?
            }
            _ => {
                return Err(invalid(tr(
                    "Fichier complet indisponible pour cette version",
                )));
            }
        };
        let alg = if self.digest.len() == 40 {
            Algorithm::Sha1
        } else {
            Algorithm::Sha256
        };
        if digest(&bytes, alg)? != self.digest {
            return Err(invalid(tr(
                "Empreinte différente du manifeste, installation annulée",
            )));
        }
        Ok(bytes)
    }
}
