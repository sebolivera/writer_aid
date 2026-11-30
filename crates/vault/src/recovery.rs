//! The 24-word recovery phrase: the vault key itself, written as BIP39 English words.

#[cfg(test)]
mod tests;

use core::fmt;

use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

use crate::error::VaultError;
use crate::keys::{KEY_LEN, MasterKey};

const WORD_LIST: &str = include_str!("recovery/english.txt");
const WORD_COUNT: usize = 24;
const BITS_PER_WORD: u32 = 11;
const LONGEST_WORD: usize = 8;

/// The vault key as 24 words; wiped from RAM on drop and never printed.
///
/// Anyone holding these words and the vault folder can read everything.
pub struct RecoveryPhrase {
    key: Zeroizing<[u8; KEY_LEN]>,
}

impl RecoveryPhrase {
    /// Reads a phrase typed by the writer; case and spacing do not matter.
    ///
    /// # Errors
    /// [`VaultError::PhraseLength`] unless there are 24 words,
    /// [`VaultError::UnknownWord`] with the 1-based position of a word not in the list,
    /// [`VaultError::PhraseChecksum`] when the words do not fit together (a typo).
    pub fn parse(text: &str) -> Result<Self, VaultError> {
        if text.split_whitespace().count() != WORD_COUNT {
            return Err(VaultError::PhraseLength);
        }
        let mut bytes = Zeroizing::new([0_u8; KEY_LEN + 1]);
        let mut slots = bytes.iter_mut();
        let mut pending: u32 = 0;
        let mut pending_bits: u32 = 0;
        for (position, word) in text.split_whitespace().enumerate() {
            let index = word_index(word).ok_or(VaultError::UnknownWord(position + 1))?;
            pending = (pending << BITS_PER_WORD) | index;
            pending_bits += BITS_PER_WORD;
            while pending_bits >= 8 {
                pending_bits -= 8;
                let [.., byte] = (pending >> pending_bits).to_be_bytes();
                if let Some(slot) = slots.next() {
                    *slot = byte;
                }
                pending &= (1 << pending_bits) - 1;
            }
        }
        let (key, checksum) = bytes
            .split_first_chunk::<KEY_LEN>()
            .ok_or(VaultError::PhraseLength)?;
        if checksum.first() != Some(&checksum_of(key)) {
            return Err(VaultError::PhraseChecksum);
        }
        Ok(Self {
            key: Zeroizing::new(*key),
        })
    }

    /// The 24 words separated by single spaces, for showing to the writer once.
    pub fn words(&self) -> Zeroizing<String> {
        let mut text = Zeroizing::new(String::with_capacity(WORD_COUNT * (LONGEST_WORD + 1)));
        let checksum = checksum_of(&self.key);
        let mut pending: u32 = 0;
        let mut pending_bits: u32 = 0;
        for byte in self.key.iter().chain([&checksum]) {
            pending = (pending << 8) | u32::from(*byte);
            pending_bits += 8;
            if pending_bits >= BITS_PER_WORD {
                pending_bits -= BITS_PER_WORD;
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(word_at(pending >> pending_bits));
                pending &= (1 << pending_bits) - 1;
            }
        }
        text
    }

    /// The phrase of an existing vault key.
    pub(crate) fn from_key(master: &MasterKey) -> Self {
        Self {
            key: Zeroizing::new(*master.as_bytes()),
        }
    }

    /// The vault key this phrase encodes.
    pub(crate) fn to_master_key(&self) -> MasterKey {
        MasterKey::from_bytes(&self.key)
    }
}

impl fmt::Debug for RecoveryPhrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryPhrase(..)")
    }
}

fn checksum_of(key: &[u8; KEY_LEN]) -> u8 {
    Sha256::digest(key).first().copied().unwrap_or_default()
}

fn word_index(word: &str) -> Option<u32> {
    let index = WORD_LIST
        .lines()
        .position(|candidate| candidate.eq_ignore_ascii_case(word))?;
    u32::try_from(index).ok()
}

fn word_at(index: u32) -> &'static str {
    usize::try_from(index)
        .ok()
        .and_then(|index| WORD_LIST.lines().nth(index))
        .unwrap_or_default()
}
