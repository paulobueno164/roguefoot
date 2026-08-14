//! `localStorage` como porta de persistência.
//!
//! Equivale ao `persistence.rs` do jogo de terminal, que grava `savegame.json`
//! e `meta_profile.json` em disco. O formato é o mesmo — `serde_json` dos
//! mesmos structs — só o meio muda.
//!
//! Modo privado, cota estourada ou JSON corrompido nunca derrubam o jogo:
//! leitura vira `None`, escrita vira no-op.

use serde::de::DeserializeOwned;
use serde::Serialize;

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    let raw = local_storage()?.get_item(key).ok()??;
    serde_json::from_str(&raw).ok()
}

pub fn save<T: Serialize>(key: &str, value: &T) {
    let Some(storage) = local_storage() else {
        return;
    };
    if let Ok(json) = serde_json::to_string(value) {
        let _ = storage.set_item(key, &json);
    }
}

pub fn remove(key: &str) {
    if let Some(storage) = local_storage() {
        let _ = storage.remove_item(key);
    }
}
