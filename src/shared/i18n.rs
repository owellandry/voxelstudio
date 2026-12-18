use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

const EN_META_JSON: &str = include_str!("../../translate/en/meta.json");
const EN_UI_JSON: &str = include_str!("../../translate/en/ui.json");
const EN_TOOLS_JSON: &str = include_str!("../../translate/en/tools.json");
const EN_MESSAGES_JSON: &str = include_str!("../../translate/en/messages.json");

const ES_META_JSON: &str = include_str!("../../translate/es/meta.json");
const ES_UI_JSON: &str = include_str!("../../translate/es/ui.json");
const ES_TOOLS_JSON: &str = include_str!("../../translate/es/tools.json");
const ES_MESSAGES_JSON: &str = include_str!("../../translate/es/messages.json");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageInfo {
    pub code: String,
    pub name: String,
    pub native_name: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct UserSettings {
    #[serde(default)]
    language: Option<String>,
}

pub struct I18n {
    pub current_lang: String,
    pub translate_dir: PathBuf,
    pub languages: Vec<LanguageInfo>,
    strings: HashMap<String, String>,
    fallback_en: HashMap<String, String>,
    fallback_es: HashMap<String, String>,
}

impl Default for I18n {
    fn default() -> Self {
        Self::load()
    }
}

impl I18n {
    pub fn load() -> Self {
        let translate_dir = resolve_translate_dir();
        let fallback_en = embedded_strings("en");
        let fallback_es = embedded_strings("es");
        let saved_lang = load_saved_language().unwrap_or_else(|| "es".to_string());

        let mut i18n = Self {
            current_lang: saved_lang,
            translate_dir,
            languages: Vec::new(),
            strings: HashMap::new(),
            fallback_en,
            fallback_es,
        };
        i18n.reload();
        i18n
    }

    pub fn reload(&mut self) {
        let mut by_code: BTreeMap<String, LanguageInfo> = BTreeMap::new();
        for (code, meta_str) in [("en", EN_META_JSON), ("es", ES_META_JSON)] {
            if let Ok(info) = serde_json::from_str::<LanguageInfo>(meta_str) {
                by_code.insert(code.to_string(), info);
            }
        }

        if let Ok(entries) = std::fs::read_dir(&self.translate_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Some(dir_name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let code = dir_name.trim().to_ascii_lowercase();
                if !is_valid_lang_code(&code) {
                    continue;
                }
                let info = read_language_meta(&path, &code);
                by_code.insert(code, info);
            }
        }

        self.languages = by_code.into_values().collect();
        if !self.languages.iter().any(|l| l.code == self.current_lang) {
            self.current_lang = "es".to_string();
        }
        self.load_active_strings();
    }

    pub fn set_language(&mut self, code: &str) -> bool {
        let normalized = code.trim().to_ascii_lowercase();
        if !self.languages.iter().any(|l| l.code == normalized) {
            return false;
        }
        self.current_lang = normalized.clone();
        self.load_active_strings();
        let _ = save_language_preference(&normalized);
        true
    }

    pub fn current_language_label(&self) -> String {
        self.languages
            .iter()
            .find(|l| l.code == self.current_lang)
            .map(|l| format!("{} ({})", l.native_name, l.code))
            .unwrap_or_else(|| self.current_lang.clone())
    }

    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.strings
            .get(key)
            .or_else(|| self.fallback_en.get(key))
            .or_else(|| self.fallback_es.get(key))
            .map(String::as_str)
            .unwrap_or(key)
    }

    pub fn tf(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut out = self.t(key).to_string();
        for (name, val) in vars {
            let placeholder = format!("{{{name}}}");
            out = out.replace(&placeholder, val);
        }
        out
    }

    pub fn create_language(
        &mut self,
        code: &str,
        display_name: &str,
        base_code: &str,
    ) -> Result<String, String> {
        let clean_code = code.trim().to_ascii_lowercase();
        if clean_code.is_empty() || !is_valid_lang_code(&clean_code) {
            return Err(self.t("error.lang_invalid_code").to_string());
        }
        let target_dir = self.translate_dir.join(&clean_code);
        if target_dir.exists() {
            return Err(self.tf("error.lang_exists", &[("code", &clean_code)]));
        }
        std::fs::create_dir_all(&target_dir)
            .map_err(|e| format!("Failed to create {}: {e}", target_dir.display()))?;

        let clean_name = if display_name.trim().is_empty() {
            clean_code.to_uppercase()
        } else {
            display_name.trim().to_string()
        };
        let meta = LanguageInfo {
            code: clean_code.clone(),
            name: clean_name.clone(),
            native_name: clean_name,
        };
        let meta_json = serde_json::to_string_pretty(&meta)
            .map_err(|e| format!("Failed to serialize meta.json: {e}"))?;
        std::fs::write(target_dir.join("meta.json"), meta_json)
            .map_err(|e| format!("Failed to write meta.json: {e}"))?;

        let base = base_code.trim().to_ascii_lowercase();
        let base_dir = self.translate_dir.join(&base);
        let default_files = [
            (
                "ui.json",
                if base == "es" {
                    ES_UI_JSON
                } else {
                    EN_UI_JSON
                },
            ),
            (
                "tools.json",
                if base == "es" {
                    ES_TOOLS_JSON
                } else {
                    EN_TOOLS_JSON
                },
            ),
            (
                "messages.json",
                if base == "es" {
                    ES_MESSAGES_JSON
                } else {
                    EN_MESSAGES_JSON
                },
            ),
        ];

        let mut copied_any = false;
        if base_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&base_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file()
                        && path.extension().and_then(|e| e.to_str()) == Some("json")
                        && path.file_name().and_then(|n| n.to_str()) != Some("meta.json")
                    {
                        if let Some(file_name) = path.file_name() {
                            if let Ok(content) = std::fs::read_to_string(&path) {
                                std::fs::write(target_dir.join(file_name), content)
                                    .map_err(|e| format!("Failed to write JSON: {e}"))?;
                                copied_any = true;
                            }
                        }
                    }
                }
            }
        }
        if !copied_any {
            for (name, content) in default_files {
                std::fs::write(target_dir.join(name), content)
                    .map_err(|e| format!("Failed to write {name}: {e}"))?;
            }
        }

        self.reload();
        self.set_language(&clean_code);
        Ok(clean_code)
    }

    fn load_active_strings(&mut self) {
        let mut map = embedded_strings(&self.current_lang);
        let lang_dir = self.translate_dir.join(&self.current_lang);
        if lang_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&lang_dir) {
                let mut paths: Vec<PathBuf> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.is_file()
                            && p.extension().and_then(|e| e.to_str()) == Some("json")
                            && p.file_name().and_then(|n| n.to_str()) != Some("meta.json")
                    })
                    .collect();
                paths.sort();
                for path in paths {
                    if let Ok(raw) = std::fs::read_to_string(&path) {
                        merge_json_str(&raw, &mut map);
                    }
                }
            }
        }
        self.strings = map;
    }
}

fn is_valid_lang_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 24
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn read_language_meta(dir: &Path, fallback_code: &str) -> LanguageInfo {
    let meta_path = dir.join("meta.json");
    if let Ok(raw) = std::fs::read_to_string(&meta_path) {
        if let Ok(mut info) = serde_json::from_str::<LanguageInfo>(&raw) {
            if info.code.trim().is_empty() {
                info.code = fallback_code.to_string();
            } else {
                info.code = info.code.trim().to_ascii_lowercase();
            }
            if info.native_name.trim().is_empty() {
                info.native_name = if info.name.trim().is_empty() {
                    fallback_code.to_uppercase()
                } else {
                    info.name.clone()
                };
            }
            if info.name.trim().is_empty() {
                info.name = info.native_name.clone();
            }
            return info;
        }
    }
    LanguageInfo {
        code: fallback_code.to_string(),
        name: fallback_code.to_uppercase(),
        native_name: fallback_code.to_uppercase(),
    }
}

fn embedded_strings(code: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let files: [&str; 3] = match code {
        "en" => [EN_UI_JSON, EN_TOOLS_JSON, EN_MESSAGES_JSON],
        "es" => [ES_UI_JSON, ES_TOOLS_JSON, ES_MESSAGES_JSON],
        _ => return map,
    };
    for raw in files {
        merge_json_str(raw, &mut map);
    }
    map
}

fn merge_json_str(raw: &str, out: &mut HashMap<String, String>) {
    if let Ok(value) = serde_json::from_str::<Value>(raw) {
        flatten_json("", &value, out);
    }
}

fn flatten_json(prefix: &str, value: &Value, out: &mut HashMap<String, String>) {
    match value {
        Value::Object(obj) => {
            for (k, v) in obj {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_json(&next, v, out);
            }
        }
        Value::String(s) => {
            if !prefix.is_empty() {
                out.insert(prefix.to_string(), s.clone());
            }
        }
        _ => {}
    }
}

fn resolve_translate_dir() -> PathBuf {
    let cwd_candidate = PathBuf::from("translate");
    if cwd_candidate.is_dir() {
        return cwd_candidate;
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().skip(1).take(4) {
            let candidate = anc.join("translate");
            if candidate.is_dir() {
                return candidate;
            }
        }
    }
    cwd_candidate
}

fn settings_file_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("VoxelStudio").join("settings.json")
}

fn load_saved_language() -> Option<String> {
    let raw = std::fs::read_to_string(settings_file_path()).ok()?;
    let settings = serde_json::from_str::<UserSettings>(&raw).ok()?;
    settings
        .language
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| is_valid_lang_code(l))
}

fn save_language_preference(code: &str) -> Result<(), String> {
    let path = settings_file_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create settings directory: {e}"))?;
    }
    let settings = UserSettings {
        language: Some(code.to_string()),
    };
    let json = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;
    std::fs::write(&path, json).map_err(|e| format!("Failed to write settings: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_en_and_es_have_matching_keys() {
        let en = embedded_strings("en");
        let es = embedded_strings("es");
        assert!(!en.is_empty());
        for key in en.keys() {
            assert!(es.contains_key(key), "Missing Spanish translation key: {key}");
        }
        for key in es.keys() {
            assert!(en.contains_key(key), "Missing English translation key: {key}");
        }
    }

    #[test]
    fn formatting_replaces_named_placeholders() {
        let mut i18n = I18n::load();
        i18n.set_language("en");
        let msg = i18n.tf("status.color_picked", &[("color", "42")]);
        assert_eq!(msg, "Color #42 picked");
        i18n.set_language("es");
        let msg_es = i18n.tf("status.color_picked", &[("color", "42")]);
        assert_eq!(msg_es, "Color #42 capturado");
    }
}
