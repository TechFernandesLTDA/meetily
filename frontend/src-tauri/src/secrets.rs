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
    cache: Arc<Mutex<Cache>>,
}

#[derive(Default)]
struct Cache {
    known: HashMap<String, Option<String>>,
    /// Grows on every change, so a slow read does not put back a value that was replaced.
    changes: u64,
}

impl Cache {
    fn forget(&mut self, name: &str) {
        self.known.remove(name);
        self.changes += 1;
    }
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
        let seen = {
            let cache = self.cache.lock_or_recover();
            if let Some(known) = cache.known.get(name) {
                return Ok(known.clone());
            }
            cache.changes
        };
        let wanted = name.to_string();
        let value = self.run(move |backend| backend.get(&wanted)).await?;
        let mut cache = self.cache.lock_or_recover();
        if cache.changes == seen {
            cache.known.insert(name.to_string(), value.clone());
        }
        Ok(value)
    }

    /// Stores the value and reads it back from the vault itself: only then may the caller
    /// erase another copy.
    pub async fn set(&self, name: &str, value: &str) -> Result<(), VaultError> {
        self.cache.lock_or_recover().forget(name);
        let (target, wanted) = (name.to_string(), value.to_string());
        self.run(move |backend| {
            backend.set(&target, &wanted)?;
            match backend.get(&target)? {
                Some(stored) if stored == wanted => Ok(()),
                _ => Err(VaultError("the value read back is different".to_string())),
            }
        })
        .await?;
        // A read that began before the write ended may have cached the old value.
        self.cache.lock_or_recover().forget(name);
        Ok(())
    }

    pub async fn delete(&self, name: &str) -> Result<(), VaultError> {
        self.cache.lock_or_recover().forget(name);
        let target = name.to_string();
        let result = self.run(move |backend| backend.delete(&target)).await;
        self.cache.lock_or_recover().forget(name);
        result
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
        vault.cache.lock_or_recover().known.clear();
        assert_eq!(vault.get("teste/ida-e-volta").await.unwrap().as_deref(), Some("valor de teste"));
        vault.delete("teste/ida-e-volta").await.unwrap();
        assert_eq!(vault.get("teste/ida-e-volta").await.unwrap(), None);
    }

    /// Hands over the old value only after a new one was saved.
    struct SlowRead {
        value: Mutex<Option<String>>,
        started: std::sync::mpsc::Sender<()>,
        go_on: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
    }

    impl Backend for SlowRead {
        fn get(&self, _: &str) -> Result<Option<String>, VaultError> {
            let value = self.value.lock_or_recover().clone();
            let wait = self.go_on.lock_or_recover().take();
            if let Some(wait) = wait {
                self.started.send(()).unwrap();
                wait.recv().unwrap();
            }
            Ok(value)
        }
        fn set(&self, _: &str, value: &str) -> Result<(), VaultError> {
            *self.value.lock_or_recover() = Some(value.to_string());
            Ok(())
        }
        fn delete(&self, _: &str) -> Result<(), VaultError> {
            *self.value.lock_or_recover() = None;
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_slow_read_does_not_bring_back_a_replaced_key() {
        let (started, has_started) = std::sync::mpsc::channel();
        let (release, go_on) = std::sync::mpsc::channel();
        let vault = Vault::new(Arc::new(SlowRead { value: Mutex::new(Some("antiga".into())), started, go_on: Mutex::new(Some(go_on)) }));
        let reader = tokio::spawn({
            let vault = vault.clone();
            async move { vault.get("chave").await }
        });
        tokio::task::spawn_blocking(move || has_started.recv().unwrap()).await.unwrap();
        vault.set("chave", "nova").await.unwrap();
        release.send(()).unwrap();
        assert_eq!(reader.await.unwrap().unwrap().as_deref(), Some("antiga"));
        assert_eq!(vault.get("chave").await.unwrap().as_deref(), Some("nova"));
    }
}
