//! Browser-local settings and URL state. API keys stay exclusively in browser storage.

use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::{Document, HtmlElement, Storage, Window};

pub use hypixel_core::models::PlayerUuid;

const KEY_SESSION: &str = "hypixel_api_key_session";
const KEY_LOCAL: &str = "hypixel_api_key_remember";
const KEY_THEME: &str = "hypixel_theme";
const KEY_REMEMBER: &str = "hypixel_remember_key";
const KEY_DATASOURCE: &str = "hypixel_data_source";

/// 用户可选的数据来源。第三方数据源来自其它网站，需在界面提示可靠性风险。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataSource {
    #[default]
    Official,
    ThirdParty,
}

impl DataSource {
    pub fn as_str(self) -> &'static str {
        match self {
            DataSource::Official => "official",
            DataSource::ThirdParty => "third_party",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "third_party" => DataSource::ThirdParty,
            _ => DataSource::Official,
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            DataSource::Official => "官方 Hypixel API",
            DataSource::ThirdParty => "第三方 API（Coflnet）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Settings {
    /// Only held in browser memory / user's own browser storage; never sent anywhere except api.hypixel.net.
    pub api_key: String,
    pub remember_key: bool,
    pub theme: Theme,
    pub data_source: DataSource,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            remember_key: false,
            theme: Theme::Dark,
            data_source: DataSource::Official,
        }
    }
}

fn window() -> Option<Window> {
    web_sys::window()
}

fn storage(local: bool) -> Option<Storage> {
    let w = window()?;
    let result = if local {
        w.local_storage()
    } else {
        w.session_storage()
    };
    result.ok().flatten()
}

fn get_item(local: bool, key: &str) -> Option<String> {
    storage(local)?.get_item(key).ok().flatten()
}

fn set_item(local: bool, key: &str, value: &str) {
    if let Some(s) = storage(local) {
        let _ = s.set_item(key, value);
    }
}

fn remove_item(local: bool, key: &str) {
    if let Some(s) = storage(local) {
        let _ = s.remove_item(key);
    }
}

impl Settings {
    pub fn load() -> Self {
        let remember_key = get_item(true, KEY_REMEMBER).as_deref() == Some("1");
        let api_key = if remember_key {
            get_item(true, KEY_LOCAL).unwrap_or_default()
        } else {
            get_item(false, KEY_SESSION).unwrap_or_default()
        };
        let theme = match get_item(true, KEY_THEME).as_deref() {
            Some("light") => Theme::Light,
            _ => Theme::Dark,
        };
        let data_source = DataSource::from_str(
            get_item(false, KEY_DATASOURCE)
                .or_else(|| get_item(true, KEY_DATASOURCE))
                .as_deref()
                .unwrap_or("official"),
        );
        crate::api::set_data_source(data_source);
        Self {
            api_key,
            remember_key,
            theme,
            data_source,
        }
    }

    pub fn save(&self) {
        set_item(true, KEY_REMEMBER, if self.remember_key { "1" } else { "0" });
        set_item(true, KEY_THEME, self.theme.as_str());
        set_item(true, KEY_DATASOURCE, self.data_source.as_str());
        crate::api::set_data_source(self.data_source);
        if self.api_key.trim().is_empty() {
            self.clear_key();
        } else if self.remember_key {
            remove_item(false, KEY_SESSION);
            set_item(true, KEY_LOCAL, self.api_key.trim());
        } else {
            remove_item(true, KEY_LOCAL);
            set_item(false, KEY_SESSION, self.api_key.trim());
        }
        apply_theme(self.theme);
    }

    pub fn clear_key(&self) {
        remove_item(false, KEY_SESSION);
        remove_item(true, KEY_LOCAL);
    }
}

pub fn apply_theme(theme: Theme) {
    if let Some(doc) = window().and_then(|w| w.document()) {
        if let Some(html) = doc.document_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
            let _ = html.set_attribute("data-theme", theme.as_str());
        }
    }
}

#[allow(dead_code)]
pub fn document() -> Option<Document> {
    window().and_then(|w| w.document())
}

pub fn location_hash() -> String {
    window()
        .map(|w| w.location())
        .and_then(|l| l.hash().ok())
        .unwrap_or_default()
}

pub fn set_location_hash(hash: &str) {
    if let Some(loc) = window().map(|w| w.location()) {
        let _ = loc.set_hash(hash);
    }
}

pub fn copy_to_clipboard(text: &str) -> bool {
    if let Some(nav) = window().map(|w| w.navigator()) {
        let clip = nav.clipboard();
        let _ = clip.write_text(text);
        return true;
    }
    false
}

pub fn console_log(msg: &str) {
    web_sys::console::log_1(&JsValue::from_str(msg));
}

/// Parse `#/player/<name>/<profile>` style URL hashes.
pub fn parse_route() -> Route {
    let hash = location_hash();
    let path = hash.trim_start_matches('#').trim_start_matches('/');
    let parts: Vec<String> = path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| js_sys::decode_uri_component(s).unwrap_or_else(|_| s.into()))
        .map(|s| s.as_string().unwrap_or_default())
        .collect();
    match parts.first().map(|s| s.as_str()) {
        Some("skyblock") => Route {
            section: Section::SkyBlock,
            player: parts.get(1).cloned(),
            profile: parts.get(2).cloned(),
        },
        Some("guild") => Route {
            section: Section::Guild,
            player: parts.get(1).cloned(),
            profile: None,
        },
        Some("market") => Route {
            section: Section::Market,
            player: None,
            profile: None,
        },
        Some("server") => Route {
            section: Section::Server,
            player: None,
            profile: None,
        },
        Some("compare") => Route {
            section: Section::Compare,
            player: parts.get(1).cloned(),
            profile: None,
        },
        _ => Route {
            section: Section::Player,
            player: parts.get(1).cloned(),
            profile: None,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Player,
    SkyBlock,
    Guild,
    Market,
    Server,
    Compare,
}

impl Section {
    pub fn as_str(self) -> &'static str {
        match self {
            Section::Player => "player",
            Section::SkyBlock => "skyblock",
            Section::Guild => "guild",
            Section::Market => "market",
            Section::Server => "server",
            Section::Compare => "compare",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Section::Player => "玩家总览",
            Section::SkyBlock => "SkyBlock",
            Section::Guild => "公会",
            Section::Market => "市场行情",
            Section::Server => "服务器",
            Section::Compare => "玩家对比",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Section::Player => "◈",
            Section::SkyBlock => "✦",
            Section::Guild => "⚑",
            Section::Market => "◉",
            Section::Server => "▤",
            Section::Compare => "⇄",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub section: Section,
    pub player: Option<String>,
    pub profile: Option<String>,
}

impl Route {
    pub fn hash(&self) -> String {
        match self.section {
            Section::Market | Section::Server => format!("#/{}", self.section.as_str()),
            Section::Compare => format!(
                "#/compare/{}",
                self.player.as_deref().unwrap_or("")
            ),
            Section::SkyBlock => {
                let player = self.player.as_deref().unwrap_or("");
                match self.profile.as_deref() {
                    Some(p) if !p.is_empty() => format!("#/skyblock/{}/{}", player, p),
                    _ => format!("#/skyblock/{}", player),
                }
            }
            _ => format!(
                "#/{}/{}",
                self.section.as_str(),
                self.player.as_deref().unwrap_or("")
            ),
        }
    }
}
