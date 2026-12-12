use directories::ProjectDirs;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedConfig {
    pub blocked_domains: Vec<String>,
    pub is_blocking_enabled: bool,
    pub is_password_enabled: bool,
    pub password_salt: Option<String>,
    pub password_hash: Option<String>,
    #[serde(default)]
    pub auto_update_enabled: bool,
}

impl Default for PersistedConfig {
    fn default() -> Self {
        Self {
            blocked_domains: Vec::new(),
            is_blocking_enabled: true,
            is_password_enabled: false,
            password_salt: None,
            password_hash: None,
            auto_update_enabled: false,
        }
    }
}

/// Public snapshot sent to the frontend (never exposes password hash or salt).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicState {
    pub blocked_domains: Vec<String>,
    pub applied_domains: Vec<String>,
    pub is_blocking_enabled: bool,
    pub is_password_enabled: bool,
    pub is_unlocked: bool,
    pub has_pending_changes: bool,
    pub auto_update_enabled: bool,
}

pub struct BlockerStore {
    pub config: PersistedConfig,
    pub applied_domains: Vec<String>,
    pub applied_blocking_enabled: bool,
    pub is_unlocked: bool,
    config_path: PathBuf,
}

impl BlockerStore {
    pub fn load() -> Self {
        let config_path = Self::resolve_config_path();
        let config = fs::read_to_string(&config_path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedConfig>(&s).ok())
            .unwrap_or_default();

        let applied_domains = config.blocked_domains.clone();
        let applied_blocking_enabled = config.is_blocking_enabled;
        let is_unlocked = !config.is_password_enabled;

        Self {
            config,
            applied_domains,
            applied_blocking_enabled,
            is_unlocked,
            config_path,
        }
    }

    pub fn can_edit(&self) -> bool {
        !self.config.is_password_enabled || self.is_unlocked
    }

    /// While locked, changes are only permitted if they are strictly additive:
    /// blocking state is unchanged and no already-applied domain is removed.
    pub fn can_apply(&self) -> bool {
        if self.can_edit() {
            return true;
        }
        self.config.is_blocking_enabled == self.applied_blocking_enabled
            && self
                .applied_domains
                .iter()
                .all(|d| self.config.blocked_domains.contains(d))
    }

    pub fn can_remove_domain(&self, domain: &str) -> bool {
        if self.can_edit() {
            return true;
        }
        // Allow fixing typos on newly added (not yet applied) domains while locked.
        !self.applied_domains.iter().any(|d| d == domain)
    }

    pub fn has_pending_changes(&self) -> bool {
        self.config.blocked_domains != self.applied_domains
            || self.config.is_blocking_enabled != self.applied_blocking_enabled
    }

    pub fn mark_applied(&mut self) -> Result<(), String> {
        self.applied_domains = self.config.blocked_domains.clone();
        self.applied_blocking_enabled = self.config.is_blocking_enabled;
        self.save()
    }

    pub fn discard_changes(&mut self) {
        self.config.blocked_domains = self.applied_domains.clone();
        self.config.is_blocking_enabled = self.applied_blocking_enabled;
    }

    pub fn public_state(&self) -> PublicState {
        PublicState {
            blocked_domains: self.config.blocked_domains.clone(),
            applied_domains: self.applied_domains.clone(),
            is_blocking_enabled: self.config.is_blocking_enabled,
            is_password_enabled: self.config.is_password_enabled,
            is_unlocked: self.is_unlocked,
            has_pending_changes: self.has_pending_changes(),
            auto_update_enabled: self.config.auto_update_enabled,
        }
    }

    /// Saves only the last-applied blocking state alongside password and update settings,
    /// so unapplied drafts aren't mistakenly treated as applied after restart.
    pub fn save(&self) -> Result<(), String> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory: {}", e))?;
        }
        let persisted = PersistedConfig {
            blocked_domains: self.applied_domains.clone(),
            is_blocking_enabled: self.applied_blocking_enabled,
            is_password_enabled: self.config.is_password_enabled,
            password_salt: self.config.password_salt.clone(),
            password_hash: self.config.password_hash.clone(),
            auto_update_enabled: self.config.auto_update_enabled,
        };
        let json = serde_json::to_string_pretty(&persisted)
            .map_err(|e| format!("Failed to serialize config: {}", e))?;
        fs::write(&self.config_path, json)
            .map_err(|e| format!("Failed to write config file: {}", e))
    }

    pub fn enable_password(&mut self, password: &str) -> Result<(), String> {
        if password.is_empty() {
            return Err("Password cannot be empty.".to_string());
        }
        let salt = generate_salt_hex();
        let hash = hash_password(password, &salt);
        self.config.password_salt = Some(salt);
        self.config.password_hash = Some(hash);
        self.config.is_password_enabled = true;
        self.is_unlocked = false;
        self.save()
    }

    pub fn disable_password(&mut self) -> Result<(), String> {
        if !self.is_unlocked {
            return Err("Unlock settings with your password first.".to_string());
        }
        self.config.password_salt = None;
        self.config.password_hash = None;
        self.config.is_password_enabled = false;
        self.is_unlocked = true;
        self.save()
    }

    pub fn verify_password(&self, candidate: &str) -> bool {
        match (&self.config.password_salt, &self.config.password_hash) {
            (Some(salt), Some(expected)) => hash_password(candidate, salt) == *expected,
            _ => false,
        }
    }

    pub fn unlock(&mut self, candidate: &str) -> bool {
        if self.verify_password(candidate) {
            self.is_unlocked = true;
            true
        } else {
            false
        }
    }

    pub fn lock(&mut self) {
        if self.config.is_password_enabled {
            self.is_unlocked = false;
        }
    }

    fn resolve_config_path() -> PathBuf {
        if let Some(dirs) = ProjectDirs::from("org", "siteblocker", "SiteBlocker") {
            dirs.config_dir().join("config.json")
        } else {
            PathBuf::from("siteblocker-config.json")
        }
    }
}

fn generate_salt_hex() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn hash_password(password: &str, salt: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(password.as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_and_verify() {
        let salt = generate_salt_hex();
        let h1 = hash_password("secret123", &salt);
        let h2 = hash_password("secret123", &salt);
        let h3 = hash_password("wrong", &salt);
        assert_eq!(h1, h2);
        assert_ne!(h1, h3);
    }

    #[test]
    fn tracks_pending_changes_and_discard() {
        let mut store = BlockerStore {
            config: PersistedConfig::default(),
            applied_domains: vec![],
            applied_blocking_enabled: true,
            is_unlocked: true,
            config_path: PathBuf::from("/tmp/siteblocker-unused-test.json"),
        };

        assert!(!store.has_pending_changes());
        store.config.blocked_domains.push("reddit.com".into());
        assert!(store.has_pending_changes());

        store.discard_changes();
        assert!(!store.has_pending_changes());
        assert!(store.config.blocked_domains.is_empty());
    }

    #[test]
    fn allows_additive_changes_only_while_locked() {
        let mut store = BlockerStore {
            config: PersistedConfig {
                blocked_domains: vec!["reddit.com".into()],
                is_blocking_enabled: true,
                is_password_enabled: true,
                password_salt: Some("salt".into()),
                password_hash: Some("hash".into()),
                auto_update_enabled: false,
            },
            applied_domains: vec!["reddit.com".into()],
            applied_blocking_enabled: true,
            is_unlocked: false,
            config_path: PathBuf::from("/tmp/siteblocker-unused-test2.json"),
        };

        assert!(!store.can_edit());
        assert!(!store.can_remove_domain("reddit.com"));

        // Adding a new domain while locked is allowed and can be applied
        store.config.blocked_domains.push("youtube.com".into());
        assert!(store.can_remove_domain("youtube.com"));
        assert!(store.can_apply());

        // Removing an already-applied domain would not be applyable while locked
        store.config.blocked_domains.retain(|d| d != "reddit.com");
        assert!(!store.can_apply());
    }
}
