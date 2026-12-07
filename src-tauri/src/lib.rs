mod hosts;
mod store;

use std::sync::Mutex;
use store::{BlockerStore, PublicState};
use tauri::State;

struct AppState(Mutex<BlockerStore>);

#[tauri::command]
fn get_state(state: State<'_, AppState>) -> Result<PublicState, String> {
    let store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    Ok(store.public_state())
}

#[tauri::command]
async fn add_domain(raw_input: String, state: State<'_, AppState>) -> Result<PublicState, String> {
    let (candidate_domains, blocking_enabled) = {
        let store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
        if !store.can_edit() {
            return Err("Settings are locked. Unlock with your password first.".to_string());
        }
        let domain = hosts::normalize_domain(&raw_input)
            .ok_or_else(|| "Enter a valid domain or URL (e.g. youtube.com).".to_string())?;
        if store.config.blocked_domains.contains(&domain) {
            return Err(format!("{} is already blocked.", domain));
        }
        let mut next = store.config.blocked_domains.clone();
        next.push(domain);
        next.sort();
        (next, store.config.is_blocking_enabled)
    };

    if blocking_enabled {
        let domains_for_apply = candidate_domains.clone();
        tauri::async_runtime::spawn_blocking(move || hosts::apply_hosts(&domains_for_apply, true))
            .await
            .map_err(|e| format!("Task failed: {}", e))??;
    }

    let mut store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    store.config.blocked_domains = candidate_domains;
    store.save()?;
    Ok(store.public_state())
}

#[tauri::command]
async fn remove_domain(domain: String, state: State<'_, AppState>) -> Result<PublicState, String> {
    let (candidate_domains, blocking_enabled) = {
        let store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
        if !store.can_edit() {
            return Err("Settings are locked. Unlock with your password first.".to_string());
        }
        let next: Vec<String> = store
            .config
            .blocked_domains
            .iter()
            .filter(|d| *d != &domain)
            .cloned()
            .collect();
        (next, store.config.is_blocking_enabled)
    };

    if blocking_enabled {
        let domains_for_apply = candidate_domains.clone();
        tauri::async_runtime::spawn_blocking(move || hosts::apply_hosts(&domains_for_apply, true))
            .await
            .map_err(|e| format!("Task failed: {}", e))??;
    }

    let mut store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    store.config.blocked_domains = candidate_domains;
    store.save()?;
    Ok(store.public_state())
}

#[tauri::command]
async fn set_blocking_enabled(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<PublicState, String> {
    let domains = {
        let store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
        if !store.can_edit() {
            return Err("Settings are locked. Unlock with your password first.".to_string());
        }
        store.config.blocked_domains.clone()
    };

    if !domains.is_empty() {
        let domains_for_apply = domains.clone();
        tauri::async_runtime::spawn_blocking(move || {
            hosts::apply_hosts(&domains_for_apply, enabled)
        })
        .await
        .map_err(|e| format!("Task failed: {}", e))??;
    }

    let mut store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    store.config.is_blocking_enabled = enabled;
    store.save()?;
    Ok(store.public_state())
}

#[tauri::command]
fn enable_password(password: String, state: State<'_, AppState>) -> Result<PublicState, String> {
    let mut store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    store.enable_password(&password)?;
    Ok(store.public_state())
}

#[tauri::command]
fn disable_password(
    password: Option<String>,
    state: State<'_, AppState>,
) -> Result<PublicState, String> {
    let mut store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    if !store.is_unlocked {
        let candidate = password.ok_or_else(|| "Password required.".to_string())?;
        if !store.unlock(&candidate) {
            return Err("Incorrect password.".to_string());
        }
    }
    store.disable_password()?;
    Ok(store.public_state())
}

#[tauri::command]
fn unlock(password: String, state: State<'_, AppState>) -> Result<PublicState, String> {
    let mut store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    if store.unlock(&password) {
        Ok(store.public_state())
    } else {
        Err("Incorrect password.".to_string())
    }
}

#[tauri::command]
fn lock(state: State<'_, AppState>) -> Result<PublicState, String> {
    let mut store = state.0.lock().map_err(|_| "State lock poisoned".to_string())?;
    store.lock();
    Ok(store.public_state())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState(Mutex::new(BlockerStore::load())))
        .invoke_handler(tauri::generate_handler![
            get_state,
            add_domain,
            remove_domain,
            set_blocking_enabled,
            enable_password,
            disable_password,
            unlock,
            lock
        ])
        .run(tauri::generate_context!())
        .expect("error while running SiteBlocker");
}
