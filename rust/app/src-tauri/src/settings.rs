use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Map, Value};

/// User settings as a flat key/value map persisted to `settings.json` in the app config directory.
pub struct SettingsStore {
    path: PathBuf,
    values: Mutex<Map<String, Value>>,
}

impl SettingsStore {
    pub fn load(path: PathBuf) -> Self {
        let values = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
            .unwrap_or_default();
        SettingsStore {
            path,
            values: Mutex::new(values),
        }
    }

    pub fn all(&self) -> Map<String, Value> {
        self.values.lock().expect("settings lock poisoned").clone()
    }

    pub fn set(&self, key: String, value: Value) -> std::io::Result<()> {
        let mut values = self.values.lock().expect("settings lock poisoned");
        if value.is_null() {
            values.remove(&key);
        } else {
            values.insert(key, value);
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&self.path, serde_json::to_vec_pretty(&*values)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_and_reloads_values() {
        let dir = std::env::temp_dir().join(format!("devtoys-settings-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let store = SettingsStore::load(path.clone());
        store.set("Theme".into(), Value::from("Dark")).unwrap();
        store.set("CompactMode".into(), Value::from(true)).unwrap();
        store.set("CompactMode".into(), Value::Null).unwrap();

        let reloaded = SettingsStore::load(path);
        assert_eq!(reloaded.all().get("Theme"), Some(&Value::from("Dark")));
        assert!(!reloaded.all().contains_key("CompactMode"));
        fs::remove_dir_all(dir).unwrap();
    }
}
