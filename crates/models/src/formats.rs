use super::{Field, Reader, Ty::*, invalid};
use std::io;

const LIMIT: usize = 256;
fn word(data: &[u8], i: usize) -> u64 {
    u16::from_le_bytes(data[i..i + 2].try_into().unwrap()) as u64
}
fn dword(data: &[u8], i: usize) -> u64 {
    u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as u64
}

pub(super) fn bmp(src: &Reader<'_>, root: &mut Field) -> io::Result<()> {
    let b = src.base;
    let data = src.bytes(b, 18)?;
    if !data.starts_with(b"BM") {
        return Err(invalid("Signature BMP absente"));
    }
    let mut file = src.header(
        "Fichier",
        b,
        &[
            ("Signature", Code(2), "Identifiant du bitmap"),
            ("Taille", U32, "Longueur déclarée du fichier"),
            ("Réservé 1", U16, "Normalement nul"),
            ("Réservé 2", U16, "Normalement nul"),
            ("Pixels", U32, "Décalage des pixels depuis le début du BMP"),
        ],
    )?;
    if dword(&data, 2) != src.len() {
        file.children[1].diagnostic =
            Some("La taille déclarée diffère de la plage analysée".into());
    }
    root.children.push(file);
    let dib_size = dword(&data, 14);
    let dib_end = src.checked_end(b + 14, dib_size)?;
    let mut dib = match dib_size {
        12 => src.header(
            "DIB",
            b + 14,
            &[
                ("Taille", U32, "En-tête BITMAPCOREHEADER"),
                ("Largeur", U16, "Pixels par ligne"),
                ("Hauteur", U16, "Nombre de lignes"),
                ("Plans", U16, "Nombre de plans"),
                ("Profondeur", U16, "Bits par pixel"),
            ],
        )?,
        40.. => src.header(
            "DIB",
            b + 14,
            &[
                ("Taille", U32, "Longueur de l’en-tête DIB"),
                ("Largeur", I32, "Pixels par ligne"),
                (
                    "Hauteur",
                    I32,
                    "Une hauteur négative indique un stockage de haut en bas",
                ),
                ("Plans", U16, "Nombre de plans"),
                ("Profondeur", U16, "Bits par pixel"),
                ("Compression", U32, "Algorithme de compression"),
                ("Taille image", U32, "Taille déclarée des données image"),
                ("Densité X", I32, "Pixels par mètre"),
                ("Densité Y", I32, "Pixels par mètre"),
                ("Couleurs", U32, "Nombre d’entrées de palette"),
                ("Importantes", U32, "Couleurs importantes"),
            ],
        )?,
        _ => return Err(invalid("En-tête DIB non pris en charge")),
    };
    dib.blob("Extension", dib.range.end..dib_end);
    dib.range.end = dib_end;
    root.children.push(dib);
    let pixels = src.checked_end(b, dword(&data, 10))?;
    if pixels < dib_end {
        return Err(invalid("Les pixels chevauchent l’en-tête DIB"));
    }
    root.blob("Palette et masques", dib_end..pixels);
    root.blob("Pixels", pixels..src.end);
    Ok(())
}

pub(super) fn wave(src: &Reader<'_>, root: &mut Field) -> io::Result<()> {
    let b = src.base;
    let data = src.bytes(b, 12)?;
    if &data[..4] != b"RIFF" || &data[8..] != b"WAVE" {
        return Err(invalid("Signature RIFF/WAVE absente"));
    }
    root.children.push(src.header(
        "RIFF",
        b,
        &[
            ("Identifiant", Code(4), "Conteneur RIFF"),
            (
                "Taille",
                U32,
                "Taille du bloc sans les huit premiers octets",
            ),
            ("Type", Code(4), "Format de la ressource"),
        ],
    )?);
    let end = src.checked_end(b + 8, dword(&data, 4))?;
    let mut pos = b + 12;
    if end < pos {
        return Err(invalid("Longueur RIFF invalide"));
    }
    while pos < end {
        if root.children.len() > LIMIT {
            root.diagnostic = Some(format!("Vue limitée aux {LIMIT} premiers blocs"));
            break;
        }
        if end - pos < 8 {
            return Err(invalid("En-tête de bloc RIFF tronqué"));
        }
        let data = src.bytes(pos, 8)?;
        let size = dword(&data, 4);
        let id = &data[0..4];
        let body = pos + 8;
        let next = src.checked_end(body, size + size % 2)?;
        if next > end {
            return Err(invalid("Bloc hors du conteneur RIFF"));
        }
        let name = format!(
            "{} [{}]",
            String::from_utf8_lossy(id).trim(),
            root.children.len()
        );
        let mut group = src.header(
            name,
            pos,
            &[
                ("Identifiant", Code(4), "Type de bloc"),
                ("Taille", U32, "Octets utiles sans alignement"),
            ],
        )?;
        group.range.end = next;
        if id == b"fmt " && size >= 16 {
            let fields = src.header(
                "Format",
                body,
                &[
                    ("Codage", U16, "1 pour PCM, 3 pour des flottants IEEE"),
                    ("Canaux", U16, "Nombre de canaux audio"),
                    ("Fréquence", U32, "Échantillons par seconde"),
                    ("Débit", U32, "Octets par seconde"),
                    ("Alignement", U16, "Octets par trame"),
                    ("Profondeur", U16, "Bits par échantillon"),
                ],
            )?;
            group.children.push(fields);
            group.blob("Extension", body + 16..body + size);
        } else {
            if id == b"fmt " {
                group.diagnostic = Some("Bloc de format incomplet".into());
            }
            group.blob("Données", body..body + size);
        }
        group.blob("Alignement", body + size..next);
        root.children.push(group);
        pos = next;
    }
    root.blob("Après RIFF", end..src.end);
    Ok(())
}

pub(super) fn zip(src: &Reader<'_>, root: &mut Field) -> io::Result<()> {
    let tail = src.len().min(65557);
    let data = src.bytes(src.end - tail, tail)?;
    let eocd = data
        .windows(22)
        .enumerate()
        .rev()
        .find(|(i, w)| w.starts_with(b"PK\x05\x06") && *i + 22 + word(w, 20) as usize == data.len())
        .map(|(i, _)| i)
        .ok_or_else(|| invalid("Fin de répertoire ZIP absente ou tronquée"))?;
    let footer = &data[eocd..];
    let footer_at = src.end - tail + eocd as u64;
    let count = word(footer, 10);
    if word(footer, 4) != 0 || word(footer, 6) != 0 || word(footer, 8) != count {
        return Err(invalid("Archive multidisque non prise en charge"));
    }
    if count == 65535
        || dword(footer, 12) == u32::MAX as u64
        || dword(footer, 16) == u32::MAX as u64
    {
        return Err(invalid("Répertoire ZIP64 non pris en charge"));
    }
    let dir = src.checked_end(src.base, dword(footer, 16))?;
    let dir_end = src.checked_end(dir, dword(footer, 12))?;
    if dir_end > footer_at {
        return Err(invalid("Répertoire ZIP hors limites"));
    }
    let mut pos = dir;
    for i in 0..count.min(LIMIT as u64) {
        if dir_end - pos < 46 {
            return Err(invalid("Entrée de répertoire ZIP tronquée"));
        }
        let cd = src.bytes(pos, 46)?;
        if !cd.starts_with(b"PK\x01\x02") {
            return Err(invalid("Signature de répertoire ZIP invalide"));
        }
        let local = src.checked_end(src.base, dword(&cd, 42))?;
        let header = src.bytes(local, 30)?;
        if !header.starts_with(b"PK\x03\x04") {
            return Err(invalid("Signature de fichier ZIP invalide"));
        }
        let name_len = word(&header, 26);
        let extra = word(&header, 28);
        let body = src.checked_end(local + 30, name_len + extra)?;
        let end = src.checked_end(body, dword(&cd, 20))?;
        if end > dir {
            return Err(invalid("Données ZIP hors limites"));
        }
        let name = String::from_utf8_lossy(&src.bytes(local + 30, name_len.min(128))?).into_owned();
        let mut entry = Field::group(format!("[{}] {name}", i + 1), local..end);
        let fields = src.header(
            "En-tête local",
            local,
            &[
                ("Signature", Hex32, "Identifiant d’en-tête local"),
                ("Version", U16, "Version requise"),
                ("Drapeaux", U16, "Options du fichier"),
                ("Méthode", U16, "0 pour le stockage direct, 8 pour Deflate"),
                ("Heure", U16, "Heure DOS"),
                ("Date", U16, "Date DOS"),
                ("CRC32", Hex32, "Somme déclarée"),
                ("Compressé", U32, "Taille compressée déclarée"),
                ("Original", U32, "Taille décompressée déclarée"),
                ("Nom", U16, "Longueur du nom"),
                ("Extra", U16, "Longueur des données complémentaires"),
            ],
        )?;
        entry.children.push(fields);
        if name_len != 0 {
            entry.children.push(Field::new(
                "Nom",
                local + 30..local + 30 + name_len,
                "texte",
                name,
            ));
        }
        entry.blob("Extra", local + 30 + name_len..body);
        entry.blob("Données", body..end);
        root.children.push(entry);
        pos = src.checked_end(pos, 46 + word(&cd, 28) + word(&cd, 30) + word(&cd, 32))?;
        if pos > dir_end {
            return Err(invalid("Longueur d’entrée ZIP invalide"));
        }
    }
    if count > LIMIT as u64 {
        root.diagnostic = Some(format!("{LIMIT} entrées affichées sur {count}"));
    }
    root.blob("Répertoire central", dir..dir_end);
    root.children.push(src.header(
        "Fin du répertoire",
        footer_at,
        &[
            ("Signature", Hex32, "Identifiant de fin"),
            ("Disque", U16, "Numéro de disque"),
            ("Début", U16, "Premier disque du répertoire"),
            ("Entrées locales", U16, "Entrées sur ce disque"),
            ("Entrées", U16, "Nombre total d’entrées"),
            ("Taille", U32, "Longueur du répertoire central"),
            ("Décalage", U32, "Adresse relative du répertoire"),
            ("Commentaire", U16, "Longueur du commentaire"),
        ],
    )?);
    root.blob("Commentaire", footer_at + 22..src.end);
    Ok(())
}
