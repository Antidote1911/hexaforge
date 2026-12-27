//! Known-key decryption of a user-supplied buffer. The key is session state,
//! never a graph value, node property, link, history entry or serialized field.
mod session;
use crate::interface::tr;
use aes::{
    Aes128, Aes192, Aes256,
    cipher::{
        AsyncStreamCipher, BlockDecryptMut, KeyInit, KeyIvInit, StreamCipher,
        block_padding::NoPadding, consts::*,
    },
};
use aes_gcm::{AesGcm, aead::AeadInPlace};
use ccm::Ccm;
pub(super) use session::{Keys, Session};
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Ecb,
    Cbc,
    Cfb,
    Ctr,
    Gcm,
    Ccm,
    Ofb,
}

use Mode::*;

impl Mode {
    pub const ALL: [Self; 7] = [Ecb, Cbc, Cfb, Ctr, Gcm, Ccm, Ofb];
    pub fn name(self) -> &'static str {
        match self {
            Ecb => "ECB",
            Cbc => "CBC",
            Cfb => "CFB128",
            Ctr => "CTR",
            Gcm => "GCM",
            Ccm => "CCM",
            Ofb => "OFB",
        }
    }
    pub fn required(self, port: usize) -> bool {
        match port {
            0 => !matches!(self, Ecb | Ccm),
            1 => self == Ccm,
            2 => true,
            3 => matches!(self, Gcm | Ccm),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Config {
    pub mode: Mode,
    pub bits: usize,
}

impl Config {
    pub const BITS: [usize; 3] = [128, 192, 256];
    pub fn read(text: &str) -> Option<Self> {
        let (mode, bits) = text.split_once(' ')?;
        Some(Self {
            mode: Mode::ALL.into_iter().find(|m| m.name() == mode)?,
            bits: Self::BITS.into_iter().find(|v| v.to_string() == bits)?,
        })
    }
    pub fn label(self) -> String {
        format!("{} {}", self.mode.name(), self.bits)
    }

    pub fn decrypt(
        self,
        key: &[u8],
        [iv, nonce, data, tag, aad]: [&[u8]; 5],
    ) -> Result<Vec<u8>, &'static str> {
        let bad_key = tr("Longueur de clé AES incorrecte.");
        let invalid = tr("Paramètres AES incompatibles.");
        let failed = tr("Échec de l’authentification. Aucun octet restitué.");
        if !Self::BITS.contains(&self.bits) || key.len() != self.bits / 8 {
            return Err(bad_key);
        }
        if data.is_empty() {
            return Err(tr("Les données chiffrées sont vides."));
        }
        if matches!(self.mode, Ecb | Cbc) && !data.len().is_multiple_of(16) {
            return Err(tr("Des blocs entiers de 16 octets sont requis."));
        }
        if matches!(self.mode, Gcm | Ccm) && tag.len() != 16 {
            return Err(tr("Une étiquette de 16 octets est requise."));
        }
        if !matches!(self.mode, Gcm | Ccm) && (!tag.is_empty() || !aad.is_empty()) {
            return Err(tr("Étiquette et données associées exigent GCM ou CCM."));
        }
        if (self.mode != Ccm && !nonce.is_empty())
            || (matches!(self.mode, Ecb | Ccm) && !iv.is_empty())
        {
            return Err(invalid);
        }
        if matches!(self.mode, Cbc | Cfb | Ctr | Ofb) && iv.len() != 16 {
            return Err(tr("Un vecteur initial de 16 octets est requis."));
        }
        let mut output = Zeroizing::new(data.to_vec());
        // All operations, including authentication, are performed by RustCrypto.
        macro_rules! authenticated {
            ($aead:ty, $n:expr) => {
                <$aead>::new_from_slice(key)
                    .map_err(|_| bad_key)?
                    .decrypt_in_place_detached($n.into(), aad, &mut output, tag.into())
                    .map_err(|_| failed)?
            };
        }
        macro_rules! apply {
            ($cipher:ty) => {
                match self.mode {
                    Ecb => {ecb::Decryptor::<$cipher>::new_from_slice(key).map_err(|_|bad_key)?
                        .decrypt_padded_mut::<NoPadding>(&mut output).map_err(|_|invalid)?;}
                    Cbc => {cbc::Decryptor::<$cipher>::new_from_slices(key,iv).map_err(|_|invalid)?
                        .decrypt_padded_mut::<NoPadding>(&mut output).map_err(|_|invalid)?;}
                    Cfb => cfb_mode::Decryptor::<$cipher>::new_from_slices(key,iv).map_err(|_|invalid)?.decrypt(&mut output),
                    Ctr => ctr::Ctr128BE::<$cipher>::new_from_slices(key,iv).map_err(|_|invalid)?.try_apply_keystream(&mut output).map_err(|_|invalid)?,
                    Ofb => ofb::Ofb::<$cipher>::new_from_slices(key,iv).map_err(|_|invalid)?.try_apply_keystream(&mut output).map_err(|_|invalid)?,
                    Gcm => match iv.len() {
                        12 => authenticated!(AesGcm<$cipher,U12>,iv),
                        16 => authenticated!(AesGcm<$cipher,U16>,iv),
                        _ => return Err(tr("GCM attend un vecteur de 12 ou 16 octets.")),
                    },
                    Ccm => match nonce.len() {
                        7 => authenticated!(Ccm<$cipher,U16,U7>,nonce),
                        8 => authenticated!(Ccm<$cipher,U16,U8>,nonce),
                        9 => authenticated!(Ccm<$cipher,U16,U9>,nonce),
                        10 => authenticated!(Ccm<$cipher,U16,U10>,nonce),
                        11 => authenticated!(Ccm<$cipher,U16,U11>,nonce),
                        12 => authenticated!(Ccm<$cipher,U16,U12>,nonce),
                        13 if data.len() < 65536 => authenticated!(Ccm<$cipher,U16,U13>,nonce),
                        13 => return Err(tr("CCM avec un nonce de 13 octets accepte au plus 65 535 octets.")),
                        _ => return Err(tr("CCM attend un nonce de 7 à 13 octets.")),
                    },
                }
            }
        }
        match self.bits {
            128 => apply!(Aes128),
            192 => apply!(Aes192),
            256 => apply!(Aes256),
            _ => return Err(bad_key),
        }
        Ok(std::mem::take(&mut *output))
    }
}

#[cfg(test)]
mod tests;
