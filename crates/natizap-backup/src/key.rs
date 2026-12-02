//! The backup key: backups are sealed with its public half, kept in the
//! settings, so they run unattended; only its secret half, which natizap
//! shows once and never keeps, opens them.

use std::io::{BufRead, Write};
use std::str::FromStr as _;

use age::secrecy::ExposeSecret as _;
use age::stream::{StreamReader, StreamWriter};
use age::{Decryptor, Encryptor, pq};

use crate::BackupError;

/// The secret half: what the user keeps to restore.
pub(crate) struct BackupKey(pq::Identity);

impl BackupKey {
    /// A new key, and its public half.
    pub(crate) fn generate() -> (Self, Lock) {
        let identity = pq::Identity::generate();
        let lock = Lock(identity.to_public());
        (Self(identity), lock)
    }

    /// Reads a key as [`Self::text`] wrote it, ignoring spaces and line
    /// breaks a copy may have picked up.
    pub(crate) fn parse(text: &str) -> Result<Self, BackupError> {
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        pq::Identity::from_str(&compact.to_uppercase())
            .map(Self)
            .map_err(|_| BackupError::BadKey)
    }

    /// The key as the user writes it down.
    pub(crate) fn text(&self) -> String {
        self.0.to_string().expose_secret().to_owned()
    }

    /// Opens a backup sealed with this key's lock.
    pub(crate) fn open<R: BufRead>(&self, sealed: R) -> Result<StreamReader<R>, BackupError> {
        let decryptor = Decryptor::new_buffered(sealed).map_err(|_| BackupError::NotABackup)?;
        decryptor
            .decrypt(std::iter::once(&self.0 as &dyn age::Identity))
            .map_err(|_| BackupError::WrongKey)
    }
}

impl std::fmt::Debug for BackupKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BackupKey(..)")
    }
}

/// The public half: seals backups, opens none.
#[derive(Clone)]
pub(crate) struct Lock(pq::Recipient);

impl Lock {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        pq::Recipient::from_str(text.trim()).ok().map(Self)
    }

    pub(crate) fn text(&self) -> String {
        self.0.to_string()
    }

    /// Seals what is written to `out`; the writer's `finish` ends it.
    pub(crate) fn seal<W: Write>(&self, out: W) -> Result<StreamWriter<W>, BackupError> {
        Encryptor::with_recipients(std::iter::once(&self.0 as &dyn age::Recipient))
            .map_err(|error| BackupError::Seal(error.to_string()))?
            .wrap_output(out)
            .map_err(|error| BackupError::Seal(error.to_string()))
    }
}

impl std::fmt::Debug for Lock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Lock(..)")
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn opens_only_with_its_own_key() -> Result<(), Box<dyn std::error::Error>> {
        let (key, lock) = BackupKey::generate();
        let mut sealed = lock.seal(Vec::new())?;
        sealed.write_all(b"hello")?;
        let sealed = sealed.finish()?;
        let mut opened = Vec::new();
        key.open(sealed.as_slice())?.read_to_end(&mut opened)?;
        assert_eq!(opened, b"hello");
        let (other, _) = BackupKey::generate();
        assert!(matches!(
            other.open(sealed.as_slice()),
            Err(BackupError::WrongKey)
        ));
        Ok(())
    }

    #[test]
    fn reads_a_key_back_however_it_was_copied() {
        let (key, lock) = BackupKey::generate();
        let text = key.text();
        let (head, tail) = text.split_at(20);
        let copied = format!("  {}\n{} ", head.to_lowercase(), tail);
        assert_eq!(
            BackupKey::parse(&copied).map(|key| key.text()).ok(),
            Some(text)
        );
        assert!(Lock::parse(&lock.text()).is_some());
        assert!(matches!(
            BackupKey::parse("AGE-SECRET-KEY-PQ-1XYZ"),
            Err(BackupError::BadKey)
        ));
    }
}
