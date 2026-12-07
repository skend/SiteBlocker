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
}

impl Default for PersistedConfig {
    fn default() -> Self {
        Self {
            blocked_domains: Vec::new(),
            is_blocking_enabled: true,
            is_password_enabled: false,
            password_salt: None,
            password_hash: None,
        }
    }
}

/// Public snapshot sent to the frontend (never exposes password hash or salt).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicState {
    pub blocked_domains: Vec<String>,
    pub is_blocking_enabled: bool,
    pub is_password_enabled: bool,
    pub is_unlocked: bool,
}

pub struct BlockerStore {
    pub config: PersistedConfig,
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

        let is_unlocked = !config.is_password_enabled;
        Self {
            config,
            is_unlocked,
            config_path,
        }
    }

    pub fn can_edit(&self) -> bool {
        !self.config.is_password_enabled || self.is_unlocked
    }

    pub fn public_state(&self) -> PublicState {
        PublicState {
            blocked_domains: self.config.blocked_domains.clone(),
            is_blocking_enabled: self.config.is_blocking_enabled,
            is_password_enabled: self.config.is_password_enabled,
            is_unlocked: self.is_unlocked,
        }
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory: {}", e))?;
        }
        let json = serde_json::to_string_pretty(&self.config)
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
}
