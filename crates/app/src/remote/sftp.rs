//! Read-only SFTP v3 over the OpenSSH subsystem. Paths are length-prefixed
//! protocol strings, including spaces, quotes, and glob characters.
use super::{Entry, FileKind, check_path, receive_file};
use crate::interface::tr;
use hexaforge_core::Snapshot;
use std::io::{self, Read, Write};

const MAX_PACKET: usize = 1 << 20;
const MAX_ENTRIES: usize = 10_000;
const BLOCK: u64 = 32 << 10;
const BATCH: u64 = 8;
const STATUS: u8 = 101;
const HANDLE: u8 = 102;
const DATA: u8 = 103;
const NAME: u8 = 104;
const ATTRS: u8 = 105;

fn invalid() -> io::Error {
    io::Error::other(tr("Réponse SFTP invalide ou incomplète"))
}

fn string(bytes: &[u8]) -> Vec<u8> {
    let mut packet = (bytes.len() as u32).to_be_bytes().to_vec();
    packet.extend_from_slice(bytes);
    packet
}

struct Fields<'a>(&'a [u8]);
impl<'a> Fields<'a> {
    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let (data, tail) = self.0.split_at_checked(n).ok_or_else(invalid)?;
        self.0 = tail;
        Ok(data)
    }
    fn number(&mut self) -> io::Result<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn bytes(&mut self) -> io::Result<&'a [u8]> {
        let len = self.number()?;
        self.take(len as usize)
    }
    fn text(&mut self) -> io::Result<&'a str> {
        std::str::from_utf8(self.bytes()?)
            .map_err(|_| io::Error::other(tr("Nom SFTP non représentable en UTF-8")))
    }
    fn attrs(&mut self) -> io::Result<Attributes> {
        let flags = self.number()?;
        if flags & !0x8000000f != 0 {
            return Err(invalid());
        }
        let mut a = Attributes::default();
        if flags & 1 != 0 {
            a.size = Some(u64::from_be_bytes(self.take(8)?.try_into().unwrap()));
        }
        if flags & 2 != 0 {
            self.take(8)?;
        }
        if flags & 4 != 0 {
            a.kind = match self.number()? & 0o170000 {
                0o040000 => FileKind::Directory,
                0o100000 => FileKind::Regular,
                0o120000 => FileKind::Link,
                _ => FileKind::Other,
            };
        }
        if flags & 8 != 0 {
            self.number()?;
            a.modified = Some(self.number()?);
        }
        if flags & 0x80000000 != 0 {
            let count = self.number()?;
            if count > 256 {
                return Err(invalid());
            }
            for _ in 0..count {
                self.bytes()?;
                self.bytes()?;
            }
        }
        Ok(a)
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Attributes {
    kind: FileKind,
    size: Option<u64>,
    modified: Option<u32>,
}

struct Packet {
    kind: u8,
    id: u32,
    bytes: Vec<u8>,
}

impl Packet {
    fn payload(&self, expected: u8) -> io::Result<Fields<'_>> {
        let mut data = Fields(&self.bytes);
        if self.kind == STATUS {
            let code = data.number()?;
            if expected == STATUS && code == 0 {
                return Ok(data);
            }
            return Err(io::Error::other(match code {
                1 => tr("Fin du fichier SFTP prématurée"),
                2 => tr("Fichier ou dossier distant introuvable"),
                3 => tr("Accès refusé par le serveur SFTP"),
                4 => tr("Le serveur SFTP a refusé l’opération"),
                8 => tr("Opération non prise en charge par le serveur SFTP"),
                _ => tr("Échec de la requête SFTP"),
            }));
        }
        if self.kind != expected {
            return Err(invalid());
        }
        Ok(data)
    }
}

pub(super) struct Client<R, W> {
    reader: R,
    writer: W,
    sequence: u32,
}

impl<R: Read, W: Write> Client<R, W> {
    pub fn new(reader: R, writer: W) -> io::Result<Self> {
        let mut client = Self {
            reader,
            writer,
            sequence: 0,
        };
        client.send(1, 3, &[])?;
        let version = client.receive()?;
        if version.kind != 2 || version.id != 3 {
            return Err(io::Error::other(tr(
                "Le serveur doit accepter SFTP version 3",
            )));
        }
        Ok(client)
    }
    fn send(&mut self, kind: u8, id: u32, data: &[u8]) -> io::Result<()> {
        if data.len() > MAX_PACKET - 5 {
            return Err(invalid());
        }
        self.writer
            .write_all(&(data.len() as u32 + 5).to_be_bytes())?;
        self.writer.write_all(&[kind])?;
        self.writer.write_all(&id.to_be_bytes())?;
        self.writer.write_all(data)?;
        self.writer.flush()
    }
    fn receive(&mut self) -> io::Result<Packet> {
        let mut head = [0; 9];
        self.reader.read_exact(&mut head)?;
        let n = u32::from_be_bytes(head[..4].try_into().unwrap()) as usize;
        if !(5..=MAX_PACKET).contains(&n) {
            return Err(invalid());
        }
        let mut bytes = vec![0; n - 5];
        self.reader.read_exact(&mut bytes)?;
        Ok(Packet {
            kind: head[4],
            id: u32::from_be_bytes(head[5..].try_into().unwrap()),
            bytes,
        })
    }
    fn issue(&mut self, kind: u8, payload: &[u8]) -> io::Result<u32> {
        self.sequence = self.sequence.checked_add(1).ok_or_else(invalid)?;
        self.send(kind, self.sequence, payload)?;
        Ok(self.sequence)
    }
    fn call(&mut self, kind: u8, payload: &[u8]) -> io::Result<Packet> {
        let id = self.issue(kind, payload)?;
        let packet = self.receive()?;
        if packet.id != id {
            return Err(invalid());
        }
        Ok(packet)
    }
    fn open(&mut self, path: &str, dir: bool) -> io::Result<Vec<u8>> {
        let mut body = string(path.as_bytes());
        let op = if dir {
            11
        } else {
            body.extend_from_slice(&1u32.to_be_bytes()); // SSH_FXF_READ
            body.extend_from_slice(&0u32.to_be_bytes());
            3
        };
        let response = self.call(op, &body)?;
        let handle = response.payload(HANDLE)?.bytes()?;
        if handle.len() > 256 {
            return Err(invalid());
        }
        Ok(string(handle))
    }
    fn close(&mut self, handle: &[u8]) -> io::Result<()> {
        self.call(4, handle)?.payload(STATUS)?;
        Ok(())
    }
    pub fn list(
        &mut self,
        path: &str,
        progress: &mut dyn FnMut(u64, u64),
    ) -> io::Result<(String, Vec<Entry>)> {
        let real = self.call(16, &string(path.as_bytes()))?;
        let mut names = real.payload(NAME)?;
        if names.number()? != 1 {
            return Err(invalid());
        }
        let folder = names.text()?.to_owned();
        check_path(&folder)?;
        if !folder.starts_with('/') {
            return Err(invalid());
        }
        let handle = self.open(&folder, true)?;
        let mut entries = Vec::new();
        let mut wire = 0;
        loop {
            let reply = self.call(12, &handle)?;
            if reply.kind == STATUS && Fields(&reply.bytes).number()? == 1 {
                break;
            }
            let mut rows = reply.payload(NAME)?;
            let n = rows.number()? as usize;
            wire += reply.bytes.len();
            if n == 0 || entries.len() + n > MAX_ENTRIES + 2 || wire > 8 << 20 {
                return Err(io::Error::other(tr(
                    "Dossier SFTP trop volumineux ou réponse vide",
                )));
            }
            for _ in 0..n {
                let name = rows.text()?;
                rows.bytes()?; // longname is server-formatted and not portable
                let attrs = rows.attrs()?;
                if matches!(name, "." | "..") {
                    continue;
                }
                check_path(name)?;
                if name.contains('/') || entries.len() >= MAX_ENTRIES {
                    return Err(invalid());
                }
                entries.push(Entry {
                    name: name.into(),
                    kind: attrs.kind,
                    size: attrs.size,
                });
            }
            if !rows.0.is_empty() {
                return Err(invalid());
            }
            progress(entries.len() as u64, MAX_ENTRIES as u64);
        }
        self.close(&handle)?;
        entries.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
        Ok((folder, entries))
    }
    fn read_at(&mut self, handle: &[u8], offset: u64, count: u64) -> io::Result<u32> {
        let mut body = handle.to_vec();
        body.extend_from_slice(&offset.to_be_bytes());
        body.extend_from_slice(&(count as u32).to_be_bytes());
        self.issue(5, &body)
    }
    fn batch(&mut self, handle: &[u8], start: u64, buf: &mut [u8]) -> io::Result<()> {
        // SFTP replies may arrive out of order or be shorter than requested.
        let mut pending = std::collections::BTreeMap::new();
        for pos in (0..buf.len()).step_by(BLOCK as usize) {
            let end = (pos + BLOCK as usize).min(buf.len());
            let id = self.read_at(handle, start + pos as u64, (end - pos) as u64)?;
            pending.insert(id, pos..end);
        }
        while !pending.is_empty() {
            let reply = self.receive()?;
            let range = pending.remove(&reply.id).ok_or_else(invalid)?;
            let mut fields = reply.payload(DATA)?;
            let data = fields.bytes()?;
            if data.is_empty() || data.len() > range.len() || !fields.0.is_empty() {
                return Err(invalid());
            }
            let next = range.start + data.len();
            buf[range.start..next].copy_from_slice(data);
            if next < range.end {
                let id = self.read_at(handle, start + next as u64, (range.end - next) as u64)?;
                pending.insert(id, next..range.end);
            }
        }
        Ok(())
    }
    pub fn file(&mut self, path: &str, progress: &mut dyn FnMut(u64, u64)) -> io::Result<Snapshot> {
        let initial = self
            .call(7, &string(path.as_bytes()))?
            .payload(ATTRS)?
            .attrs()?;
        if initial.kind != FileKind::Regular {
            return Err(io::Error::other(tr(
                "Choisissez un fichier ordinaire, sans lien symbolique",
            )));
        }
        let size = initial.size.ok_or_else(invalid)?;
        let handle = self.open(path, false)?;
        let changed = || io::Error::other(tr("Le fichier distant a changé pendant la lecture"));
        if initial != self.call(8, &handle)?.payload(ATTRS)?.attrs()? {
            return Err(changed());
        }
        let data = receive_file(size, |out| {
            let mut pos = 0;
            let mut buffer = vec![0; size.min(BLOCK * BATCH) as usize];
            progress(0, size);
            while pos < size {
                let len = (size - pos).min(buffer.len() as u64) as usize;
                self.batch(&handle, pos, &mut buffer[..len])?;
                out.write_all(&buffer[..len])?;
                pos += len as u64;
                progress(pos, size);
            }
            Ok(())
        })?;
        let end = self.call(8, &handle)?.payload(ATTRS)?.attrs()?;
        self.close(&handle)?;
        if initial != end {
            return Err(changed());
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reply(kind: u8, id: u32, payload: &[u8]) -> Vec<u8> {
        let mut bytes = (5 + payload.len() as u32).to_be_bytes().to_vec();
        bytes.push(kind);
        bytes.extend(id.to_be_bytes());
        bytes.extend(payload);
        bytes
    }
    fn version() -> Vec<u8> {
        reply(2, 3, &[])
    }
    #[test]
    fn reorder_and_complete_short_reads() {
        let bytes = [
            version(),
            reply(DATA, 2, &string(b"xyz")),
            reply(DATA, 1, &string(&vec![7; BLOCK as usize - 2])),
            reply(DATA, 3, &string(b"ab")),
        ]
        .concat();
        let mut client = Client::new(&bytes[..], Vec::new()).unwrap();
        let mut buf = vec![0; BLOCK as usize + 3];
        client.batch(&string(b"h"), 1024, &mut buf).unwrap();
        let (head, end) = buf.split_at(BLOCK as usize - 2);
        assert!(head.iter().all(|&b| b == 7));
        assert_eq!(end, b"abxyz");
        let last = &client.writer[client.writer.len() - 12..];
        assert_eq!(last[..8], (1024 + BLOCK - 2).to_be_bytes());
        assert_eq!(last[8..], 2u32.to_be_bytes());
    }

    #[test]
    fn bad_frames_never_complete_a_batch() {
        for packet in [
            reply(DATA, 2, &string(b"wrong")),
            reply(DATA, 1, &string(b"")),
            reply(DATA, 1, &string(b"length")),
            reply(DATA, 1, &string(b"short")[..7]),
            reply(STATUS, 1, &1u32.to_be_bytes()),
            reply(DATA, 1, &[0xff; 4]),
            vec![0xff; 9],
        ] {
            let bytes = [version(), packet].concat();
            let mut client = Client::new(&bytes[..], Vec::new()).unwrap();
            assert!(client.batch(&string(b"h"), 0, &mut [0; 5]).is_err());
        }
    }

    fn attrs(id: u32, length: u64) -> Vec<u8> {
        let mut a = 5u32.to_be_bytes().to_vec();
        a.extend(length.to_be_bytes());
        a.extend(0o100600u32.to_be_bytes());
        reply(ATTRS, id, &a)
    }
    #[test]
    fn changed_during_transfer() {
        for (start, end) in [(1, 0), (0, 1)] {
            let bytes = [
                version(),
                attrs(1, 0),
                reply(HANDLE, 2, &string(b"h")),
                attrs(3, start),
                attrs(4, end),
                reply(STATUS, 5, &[0; 4]),
            ]
            .concat();
            let mut client = Client::new(&bytes[..], Vec::new()).unwrap();
            let e = client.file("info", &mut |_, _| {}).err().unwrap();
            assert!(e.to_string().contains("changé"));
        }
    }
    #[test]
    fn invalid_directory_names_and_counts_are_rejected() {
        let name = |id, n: u32, path: &[u8]| {
            let mut p = n.to_be_bytes().to_vec();
            p.extend(string(path));
            p.extend(string(b"unused"));
            p.extend([0; 4]);
            reply(NAME, id, &p)
        };
        for invalid in [
            name(3, 0, b"x"),
            name(3, 10003, b"x"),
            name(3, 1, b"a/b"),
            name(3, 1, b"a\r"),
            name(3, 1, &[0xff]),
        ] {
            let bytes = [
                version(),
                name(1, 1, b"/demo"),
                reply(HANDLE, 2, &string(b"h")),
                invalid,
                reply(STATUS, 4, &1u32.to_be_bytes()),
                reply(STATUS, 5, &[0; 4]),
            ]
            .concat();
            let mut client = Client::new(&bytes[..], Vec::new()).unwrap();
            assert!(client.list(".", &mut |_, _| {}).is_err());
        }
    }
}
