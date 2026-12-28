use super::{State, compat};
use crate::language::tr;
use hmac::{KeyInit, SimpleHmacReset};
use siphasher::{sip, sip128};
use std::io;
use xxhash_rust::{xxh32::Xxh32, xxh64::Xxh64};

/// These values are borrowed for one calculation. Never place keys in a saved profile.
#[derive(Clone, Copy, Default)]
pub struct Parameters<'a> {
    pub seed: u64,
    pub sip: Option<&'a [u8; 16]>,
    pub hmac: Option<&'a [u8]>,
}

pub const BUFFERED_LIMIT: u64 = 16 << 20;
pub const DEFAULT_SIP_KEY: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

fn hash<T: digest::DynDigest + Default + 'static>() -> State {
    State::Hash(Box::<T>::default())
}
fn compatible(name: &'static std::ffi::CStr, seed: u64) -> io::Result<State> {
    Ok(State::Compatible(compat::Digest::new(name, seed)?))
}

macro_rules! mac {
    ($digest:ty,$params:ident) => {{
        let key = $params
            .hmac
            .ok_or_else(|| io::Error::other(tr("Indiquez une clé HMAC")))?;
        let mac = SimpleHmacReset::<$digest>::new_from_slice(key)
            .map_err(|_| io::Error::other(tr("Clé HMAC invalide")))?;
        State::Hash(Box::new(mac))
    }};
}

// Names and order double as the append-only catalogue for the editor's saved checkboxes.
macro_rules! catalog {
    (|$p:ident| $($kind:ident => ($label:literal, $state:expr)),+ $(,)?) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub enum Extra { $($kind),+ }
        impl Extra {
            pub const ALL: &'static [Self] = &[$(Self::$kind),+];
            pub const fn name(self)->&'static str {
                match self {$(Self::$kind => $label),+}
            }
            pub(super) fn start(self,$p:Parameters<'_>)->io::Result<State> {
                Ok(match self {$(Self::$kind => $state),+})
            }
        }
    }
}

catalog! { |p|
    Sha224 => ("SHA-224",hash::<sha2::Sha224>()),
    Sha512_224 => ("SHA-512/224",hash::<sha2::Sha512_224>()),
    Sha512_256 => ("SHA-512/256",hash::<sha2::Sha512_256>()),
    Sha3_224 => ("SHA3-224",hash::<sha3::Sha3_224>()),
    Sha3_256 => ("SHA3-256",hash::<sha3::Sha3_256>()),
    Sha3_384 => ("SHA3-384",hash::<sha3::Sha3_384>()),
    Sha3_512 => ("SHA3-512",hash::<sha3::Sha3_512>()),
    Keccak224 => ("Keccak-224",hash::<sha3::Keccak224>()),
    Keccak256 => ("Keccak-256",hash::<sha3::Keccak256>()),
    Keccak288 => ("Keccak-288",compatible(c"Keccak_288",0)?),
    Keccak384 => ("Keccak-384",hash::<sha3::Keccak384>()),
    Keccak512 => ("Keccak-512",hash::<sha3::Keccak512>()),
    Blake2b512 => ("BLAKE2b-512",hash::<blake2::Blake2b512>()),
    Blake2b256 => ("BLAKE2b-256",hash::<blake2::Blake2b256>()),
    Blake2s256 => ("BLAKE2s-256",hash::<blake2::Blake2s256>()),
    Blake2s128 => ("BLAKE2s-128",hash::<blake2::Blake2s128>()),
    Sha0 => ("SHA-0",compatible(c"SHA0",0)?),
    Whirlpool => ("Whirlpool",hash::<whirlpool::Whirlpool>()),
    Gost => ("GOST 34.11-94",hash::<gost94::Gost94Test>()),
    Streebog256 => ("Streebog-256",hash::<streebog::Streebog256>()),
    Streebog512 => ("Streebog-512",hash::<streebog::Streebog512>()),
    Ripemd => ("RIPEMD",compatible(c"RIPEMD",0)?),
    Ripemd128 => ("RIPEMD-128",hash::<ripemd::Ripemd128>()),
    Ripemd256 => ("RIPEMD-256",hash::<ripemd::Ripemd256>()),
    Ripemd320 => ("RIPEMD-320",hash::<ripemd::Ripemd320>()),
    Tiger2 => ("Tiger2",hash::<tiger::Tiger2>()),
    Grindahl256 => ("Grindahl-256",compatible(c"Grindahl256",0)?),
    Grindahl512 => ("Grindahl-512",compatible(c"Grindahl512",0)?),
    Panama => ("Panama",compatible(c"Panama",0)?),
    RadioGatun32 => ("RadioGatún[32]",compatible(c"RadioGatun32",0)?),
    RadioGatun64 => ("RadioGatún[64]",compatible(c"RadioGatun64",0)?),
    Has160 => ("HAS-160",compatible(c"HAS160",0)?),
    Snefru128 => ("Snefru-8-128",compatible(c"Snefru_8_128",0)?),
    Snefru256 => ("Snefru-8-256",compatible(c"Snefru_8_256",0)?),
    Haval128 => ("HAVAL-3-128",compatible(c"Haval_3_128",0)?),
    Haval256 => ("HAVAL-5-256",compatible(c"Haval_5_256",0)?),
    Xx32 => ("xxHash32",State::Xx32(Xxh32::new(p.seed as u32))),
    Xx64 => ("xxHash64",State::Xx64(Xxh64::new(p.seed))),
    Murmur2 => ("Murmur2-32",compatible(c"Murmur2_32",p.seed)?),
    Murmur2_64 => ("Murmur2-64",compatible(c"Murmur2_64",p.seed)?),
    Murmur3 => ("Murmur3 x86-32",compatible(c"MurmurHash3_x86_32",p.seed)?),
    Murmur3X86 => ("Murmur3 x86-128",compatible(c"MurmurHash3_x86_128",p.seed)?),
    Murmur3X64 => ("Murmur3 x64-128",compatible(c"MurmurHash3_x64_128",p.seed)?),
    Jenkins3 => ("Jenkins3",compatible(c"Jenkins3",p.seed)?),
    Sip64 => ("SipHash-2-4 (64)",State::Sip64(sip::SipHasher24::new_with_key(p.sip.unwrap_or(&DEFAULT_SIP_KEY)))),
    Sip128 => ("SipHash-2-4 (128)",State::Sip128(sip128::SipHasher24::new_with_key(p.sip.unwrap_or(&DEFAULT_SIP_KEY)))),
    Ap => ("AP",compatible(c"AP",0)?),
    Bkdr => ("BKDR",compatible(c"BKDR",0)?),
    Bernstein => ("Bernstein",compatible(c"Bernstein",0)?),
    Bernstein1 => ("Bernstein1",compatible(c"Bernstein1",0)?),
    Dek => ("DEK",compatible(c"DEK",0)?),
    Djb => ("DJB",compatible(c"DJB",0)?),
    Elf => ("ELF",compatible(c"ELF",0)?),
    Fnv1a32 => ("FNV-1a 32",compatible(c"FNV1a_32",0)?),
    Fnv32 => ("FNV 32",compatible(c"FNV32",0)?),
    Fnv1a64 => ("FNV-1a 64",compatible(c"FNV1a_64",0)?),
    Fnv64 => ("FNV 64",compatible(c"FNV64",0)?),
    Js => ("JS",compatible(c"JS",0)?),
    OneAtTime => ("OneAtTime",compatible(c"OneAtTime",0)?),
    Pjw => ("PJW",compatible(c"PJW",0)?),
    Rotating => ("Rotating",compatible(c"Rotating",0)?),
    Rs => ("RS",compatible(c"RS",0)?),
    Sdbm => ("SDBM",compatible(c"SDBM",0)?),
    ShiftXor => ("ShiftAndXor",compatible(c"ShiftAndXor",0)?),
    SuperFast => ("SuperFast",compatible(c"SuperFast",0)?),
    HmacSha256 => ("HMAC-SHA-256",mac!(sha2::Sha256,p)),
    HmacSha384 => ("HMAC-SHA-384",mac!(sha2::Sha384,p)),
    HmacSha512 => ("HMAC-SHA-512",mac!(sha2::Sha512,p)),
    HmacSha3 => ("HMAC-SHA3-256",mac!(sha3::Sha3_256,p)),
}

impl Extra {
    pub const fn buffered(self) -> bool {
        matches!(
            self,
            Self::Dek | Self::Murmur2 | Self::Murmur2_64 | Self::Jenkins3 | Self::SuperFast
        )
    }
    pub const fn seeded(self) -> bool {
        matches!(
            self,
            Self::Xx32
                | Self::Xx64
                | Self::Murmur2
                | Self::Murmur2_64
                | Self::Murmur3
                | Self::Murmur3X86
                | Self::Murmur3X64
                | Self::Jenkins3
        )
    }
    pub const fn hmac(self) -> bool {
        matches!(
            self,
            Self::HmacSha256 | Self::HmacSha384 | Self::HmacSha512 | Self::HmacSha3
        )
    }
    pub const fn sip(self) -> bool {
        matches!(self, Self::Sip64 | Self::Sip128)
    }
}
