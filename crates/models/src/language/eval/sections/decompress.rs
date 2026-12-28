//! A decoder only commits its output after the stream has ended and every
//! budget check has passed. A failed operation cannot expose a partial section.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::io::Read;

const CHUNK: usize = 16384;
const XZ_MEMORY: u64 = 32 << 20;

struct Buffer<'a, 'b> {
    budget: &'a mut Budget<'b>,
    line: usize,
    limit: usize,
    data: Vec<u8>,
}

impl Buffer<'_, '_> {
    fn overflow(&self) -> Error {
        Error::new(
            self.line,
            say!("Décompression limitée à {} octets" => "Decompression limited to {} bytes", self.limit),
        )
    }
    fn reserve(&mut self, n: usize) -> Result<()> {
        if n > self.limit - self.data.len() {
            return Err(self.overflow());
        }
        self.budget.charge(self.line, n)
    }
    fn read(&mut self, mut reader: impl Read) -> Result<()> {
        let mut block = vec![0; CHUNK];
        loop {
            self.budget.check(self.line, self.data.len() as u64)?;
            // Read one byte past the remaining allowance to distinguish a
            // complete stream of exactly that size from a longer stream.
            let capacity = CHUNK.min(self.limit - self.data.len() + 1);
            let n = reader.read(&mut block[..capacity]).map_err(|e| {
                Error::data(
                    self.line,
                    say!("Flux compressé invalide ou tronqué · {e}" => "Invalid or truncated compressed stream · {e}"),
                )
            })?;
            if n == 0 {
                return Ok(());
            }
            self.reserve(n)?;
            self.data.extend_from_slice(&block[..n]);
        }
    }

    fn inflate(&mut self, input: &[u8], window: i128) -> Result<usize> {
        use flate2::{Decompress, FlushDecompress, Status};
        let mut codec = match window {
            0 => Decompress::new(true),
            9..=15 => Decompress::new_with_window_bits(true, window as u8),
            -15..=-9 => Decompress::new_with_window_bits(false, (-window) as u8),
            25..=31 => Decompress::new_gzip((window - 16) as u8),
            41..=47 if input.starts_with(&[31, 139]) => Decompress::new_gzip((window - 32) as u8),
            41..=47 => Decompress::new_with_window_bits(true, (window - 32) as u8),
            _ => {
                return Err(Error::new(
                    self.line,
                    tr("Fenêtre zlib attendue · 0, 9 à 15, −15 à −9, 25 à 31 ou 41 à 47"),
                ));
            }
        };
        let mut buf = vec![0; CHUNK];
        loop {
            self.budget.check(self.line, codec.total_in())?;
            let start = codec.total_in() as usize;
            let prev = codec.total_out();
            let capacity = CHUNK.min(self.limit - self.data.len() + 1);
            let status = codec
                .decompress(&input[start..], &mut buf[..capacity], FlushDecompress::None)
                .map_err(|e| {
                    Error::data(
                        self.line,
                        say!("Flux zlib invalide · {e}" => "Invalid zlib stream · {e}"),
                    )
                })?;
            let n = (codec.total_out() - prev) as usize;
            self.reserve(n)?;
            self.data.extend_from_slice(&buf[..n]);
            if status == Status::StreamEnd {
                return Ok(codec.total_in() as usize);
            }
            if n == 0 && start == codec.total_in() as usize {
                return Err(Error::data(self.line, tr("Flux zlib tronqué")));
            }
        }
    }

    fn lzf(&mut self, mut src: &[u8]) -> Result<()> {
        let line = self.line;
        let bad = || Error::data(line, tr("Flux LZF invalide ou tronqué"));
        let mut next = 0;
        while let Some((&code, rest)) = src.split_first() {
            if self.data.len() >= next {
                self.budget.check(line, self.data.len() as u64)?;
                next = self.data.len() + CHUNK;
            }
            src = rest;
            if code < 32 {
                let n = usize::from(code) + 1;
                let (literal, tail) = src.split_at_checked(n).ok_or_else(bad)?;
                self.reserve(n)?;
                self.data.extend_from_slice(literal);
                src = tail;
            } else {
                let mut n = usize::from(code >> 5);
                if n == 7 {
                    let (&extra, rest) = src.split_first().ok_or_else(bad)?;
                    n += usize::from(extra);
                    src = rest;
                }
                n += 2;
                let (&low, tail) = src.split_first().ok_or_else(bad)?;
                let distance = (usize::from(code & 31) << 8) + usize::from(low) + 1;
                let base = self.data.len().checked_sub(distance).ok_or_else(bad)?;
                self.reserve(n)?;
                for i in 0..n {
                    self.data.push(self.data[base + i]);
                }
                src = tail;
            }
        }
        Ok(())
    }

    fn lz4_block(&mut self, src: &[u8]) -> Result<()> {
        use lz4_flex::block::{DecompressError, decompress_into};
        let available = self.budget.limits.memory.saturating_sub(self.budget.bytes);
        let max = self.limit.min(available);
        // Raw LZ4 carries no output length. Grow only on a short destination.
        let mut size = max.min(CHUNK);
        loop {
            self.budget.check(self.line, 0)?;
            self.data.resize(size, 0);
            match decompress_into(src, &mut self.data) {
                Ok(n) => {
                    self.data.truncate(n);
                    return self.budget.charge(self.line, n);
                }
                Err(DecompressError::OutputTooSmall { .. }) if size < max => {
                    size = (size * 2).min(max)
                }
                Err(DecompressError::OutputTooSmall { .. }) if max < self.limit => {
                    return Err(Error::new(
                        self.line,
                        tr("Budget mémoire du modèle dépassé"),
                    ));
                }
                Err(DecompressError::OutputTooSmall { .. }) => return Err(self.overflow()),
                Err(_) => return Err(Error::data(self.line, tr("Bloc LZ4 invalide"))),
            }
        }
    }

    fn decode(&mut self, codec: &str, input: &[u8], option: i128) -> Result<usize> {
        let line = self.line;
        if input.is_empty() {
            return Err(Error::data(line, tr("Bloc compressé vide")));
        }
        let consumed = match codec {
            "zlib" => self.inflate(input, option)?,
            "bzip" => {
                let mut decoder = bzip2::bufread::BzDecoder::new(input);
                self.read(&mut decoder)?;
                decoder.total_in() as usize
            }
            "lzma" => {
                let stream = liblzma::stream::Stream::new_auto_decoder(XZ_MEMORY, 0)
                    .map_err(|e| Error::new(line, e.to_string()))?;
                let mut decoder = liblzma::bufread::XzDecoder::new_stream(input, stream);
                self.read(&mut decoder)?;
                decoder.total_in() as usize
            }
            "zstd" => {
                let mut decoder = zstd::stream::read::Decoder::with_buffer(input)
                    .map_err(|e| Error::data(line, e.to_string()))?
                    .single_frame();
                decoder
                    .window_log_max(23)
                    .map_err(|e| Error::new(line, e.to_string()))?;
                self.read(&mut decoder)?;
                input.len() - decoder.into_inner().len()
            }
            "lz4" if option != 0 => {
                let mut decoder = lz4_flex::frame::FrameDecoder::new(input);
                self.read(&mut decoder)?;
                input.len() - decoder.into_inner().len()
            }
            "lz4" => {
                self.lz4_block(input)?;
                input.len()
            }
            "lzf" => {
                self.lzf(input)?;
                input.len()
            }
            "dcl" => {
                let mut rest = input;
                self.read(explode::ExplodeReader::new(&mut rest))?;
                input.len() - rest.len()
            }
            _ => {
                return Err(Error::new(
                    line,
                    say!("Décompresseur inconnu · {codec}" => "Unknown decompressor · {codec}"),
                ));
            }
        };
        self.budget.check(self.line, consumed as u64)?;
        Ok(consumed)
    }
}

impl Engine<'_, '_> {
    pub(in crate::language::eval) fn decompress(
        &mut self,
        codec: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let line = at.line;
        let arity = if matches!(codec, "zlib" | "lz4") {
            3
        } else {
            2
        };
        if args.len() != arity && args.len() != arity + 1 {
            return Err(Error::new(
                line,
                say!("{codec}_decompress attend {arity} arguments et une limite facultative" => "{codec}_decompress expects {arity} arguments and an optional limit"),
            ));
        }
        let (source, range) = self.span(&args[0], parent, at)?;
        let dest = self.value(&args[1], parent, at)?;
        let option = if arity == 3 {
            self.calculate(&args[2], parent, at)?
        } else {
            0
        };
        let limit = if let Some(cap) = args.get(arity) {
            self.value(cap, parent, at)?
        } else {
            LIMIT
        };
        if limit > LIMIT {
            return Err(Error::new(
                line,
                tr("Décompression limitée à 8 Mio par opération"),
            ));
        }
        self.memory.writable(dest, line)?;
        self.budget.charge(
            line,
            (range.end - range.start).try_into().unwrap_or(usize::MAX),
        )?;
        let input = self.span_bytes(source, range, line)?;
        let mut output = Buffer {
            line,
            budget: self.budget,
            limit: limit as usize,
            data: vec![],
        };
        let count = output.decode(codec, &input, option)?;
        output.data.shrink_to_fit();
        self.memory.writable(dest, line)?.data = output.data;
        Ok(count as i128)
    }
}
