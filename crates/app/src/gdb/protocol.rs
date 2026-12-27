//! GDB Remote Serial Protocol, all-stop mode. Only the stop reason and the
//! general-register block are requested. There is no arbitrary command input.
use super::*;
use std::io::{BufReader, Read, Write};

const MAX_PACKET: usize = 128 << 10;
const TIMEOUT: Duration = Duration::from_secs(2);
type Channel = BufReader<TcpStream>;

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        tr("Réponse GDB incorrecte ou trop longue"),
    )
}

fn octet(pair: &[u8]) -> io::Result<u8> {
    let n = |b: u8| (b as char).to_digit(16).ok_or_else(invalid);
    Ok((n(pair[0])? * 16 + n(pair[1])?) as u8)
}

fn expand(frame: &[u8]) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    let mut encoded = frame.iter().copied();
    while let Some(b) = encoded.next() {
        match b {
            b'}' => data.push(encoded.next().ok_or_else(invalid)? ^ 0x20),
            b'*' => {
                let last = *data.last().ok_or_else(invalid)?;
                let n = encoded
                    .next()
                    .filter(|b| (32..=126).contains(b) && !matches!(*b, b'#' | b'$'))
                    .ok_or_else(invalid)?;
                data.resize(data.len() + usize::from(n - 29), last);
            }
            b'$' => return Err(invalid()),
            _ => data.push(b),
        }
        if data.len() > MAX_PACKET {
            return Err(invalid());
        }
    }
    Ok(data)
}

fn checksum(payload: &[u8]) -> u8 {
    payload.iter().fold(0u8, |sum, b| sum.wrapping_add(*b))
}

fn reply(stream: &mut Channel, packet: &[u8], deadline: Instant) -> io::Result<Vec<u8>> {
    let byte = |s: &mut Channel| {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                tr("Délai de réponse GDB dépassé"),
            ));
        }
        let mut b = [0];
        s.read_exact(&mut b)?;
        Ok(b[0])
    };
    for attempt in 0..3 {
        stream.get_mut().write_all(packet)?;
        match byte(stream)? {
            b'+' => break,
            b'-' if attempt < 2 => continue,
            _ => return Err(invalid()),
        }
    }
    for _ in 0..3 {
        if byte(stream)? != b'$' {
            return Err(invalid());
        }
        let mut body = Vec::new();
        loop {
            let b = byte(stream)?;
            if b == b'#' {
                break;
            }
            if body.len() == MAX_PACKET {
                return Err(invalid());
            }
            body.push(b);
        }
        let sum = octet(&[byte(stream)?, byte(stream)?])?;
        if checksum(&body) != sum {
            stream.get_mut().write_all(b"-")?;
            continue;
        }
        stream.get_mut().write_all(b"+")?;
        let data = expand(&body)?;
        if data.is_empty() || matches!(data.as_slice(), [b'E', _, _] | [b'E', b'.', ..]) {
            return Err(io::Error::other(tr("Requête refusée par la cible GDB")));
        }
        return Ok(data);
    }
    Err(invalid())
}

fn registers(data: &[u8]) -> io::Result<Vec<Option<u8>>> {
    if data.is_empty() || !data.len().is_multiple_of(2) || data.len() > MAX_PACKET {
        return Err(invalid());
    }
    data.as_chunks::<2>()
        .0
        .iter()
        .map(|p| {
            if p == b"xx" {
                Ok(None)
            } else {
                octet(p).map(Some)
            }
        })
        .collect()
}

pub(super) struct Link(Channel);

impl Link {
    pub(super) fn connect(addr: SocketAddr) -> io::Result<Self> {
        if !addr.ip().is_loopback() || addr.port() == 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                tr("Adresse de boucle locale et port positif requis"),
            ));
        }
        let stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        stream.set_nodelay(true)?;
        Ok(Self(BufReader::new(stream)))
    }

    // A disconnected peer must not leave the last sample labelled live.
    // Peeking sends no query and never consumes the next reply.
    pub(super) fn check_connection(&self) -> io::Result<()> {
        let stream = self.0.get_ref();
        stream.set_nonblocking(true)?;
        let result = stream.peek(&mut [0]);
        stream.set_nonblocking(false)?;
        match result {
            Ok(0) => Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                tr("Connexion fermée par le correspondant."),
            )),
            Ok(_) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(e) => Err(e),
        }
    }

    pub(super) fn sample(
        &mut self,
        active: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Sample> {
        let start = Instant::now();
        let check = |ok: bool| {
            if ok {
                Ok(())
            } else {
                Err(io::Error::from(io::ErrorKind::Interrupted))
            }
        };
        check(active(0, 2))?;
        let status = reply(&mut self.0, b"$?#3f", start + TIMEOUT)?;
        let signal = match status.as_slice() {
            [b'S', a, b] | [b'T', a, b, ..] => octet(&[*a, *b])?,
            [b'W' | b'X', ..] => {
                return Err(io::Error::other(tr("La cible GDB a terminé son exécution")));
            }
            _ => return Err(invalid()),
        };
        check(active(1, 2))?;
        let bytes = registers(&reply(&mut self.0, b"$g#67", start + TIMEOUT)?)?;
        check(active(2, 2))?;
        Ok(Sample {
            port: self.0.get_ref().peer_addr()?.port(),
            signal,
            bytes,
            at: chrono::Local::now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn register_bytes_keep_target_order_and_unavailable_values() {
        assert_eq!(
            registers(b"Ff00xx12").unwrap(),
            [Some(255), Some(0), None, Some(18)]
        );
        for input in ["", "1", "xF", "xxzz"] {
            assert!(registers(input.as_bytes()).is_err());
        }
        assert_eq!(expand(b"0* 41").unwrap(), b"000041");
        assert_eq!(expand(&[b'}', 0x03]).unwrap(), b"#");
        for input in ["*1", "1*", "A*\x01", "}", "$"] {
            assert!(expand(input.as_bytes()).is_err());
        }
        assert!(expand(&b"0*~".repeat(1500)).is_err());
    }
}
