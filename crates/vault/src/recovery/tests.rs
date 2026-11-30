use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

use super::{RecoveryPhrase, WORD_LIST};
use crate::error::VaultError;
use crate::hex;

const WORD_LIST_SHA256: &str = "2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda";

/// The 256-bit English vectors of the official BIP39 test suite (trezor/python-mnemonic).
const VECTORS: [(&str, &str); 8] = [
    (
        "0000000000000000000000000000000000000000000000000000000000000000",
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon \
         abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon \
         abandon art",
    ),
    (
        "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f",
        "legal winner thank year wave sausage worth useful legal winner thank year wave sausage \
         worth useful legal winner thank year wave sausage worth title",
    ),
    (
        "8080808080808080808080808080808080808080808080808080808080808080",
        "letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount \
         doctor acoustic avoid letter advice cage absurd amount doctor acoustic bless",
    ),
    (
        "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo \
         zoo vote",
    ),
    (
        "68a79eaca2324873eacc50cb9c6eca8cc68ea5d936f98787c60c7ebc74e6ce7c",
        "hamster diagram private dutch cause delay private meat slide toddler razor book happy \
         fancy gospel tennis maple dilemma loan word shrug inflict delay length",
    ),
    (
        "9f6a2878b2520799a44ef18bc7df394e7061a224d2c33cd015b157d746869863",
        "panda eyebrow bullet gorilla call smoke muffin taste mesh discover soft ostrich alcohol \
         speed nation flash devote level hobby quick inner drive ghost inside",
    ),
    (
        "066dca1a2bb7e8a1db2832148ce9933eea0f3ac9548d793112d9a95c9407efad",
        "all hour make first leader extend hole alien behind guard gospel lava path output census \
         museum junior mass reopen famous sing advance salt reform",
    ),
    (
        "f585c11aec520db57dd353c69554b21a89b20fb0650966fa0a9d6f74fd989d8f",
        "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing \
         screen patrol group space point ten exist slush involve unfold",
    ),
];

#[test]
fn word_list_is_the_official_one() {
    let digest = Sha256::digest(WORD_LIST.as_bytes());
    assert_eq!(
        hex::encode(&digest),
        WORD_LIST_SHA256,
        "english.txt is byte-identical"
    );
    let words: Vec<&str> = WORD_LIST.lines().collect();
    assert_eq!(words.len(), 2048, "2048 words");
    assert!(
        words.is_sorted_by(|first, second| first < second),
        "sorted and unique"
    );
    assert!(
        words.iter().all(|word| word.len() <= super::LONGEST_WORD),
        "capacity holds"
    );
}

#[test]
fn official_vectors_encode_and_decode() {
    for (entropy, words) in VECTORS {
        let key = hex::decode::<32>(entropy).unwrap();
        let phrase = RecoveryPhrase {
            key: Zeroizing::new(key),
        };
        assert_eq!(phrase.words().as_str(), words, "entropy {entropy} encodes");
        let parsed = RecoveryPhrase::parse(words).unwrap();
        assert_eq!(*parsed.key, key, "words decode back to entropy {entropy}");
    }
}

#[test]
fn parse_forgives_case_and_spacing() {
    let (entropy, words) = VECTORS[4];
    let messy = format!("  {}\n", words.to_uppercase().replace(' ', "   \t"));
    let parsed = RecoveryPhrase::parse(&messy).unwrap();
    assert_eq!(hex::encode(parsed.key.as_slice()), entropy, "same key");
}

#[test]
fn parse_rejects_bad_phrases() {
    let (_, words) = VECTORS[0];
    let short = words.rsplit_once(' ').unwrap().0;
    assert!(
        matches!(RecoveryPhrase::parse(short), Err(VaultError::PhraseLength)),
        "23 words"
    );
    let unknown = words
        .replacen("abandon", "abandonn", 5)
        .replacen("abandonn", "abandon", 4);
    assert!(
        matches!(
            RecoveryPhrase::parse(&unknown),
            Err(VaultError::UnknownWord(5))
        ),
        "fifth word is not in the list"
    );
    let typo = words.replace(" art", " zoo");
    assert!(
        matches!(
            RecoveryPhrase::parse(&typo),
            Err(VaultError::PhraseChecksum)
        ),
        "checksum catches a wrong last word"
    );
}

#[test]
fn debug_hides_the_words() {
    let phrase = RecoveryPhrase::parse(VECTORS[1].1).unwrap();
    assert_eq!(
        format!("{phrase:?}"),
        "RecoveryPhrase(..)",
        "no words in Debug"
    );
}
