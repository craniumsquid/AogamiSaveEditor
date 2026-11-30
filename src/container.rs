//! The file around a save: encryption and the hash.
//!
//! Every `.sav` the game writes, game saves and the system save alike, is AES-256 in ECB mode
//! over the whole file, with no padding (the files are a multiple of 16 bytes). Decrypted:
//!
//! | Range | Contents |
//! | --- | --- |
//! | `0x00..0x14` | SHA-1 of everything from `0x40` to the end |
//! | `0x14..0x40` | Not covered by the hash; not understood. Carried through unchanged |
//! | `0x40..` | An Unreal Engine save (`GVAS`), see [`crate::gvas`] |
//!
//! The key is the ASCII text `0123456789abcdef` twice. It and the hash were first published
//! by zmbkilla's Aogami and fnr1r's Kadishutu; this code is this project's own.

use aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use aes::Aes256;
use anyhow::{bail, Result};
use sha1::{Digest, Sha1};

pub const KEY: &[u8; 32] = b"0123456789abcdef0123456789abcdef";
pub const BLOCK: usize = 16;
pub const HASH_LEN: usize = 20;
/// Where the hashed part, and the Unreal save, begin.
pub const HASHED_FROM: usize = 0x40;
pub const MAGIC: &[u8; 4] = b"GVAS";

fn cipher() -> Aes256 {
    Aes256::new(GenericArray::from_slice(KEY))
}

fn check_len(bytes: &[u8]) -> Result<()> {
    if bytes.len() < HASHED_FROM + MAGIC.len() {
        bail!("{} bytes is too short to be a save", bytes.len());
    }
    if !bytes.len().is_multiple_of(BLOCK) {
        bail!(
            "{} bytes is not a whole number of 16-byte blocks, so it isn't an encrypted save",
            bytes.len()
        );
    }
    Ok(())
}

/// Decrypts a whole file.
pub fn decrypt(bytes: &[u8]) -> Result<Vec<u8>> {
    check_len(bytes)?;
    let cipher = cipher();
    let mut out = bytes.to_vec();
    for block in out.chunks_exact_mut(BLOCK) {
        cipher.decrypt_block(GenericArray::from_mut_slice(block));
    }
    Ok(out)
}

/// Encrypts a whole file, as it is: see [`seal`] for one the game will accept.
pub fn encrypt(plain: &[u8]) -> Result<Vec<u8>> {
    check_len(plain)?;
    let cipher = cipher();
    let mut out = plain.to_vec();
    for block in out.chunks_exact_mut(BLOCK) {
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
    }
    Ok(out)
}

/// Whether these bytes are a save already decrypted, as the research tools write them.
pub fn is_decrypted(bytes: &[u8]) -> bool {
    bytes.get(HASHED_FROM..HASHED_FROM + MAGIC.len()) == Some(MAGIC.as_slice())
}

/// The hash the game expects at the start of decrypted contents.
pub fn hash(plain: &[u8]) -> [u8; HASH_LEN] {
    let digest = Sha1::digest(&plain[HASHED_FROM..]);
    let mut out = [0; HASH_LEN];
    out.copy_from_slice(&digest);
    out
}

/// Whether the stored hash matches the contents.
pub fn hash_ok(plain: &[u8]) -> bool {
    plain.len() > HASHED_FROM && plain[..HASH_LEN] == hash(plain)
}

/// Brings the stored hash up to date.
pub fn rehash(plain: &mut [u8]) {
    let hash = hash(plain);
    plain[..HASH_LEN].copy_from_slice(&hash);
}

/// The decrypted contents of a file, whether it was encrypted or not, and whether it was.
pub fn open(bytes: &[u8]) -> Result<(Vec<u8>, bool)> {
    if is_decrypted(bytes) {
        return Ok((bytes.to_vec(), false));
    }
    let plain = decrypt(bytes)?;
    if !is_decrypted(&plain) {
        bail!("this isn't a Shin Megami Tensei V save: no GVAS signature after decrypting it");
    }
    Ok((plain, true))
}

/// The file the game reads for these contents: the hash brought up to date, then encrypted.
pub fn seal(plain: &[u8]) -> Result<Vec<u8>> {
    let mut plain = plain.to_vec();
    rehash(&mut plain);
    encrypt(&plain)
}
