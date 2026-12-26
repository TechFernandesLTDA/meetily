//! API keys live in the system vault (macOS Keychain, Windows Credential Manager, Secret
//! Service on Linux), not in the database file.
//!
//! The vault can be missing (a Linux desktop without a keyring) or refuse access. Then the
//! callers keep using the database column, as before: a user must never lose a key because
//! of where it is kept. Names and errors may be logged; values never are.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::sync_ext::LockExt;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("system vault unavailable: {0}")]
pub struct VaultError(String);

trait Backend: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<String>, VaultError>;
    fn set(&self, name: &str, value: &str) -> Result<(), VaultError>;
    fn delete(&self, name: &str) -> Result<(), VaultError>;
}

struct SystemVault {
    service: String,
}

impl SystemVault {
    fn entry(&self, name: &str) -> Result<keyring::Entry, VaultError> {
        keyring::Entry::new(&self.service, name).map_err(vault_error)
    }
}

/// The variants that carry the stored value are described without it.
fn vault_error(error: keyring::Error) -> VaultError {
    VaultError(match error {
        keyring::Error::BadEncoding(_) => "stored value is not text".to_string(),
        keyring::Error::Ambiguous(_) => "more than one entry with this name".to_string(),
        other => other.to_string(),
    })
}

impl Backend for SystemVault {
    fn get(&self, name: &str) -> Result<Option<String>, VaultError> {
        match self.entry(name)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(vault_error(error)),
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), VaultError> {
        self.entry(name)?.set_password(value).map_err(vault_error)
    }

    fn delete(&self, name: &str) -> Result<(), VaultError> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(vault_error(error)),
        }
    }
}

/// Vault with a copy in memory: the live help reads the key on every suggestion, and each
/// vault read is a call to another process.
#[derive(Clone)]
pub struct Vault {
    backend: Arc<dyn Backend>,
    cache: Arc<Mutex<HashMap<String, Option<String>>>>,
}

impl Vault {
    fn new(backend: Arc<dyn Backend>) -> Self {
        Self { backend, cache: Arc::default() }
    }

    /// Vault calls block, and on macOS may wait for the user to answer a prompt.
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn Backend) -> Result<T, VaultError> + Send + 'static,
    ) -> Result<T, VaultError> {
        let backend = self.backend.clone();
        tokio::task::spawn_blocking(move || work(backend.as_ref()))
            .await
            .map_err(|_| VaultError("the vault call stopped".to_string()))?
    }

    pub async fn get(&self, name: &str) -> Result<Option<String>, VaultError> {
        if let Some(known) = self.cache.lock_or_recover().get(name) {
            return Ok(known.clone());
        }
        let wanted = name.to_string();
        let value = self.run(move |backend| backend.get(&wanted)).await?;
        self.cache.lock_or_recover().insert(name.to_string(), value.clone());
        Ok(value)
    }

    /// Stores the value and reads it back from the vault itself: only then may the caller
    /// erase another copy.
    pub async fn set(&self, name: &str, value: &str) -> Result<(), VaultError> {
        self.cache.lock_or_recover().remove(name);
        let (target, wanted) = (name.to_string(), value.to_string());
        self.run(move |backend| {
            backend.set(&target, &wanted)?;
            match backend.get(&target)? {
                Some(stored) if stored == wanted => Ok(()),
                _ => Err(VaultError("the value read back is different".to_string())),
            }
        })
        .await?;
        self.cache.lock_or_recover().insert(name.to_string(), Some(value.to_string()));
        Ok(())
    }

    pub async fn delete(&self, name: &str) -> Result<(), VaultError> {
        self.cache.lock_or_recover().remove(name);
        let target = name.to_string();
        self.run(move |backend| backend.delete(&target)).await
    }
}

static VAULT: OnceLock<Vault> = OnceLock::new();

/// Called once at start. `service` is the bundle identifier, so a development build does
/// not touch the keys of the installed app.
pub fn init(service: &str) {
    let _ = VAULT.set(Vault::new(Arc::new(SystemVault { service: service.to_string() })));
}

/// `None` in tests and before `init`: the callers then use the database.
pub fn vault() -> Option<&'static Vault> {
    VAULT.get()
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    #[derive(Default)]
    struct MemoryVault {
        values: Mutex<HashMap<String, String>>,
        broken: bool,
    }

    impl MemoryVault {
        fn check(&self) -> Result<(), VaultError> {
            if self.broken { Err(VaultError("locked".into())) } else { Ok(()) }
        }
    }

    impl Backend for MemoryVault {
        fn get(&self, name: &str) -> Result<Option<String>, VaultError> {
            self.check()?;
            Ok(self.values.lock_or_recover().get(name).cloned())
        }
        fn set(&self, name: &str, value: &str) -> Result<(), VaultError> {
            self.check()?;
            self.values.lock_or_recover().insert(name.into(), value.into());
            Ok(())
        }
        fn delete(&self, name: &str) -> Result<(), VaultError> {
            self.check()?;
            self.values.lock_or_recover().remove(name);
            Ok(())
        }
    }

    pub fn memory() -> Vault {
        Vault::new(Arc::new(MemoryVault::default()))
    }

    pub fn broken() -> Vault {
        Vault::new(Arc::new(MemoryVault { broken: true, ..Default::default() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn values_are_kept_replaced_and_deleted() {
        let vault = testing::memory();
        assert_eq!(vault.get("a").await.unwrap(), None);
        vault.set("a", "one").await.unwrap();
        vault.set("a", "two").await.unwrap();
        assert_eq!(vault.get("a").await.unwrap().as_deref(), Some("two"));
        vault.delete("a").await.unwrap();
        assert_eq!(vault.get("a").await.unwrap(), None);
        assert!(testing::broken().set("a", "one").await.is_err());
    }

    /// Uses the real vault of this computer, under a name of its own, and cleans up.
    /// `cargo test -p meetily --lib real_vault -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn real_vault_round_trip() {
        let vault = Vault::new(Arc::new(SystemVault { service: "com.techfernandes.meetilylive.teste".into() }));
        vault.set("teste/ida-e-volta", "valor de teste").await.unwrap();
        vault.cache.lock_or_recover().clear();
        assert_eq!(vault.get("teste/ida-e-volta").await.unwrap().as_deref(), Some("valor de teste"));
        vault.delete("teste/ida-e-volta").await.unwrap();
        assert_eq!(vault.get("teste/ida-e-volta").await.unwrap(), None);
    }
}
