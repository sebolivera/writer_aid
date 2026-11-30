//! The unlocked vault: the only way to read or write objects.

pub(crate) mod peek;
mod recover;
#[cfg(test)]
mod tests;

use core::fmt;
use std::path::{Path, PathBuf};

use secrecy::SecretString;
use wa_domain::{Id, VaultId};
use zeroize::Zeroizing;

use crate::envelope::{self, Address, MAX_ENVELOPE, ObjectKind};
use crate::error::VaultError;
use crate::fsx;
use crate::header::{Header, MAX_HEADER_LEN, Profile};
use crate::kdf::KdfParams;
use crate::keys::{MasterKey, ObjectKey};
use crate::layout;
use crate::recovery::RecoveryPhrase;

const SECRET_ID: [u8; 16] = [0; 16];

/// An unlocked vault. Dropping it wipes its keys from RAM: that is how the app locks.
pub struct Vault {
    dir: PathBuf,
    header: Header,
    master: MasterKey,
    objects: ObjectKey,
}

impl Vault {
    /// Creates a vault in `dir` and returns it unlocked, with its recovery phrase.
    ///
    /// # Errors
    /// [`VaultError::AlreadyExists`] if `dir` holds a header or objects,
    /// [`VaultError::KdfSettings`] if `kdf` is out of range or, for [`Profile::Real`],
    /// below the floor (so [`KdfParams::fast_insecure`] is refused); I/O errors.
    pub fn create(
        dir: &Path,
        passphrase: &SecretString,
        profile: Profile,
        kdf: KdfParams,
    ) -> Result<(Self, RecoveryPhrase), VaultError> {
        if Self::exists(dir) || layout::has_objects(dir)? {
            return Err(VaultError::AlreadyExists);
        }
        let master = MasterKey::random()?;
        let vault_id = VaultId::random().map_err(|_err| VaultError::Random)?;
        let header =
            Header::fresh(vault_id, profile, &master)?.with_passphrase(&master, passphrase, kdf)?;
        recover::save_new(dir, &header)?;
        let phrase = RecoveryPhrase::from_key(&master);
        Ok((Self::assemble(dir, header, master)?, phrase))
    }

    /// Whether `dir` holds a vault header.
    pub fn exists(dir: &Path) -> bool {
        layout::header_path(dir).is_file()
    }

    /// Reads the plain header of the vault in `dir`, without unlocking it.
    ///
    /// # Errors
    /// [`VaultError::NotFound`] without a header; [`VaultError::BadHeader`] or
    /// [`VaultError::UnsupportedFormat`] when it cannot be used; I/O errors.
    pub fn read_header(dir: &Path) -> Result<Header, VaultError> {
        let path = layout::header_path(dir);
        let bytes = layout::read_limited(&path, MAX_HEADER_LEN)?.ok_or(VaultError::NotFound)?;
        Header::parse(&bytes)
    }

    /// Unlocks the vault in `dir` with its passphrase.
    ///
    /// # Errors
    /// [`VaultError::BadSecret`] for a wrong passphrase or an altered header,
    /// plus the errors of [`Vault::read_header`].
    pub fn unlock(dir: &Path, passphrase: &SecretString) -> Result<Self, VaultError> {
        let header = Self::read_header(dir)?;
        let master = header.unlock(passphrase)?;
        Self::assemble(dir, header, master)
    }

    /// Unlocks with the recovery phrase and replaces the passphrase.
    ///
    /// A missing or unreadable header is rebuilt from the objects, marked [`Profile::Real`].
    ///
    /// # Errors
    /// [`VaultError::BadSecret`] if the phrase belongs to another vault,
    /// [`VaultError::NotFound`] if `dir` holds neither header nor objects,
    /// [`VaultError::KdfSettings`] as for [`Vault::create`]; I/O errors.
    pub fn recover(
        dir: &Path,
        phrase: &RecoveryPhrase,
        new_passphrase: &SecretString,
        kdf: KdfParams,
    ) -> Result<Self, VaultError> {
        let master = phrase.to_master_key();
        let header = recover::header_for(dir, &master)?;
        let header = header.with_passphrase(&master, new_passphrase, kdf)?;
        recover::save(dir, &header)?;
        Self::assemble(dir, header, master)
    }

    /// This vault with `vault.json` read again, after sync replaced it (a new passphrase
    /// set on another device, for example). The keys stay the same.
    ///
    /// # Errors
    /// [`VaultError::BadSecret`] if the new header belongs to another vault or key,
    /// plus the errors of [`Vault::read_header`].
    pub fn reread_header(&self) -> Result<Self, VaultError> {
        let header = recover::same_vault(Self::read_header(&self.dir)?, self)?;
        let master = MasterKey::from_bytes(self.master.as_bytes());
        Self::assemble(&self.dir, header, master)
    }

    /// Replaces the passphrase; the recovery phrase stays valid.
    ///
    /// # Errors
    /// [`VaultError::KdfSettings`] as for [`Vault::create`]; I/O errors.
    pub fn change_passphrase(
        &mut self,
        new_passphrase: &SecretString,
        kdf: KdfParams,
    ) -> Result<(), VaultError> {
        let header = self
            .header
            .with_passphrase(&self.master, new_passphrase, kdf)?;
        recover::save(&self.dir, &header)?;
        self.header = header;
        Ok(())
    }

    /// Real writing or synthetic data; the app's dev-vault fence checks this.
    pub const fn profile(&self) -> Profile {
        self.header.profile()
    }

    /// The vault's id.
    pub const fn vault_id(&self) -> VaultId {
        self.header.vault_id()
    }

    /// The vault folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Encrypts `data` into the object file of `id`, replacing it atomically.
    ///
    /// # Errors
    /// [`VaultError::NotStored`] for [`ObjectKind::Secret`], [`VaultError::TooLarge`]
    /// above [`MAX_PAYLOAD`](crate::MAX_PAYLOAD) bytes; I/O errors.
    pub fn write<K>(&self, kind: ObjectKind, id: &Id<K>, data: &[u8]) -> Result<(), VaultError> {
        let path = layout::object_path(&self.dir, kind, id.as_bytes())?;
        let sealed = envelope::seal(&self.objects, &self.address(kind, id.as_bytes()), data)?;
        fsx::write_atomic(&path, &sealed)?;
        Ok(())
    }

    /// Reads and decrypts the object `id`, or `None` if its file does not exist.
    ///
    /// # Errors
    /// [`VaultError::Damaged`] if the file was altered, truncated, renamed or comes from
    /// another vault; [`VaultError::NotStored`] for [`ObjectKind::Secret`]; I/O errors.
    pub fn read<K>(
        &self,
        kind: ObjectKind,
        id: &Id<K>,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, VaultError> {
        let path = layout::object_path(&self.dir, kind, id.as_bytes())?;
        let Some(bytes) = layout::read_limited(&path, MAX_ENVELOPE)? else {
            return Ok(None);
        };
        envelope::open(&self.objects, &self.address(kind, id.as_bytes()), &bytes).map(Some)
    }

    /// Deletes the object file of `id`; succeeds if it is already gone.
    ///
    /// # Errors
    /// [`VaultError::NotStored`] for [`ObjectKind::Secret`]; I/O errors.
    pub fn delete<K>(&self, kind: ObjectKind, id: &Id<K>) -> Result<(), VaultError> {
        fsx::remove_optional(&layout::object_path(&self.dir, kind, id.as_bytes())?)?;
        Ok(())
    }

    /// Raw ids of the objects of one kind, sorted; foreign and conflict files are skipped.
    ///
    /// # Errors
    /// [`VaultError::NotStored`] for [`ObjectKind::Secret`]; I/O errors.
    pub fn list(&self, kind: ObjectKind) -> Result<Vec<[u8; 16]>, VaultError> {
        layout::list(&self.dir, kind)
    }

    /// Encrypts a device-local secret, such as a remote's token, for storage outside the folder.
    ///
    /// # Errors
    /// [`VaultError::TooLarge`] above [`MAX_PAYLOAD`](crate::MAX_PAYLOAD) bytes.
    pub fn seal(&self, data: &[u8]) -> Result<Vec<u8>, VaultError> {
        envelope::seal(
            &self.objects,
            &self.address(ObjectKind::Secret, &SECRET_ID),
            data,
        )
    }

    /// Decrypts bytes made by [`Vault::seal`] of this vault.
    ///
    /// # Errors
    /// [`VaultError::Damaged`] if they were altered or sealed by another vault.
    pub fn open(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, VaultError> {
        envelope::open(
            &self.objects,
            &self.address(ObjectKind::Secret, &SECRET_ID),
            sealed,
        )
    }

    fn assemble(dir: &Path, header: Header, master: MasterKey) -> Result<Self, VaultError> {
        let objects = master.object_key(&header.vault_id())?;
        Ok(Self {
            dir: dir.to_path_buf(),
            header,
            master,
            objects,
        })
    }

    const fn address(&self, kind: ObjectKind, object: &[u8; 16]) -> Address {
        Address {
            kind,
            vault: *self.header.vault_id().as_bytes(),
            object: *object,
        }
    }
}

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vault")
            .field("dir", &self.dir)
            .field("vault_id", &self.vault_id())
            .field("profile", &self.profile())
            .finish_non_exhaustive()
    }
}
