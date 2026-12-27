//! A boot record describes the volume, not necessarily its physical geometry.
use hexaforge_core::Snapshot;
use std::io;

#[derive(Debug)]
pub(super) struct Boot {
    pub fs: &'static str,
    pub serial: String,
    pub sector: u64,
    pub sectors: u64,
    pub cluster: u64,
    pub clusters: u64,
    pub per_track: u64,
    pub heads: u64,
}

pub(super) fn read(source: &Snapshot) -> io::Result<Option<Boot>> {
    if source.len() < 512 || source.has_gaps() {
        return Ok(None);
    }
    let mut buf = [0; 512];
    source.read_sample(0, &mut buf)?;
    Ok(parse(&buf))
}

fn parse(b: &[u8; 512]) -> Option<Boot> {
    let word = |i: usize| u64::from(u16::from_le_bytes(b[i..i + 2].try_into().unwrap()));
    let dword = |i: usize| u64::from(u32::from_le_bytes(b[i..i + 4].try_into().unwrap()));
    let qword = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    if b[510..] != [0x55, 0xaa] || !matches!(b[0], 0xeb | 0xe9) {
        return None;
    }
    if &b[3..11] == b"EXFAT   " {
        let shift = b[108];
        let stride = b[109];
        if !(9..=12).contains(&shift) || stride > 25 - shift || b[11..64].iter().any(|&v| v != 0) {
            return None;
        }
        let sectors = qword(72);
        let clusters = dword(92);
        if clusters == 0 || dword(88) + (clusters << stride) > sectors {
            return None;
        }
        return Some(Boot {
            fs: "exFAT",
            serial: format!("{:08X}", dword(100)),
            sector: 1 << shift,
            sectors,
            cluster: 1 << (shift + stride),
            clusters,
            per_track: 0,
            heads: 0,
        });
    }
    let sector = word(11);
    let stride = u64::from(b[13]);
    if !(512..=4096).contains(&sector)
        || !sector.is_power_of_two()
        || !stride.is_power_of_two()
        || stride > 128
    {
        return None;
    }
    let (fs, serial, sectors, clusters) = if &b[3..11] == b"NTFS    " {
        let sectors = qword(40);
        if sectors < stride {
            return None;
        }
        (
            "NTFS",
            format!("{:016X}", qword(72)),
            sectors,
            sectors / stride,
        )
    } else {
        let fat32 = word(22) == 0;
        let sectors = if word(19) == 0 { dword(32) } else { word(19) };
        let fat = if fat32 { dword(36) } else { word(22) };
        if word(14) == 0 || b[16] == 0 || fat == 0 || fat32 && word(17) != 0 {
            return None;
        }
        let used = word(14) + u64::from(b[16]) * fat + (word(17) * 32).div_ceil(sector);
        let clusters = sectors.checked_sub(used)? / stride;
        let fs = match clusters {
            1..=4084 if !fat32 => "FAT12",
            4085..=65524 if !fat32 => "FAT16",
            65525..=0x0fff_fff5 if fat32 => "FAT32",
            _ => return None,
        };
        let idx = if fat32 { 66 } else { 38 };
        let serial = if matches!(b[idx], 0x28 | 0x29) {
            format!("{:08X}", dword(idx + 1))
        } else {
            String::new()
        };
        (fs, serial, sectors, clusters)
    };
    Some(Boot {
        fs,
        serial,
        sector,
        sectors,
        cluster: sector * stride,
        clusters,
        per_track: word(24),
        heads: word(26),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bios_geometry_and_counts_are_read_from_consistent_boot_records_only() {
        let mut b = [0; 512];
        b[0] = 0xeb;
        b[510..].copy_from_slice(&[0x55, 0xaa]);
        b[11..28].copy_from_slice(&[
            0, 2, 1, 1, 0, 2, 224, 0, 0x40, 0x0b, 0xf0, 9, 0, 18, 0, 2, 0,
        ]);
        b[38..43].copy_from_slice(&[0x29, 0x78, 0x56, 0x34, 0x12]);
        let boot = parse(&b).unwrap();
        assert_eq!((boot.fs, boot.sector, boot.clusters), ("FAT12", 512, 2847));
        assert_eq!(boot.serial, "12345678");
        assert_eq!(boot.sectors / boot.per_track / boot.heads, 80);
        b[13] = 3;
        assert!(parse(&b).is_none());
        b[13] = 8;
        b[3..11].copy_from_slice(b"NTFS    ");
        b[40..48].copy_from_slice(&800u64.to_le_bytes());
        let boot = parse(&b).unwrap();
        assert_eq!((boot.fs, boot.cluster, boot.clusters), ("NTFS", 4096, 100));
        b[3..11].copy_from_slice(b"EXFAT   ");
        b[11..64].fill(0);
        b[72..80].copy_from_slice(&10000u64.to_le_bytes());
        b[92..96].copy_from_slice(&1000u32.to_le_bytes());
        b[108] = 9;
        b[109] = 3;
        assert_eq!(parse(&b).unwrap().cluster, 4096);
        b[109] = 255;
        assert!(parse(&b).is_none());
    }
}
