use super::{Field, Reader, Ty::*, invalid};
use hexaforge_core::language::tr;
use hexaforge_core::say;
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
        return Err(invalid(tr("Signature BMP absente")));
    }
    let mut file = src.header(
        "Fichier",
        b,
        &[
            ("Signature", Code(2), tr("Identifiant du bitmap")),
            ("Taille", U32, tr("Longueur déclarée du fichier")),
            (tr("Réservé 1"), U16, tr("Normalement nul")),
            (tr("Réservé 2"), U16, tr("Normalement nul")),
            (
                "Pixels",
                U32,
                tr("Décalage des pixels depuis le début du BMP"),
            ),
        ],
    )?;
    if dword(&data, 2) != src.len() {
        file.children[1].diagnostic =
            Some(tr("La taille déclarée diffère de la plage analysée").into());
    }
    root.children.push(file);
    let dib_size = dword(&data, 14);
    let dib_end = src.checked_end(b + 14, dib_size)?;
    let mut dib = match dib_size {
        12 => src.header(
            "DIB",
            b + 14,
            &[
                ("Taille", U32, tr("En-tête BITMAPCOREHEADER")),
                ("Largeur", U16, tr("Pixels par ligne")),
                ("Hauteur", U16, tr("Nombre de lignes")),
                (tr("Plans"), U16, tr("Nombre de plans")),
                (tr("Profondeur"), U16, tr("Bits par pixel")),
            ],
        )?,
        40.. => src.header(
            "DIB",
            b + 14,
            &[
                ("Taille", U32, tr("Longueur de l’en-tête DIB")),
                ("Largeur", I32, tr("Pixels par ligne")),
                (
                    "Hauteur",
                    I32,
                    tr("Une hauteur négative indique un stockage de haut en bas"),
                ),
                (tr("Plans"), U16, tr("Nombre de plans")),
                (tr("Profondeur"), U16, tr("Bits par pixel")),
                ("Compression", U32, tr("Algorithme de compression")),
                (
                    tr("Taille image"),
                    U32,
                    tr("Taille déclarée des données image"),
                ),
                (tr("Densité X"), I32, tr("Pixels par mètre")),
                (tr("Densité Y"), I32, tr("Pixels par mètre")),
                ("Couleurs", U32, tr("Nombre d’entrées de palette")),
                (tr("Importantes"), U32, tr("Couleurs importantes")),
            ],
        )?,
        _ => return Err(invalid(tr("En-tête DIB non pris en charge"))),
    };
    dib.blob("Extension", dib.range.end..dib_end);
    dib.range.end = dib_end;
    root.children.push(dib);
    let pixels = src.checked_end(b, dword(&data, 10))?;
    if pixels < dib_end {
        return Err(invalid(tr("Les pixels chevauchent l’en-tête DIB")));
    }
    root.blob(tr("Palette et masques"), dib_end..pixels);
    root.blob("Pixels", pixels..src.end);
    Ok(())
}

pub(super) fn wave(src: &Reader<'_>, root: &mut Field) -> io::Result<()> {
    let b = src.base;
    let data = src.bytes(b, 12)?;
    if &data[..4] != b"RIFF" || &data[8..] != b"WAVE" {
        return Err(invalid(tr("Signature RIFF/WAVE absente")));
    }
    root.children.push(src.header(
        "RIFF",
        b,
        &[
            (tr("Identifiant"), Code(4), tr("Conteneur RIFF")),
            (
                "Taille",
                U32,
                tr("Taille du bloc sans les huit premiers octets"),
            ),
            ("Type", Code(4), tr("Format de la ressource")),
        ],
    )?);
    let end = src.checked_end(b + 8, dword(&data, 4))?;
    let mut pos = b + 12;
    if end < pos {
        return Err(invalid(tr("Longueur RIFF invalide")));
    }
    while pos < end {
        if root.children.len() > LIMIT {
            root.diagnostic = Some(
                say!("Vue limitée aux {LIMIT} premiers blocs" => "View limited to the first {LIMIT} chunks"),
            );
            break;
        }
        if end - pos < 8 {
            return Err(invalid(tr("En-tête de bloc RIFF tronqué")));
        }
        let data = src.bytes(pos, 8)?;
        let size = dword(&data, 4);
        let id = &data[0..4];
        let body = pos + 8;
        let next = src.checked_end(body, size + size % 2)?;
        if next > end {
            return Err(invalid(tr("Bloc hors du conteneur RIFF")));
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
                (tr("Identifiant"), Code(4), tr("Type de bloc")),
                ("Taille", U32, tr("Octets utiles sans alignement")),
            ],
        )?;
        group.range.end = next;
        if id == b"fmt " && size >= 16 {
            let fields = src.header(
                "Format",
                body,
                &[
                    (
                        tr("Codage"),
                        U16,
                        tr("1 pour PCM, 3 pour des flottants IEEE"),
                    ),
                    (tr("Canaux"), U16, tr("Nombre de canaux audio")),
                    ("Fréquence", U32, tr("Échantillons par seconde")),
                    ("Débit", U32, tr("Octets par seconde")),
                    ("Alignement", U16, tr("Octets par trame")),
                    (tr("Profondeur"), U16, tr("Bits par échantillon")),
                ],
            )?;
            group.children.push(fields);
            group.blob("Extension", body + 16..body + size);
        } else {
            if id == b"fmt " {
                group.diagnostic = Some(tr("Bloc de format incomplet").into());
            }
            group.blob("Données", body..body + size);
        }
        group.blob("Alignement", body + size..next);
        root.children.push(group);
        pos = next;
    }
    root.blob(tr("Après RIFF"), end..src.end);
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
        .ok_or_else(|| invalid(tr("Fin de répertoire ZIP absente ou tronquée")))?;
    let footer = &data[eocd..];
    let footer_at = src.end - tail + eocd as u64;
    let count = word(footer, 10);
    if word(footer, 4) != 0 || word(footer, 6) != 0 || word(footer, 8) != count {
        return Err(invalid(tr("Archive multidisque non prise en charge")));
    }
    if count == 65535
        || dword(footer, 12) == u32::MAX as u64
        || dword(footer, 16) == u32::MAX as u64
    {
        return Err(invalid(tr("Répertoire ZIP64 non pris en charge")));
    }
    let dir = src.checked_end(src.base, dword(footer, 16))?;
    let dir_end = src.checked_end(dir, dword(footer, 12))?;
    if dir_end > footer_at {
        return Err(invalid(tr("Répertoire ZIP hors limites")));
    }
    let mut pos = dir;
    for i in 0..count.min(LIMIT as u64) {
        if dir_end - pos < 46 {
            return Err(invalid(tr("Entrée de répertoire ZIP tronquée")));
        }
        let cd = src.bytes(pos, 46)?;
        if !cd.starts_with(b"PK\x01\x02") {
            return Err(invalid(tr("Signature de répertoire ZIP invalide")));
        }
        let local = src.checked_end(src.base, dword(&cd, 42))?;
        let header = src.bytes(local, 30)?;
        if !header.starts_with(b"PK\x03\x04") {
            return Err(invalid(tr("Signature de fichier ZIP invalide")));
        }
        let name_len = word(&header, 26);
        let extra = word(&header, 28);
        let body = src.checked_end(local + 30, name_len + extra)?;
        let end = src.checked_end(body, dword(&cd, 20))?;
        if end > dir {
            return Err(invalid(tr("Données ZIP hors limites")));
        }
        let name = String::from_utf8_lossy(&src.bytes(local + 30, name_len.min(128))?).into_owned();
        let mut entry = Field::group(format!("[{}] {name}", i + 1), local..end);
        let fields = src.header(
            tr("En-tête local"),
            local,
            &[
                ("Signature", Hex32, tr("Identifiant d’en-tête local")),
                ("Version", U16, "Version requise"),
                (tr("Drapeaux"), U16, tr("Options du fichier")),
                (
                    tr("Méthode"),
                    U16,
                    tr("0 pour le stockage direct, 8 pour Deflate"),
                ),
                (tr("Heure"), U16, "Heure DOS"),
                ("Date", U16, "Date DOS"),
                ("CRC32", Hex32, tr("Somme déclarée")),
                (tr("Compressé"), U32, tr("Taille compressée déclarée")),
                ("Original", U32, tr("Taille décompressée déclarée")),
                ("Nom", U16, tr("Longueur du nom")),
                ("Extra", U16, tr("Longueur des données complémentaires")),
            ],
        )?;
        entry.children.push(fields);
        if name_len != 0 {
            entry.children.push(Field::new(
                "Nom",
                local + 30..local + 30 + name_len,
                tr("texte"),
                name,
            ));
        }
        entry.blob("Extra", local + 30 + name_len..body);
        entry.blob("Données", body..end);
        root.children.push(entry);
        pos = src.checked_end(pos, 46 + word(&cd, 28) + word(&cd, 30) + word(&cd, 32))?;
        if pos > dir_end {
            return Err(invalid(tr("Longueur d’entrée ZIP invalide")));
        }
    }
    if count > LIMIT as u64 {
        root.diagnostic = Some(
            say!("{LIMIT} entrées affichées sur {count}" => "{LIMIT} entries shown of {count}"),
        );
    }
    root.blob(tr("Répertoire central"), dir..dir_end);
    root.children.push(src.header(
        tr("Fin du répertoire"),
        footer_at,
        &[
            ("Signature", Hex32, tr("Identifiant de fin")),
            ("Disque", U16, tr("Numéro de disque")),
            ("Début", U16, tr("Premier disque du répertoire")),
            (tr("Entrées locales"), U16, tr("Entrées sur ce disque")),
            (tr("Entrées"), U16, tr("Nombre total d’entrées")),
            ("Taille", U32, tr("Longueur du répertoire central")),
            (tr("Décalage"), U32, tr("Adresse relative du répertoire")),
            (tr("Commentaire"), U16, tr("Longueur du commentaire")),
        ],
    )?);
    root.blob(tr("Commentaire"), footer_at + 22..src.end);
    Ok(())
}
