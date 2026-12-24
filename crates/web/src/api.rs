//! Browser-side HTTP client for Hypixel API v2 and companion services.
//! All requests go directly from the user's browser to the upstream API.
//! The user's API key is only sent in the `API-Key` header and never persisted by this module.

use crate::state::DataSource;
use hypixel_core::models::*;
use serde::de::DeserializeOwned;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use wasm_bindgen::JsCast;
use web_sys::{Headers, Request, RequestInit, RequestMode, Response};

pub const HYPIXEL_BASE: &str = "https://api.hypixel.net/v2";
/// 第三方数据源（Coflnet）公开 API，免 Hypixel API Key，但数据来自其它网站。
pub const COFLNET_BASE: &str = "https://sky.coflnet.com/api";
/// 第三方 Minecraft 服务器状态查询，免 Key。
pub const MCSRVSTAT_URL: &str = "https://api.mcsrvstat.us/3/mc.hypixel.net";
const REQUEST_TIMEOUT_MS: u32 = 20_000;

#[derive(Debug, Clone, Copy, Default)]
pub struct RateLimit {
    pub limit: Option<u32>,
    pub remaining: Option<u32>,
    pub reset: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ApiError {
    pub message: String,
    pub status: Option<u16>,
    pub cause: Option<String>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.status, &self.cause) {
            (Some(code), Some(cause)) => write!(f, "HTTP {}: {}", code, cause),
            (Some(code), None) => write!(f, "HTTP {}", code),
            (None, Some(cause)) => write!(f, "{}", cause),
            _ => write!(f, "{}", self.message),
        }
    }
}

impl ApiError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: None,
            cause: None,
        }
    }
}

thread_local! {
    static CACHE: RefCell<BTreeMap<String, (f64, String)>> = const { RefCell::new(BTreeMap::new()) };
    static LAST_RATE_LIMIT: Cell<RateLimit> = const { Cell::new(RateLimit { limit: None, remaining: None, reset: None }) };
    static DATA_SOURCE: Cell<DataSource> = const { Cell::new(DataSource::Official) };
}

pub fn data_source() -> DataSource {
    DATA_SOURCE.with(|c| c.get())
}

pub fn set_data_source(source: DataSource) {
    DATA_SOURCE.with(|c| c.set(source));
    clear_cache();
}

pub fn rate_limit() -> RateLimit {
    LAST_RATE_LIMIT.with(|c| c.get())
}

pub fn clear_cache() {
    CACHE.with(|c| c.borrow_mut().clear());
}

#[allow(dead_code)]
pub fn cache_len() -> usize {
    CACHE.with(|c| c.borrow().len())
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn parse_rate_limit(response: &Response) -> RateLimit {
    let header = |name: &str| -> Option<u32> {
        response
            .headers()
            .get(name)
            .ok()
            .flatten()
            .and_then(|v| v.parse::<u32>().ok())
    };
    RateLimit {
        limit: header("RateLimit-Limit"),
        remaining: header("RateLimit-Remaining"),
        reset: header("RateLimit-Reset"),
    }
}

fn friendly_error(status: u16, cause: Option<String>, body: &str) -> ApiError {
    let fallback = match status {
        400 => "请求参数无效，或缺少 API-Key 请求头".to_string(),
        401 | 403 => "API Key 无效、已过期或被吊销，请检查 Hypixel API 设置".to_string(),
        404 => "未找到该资源或端点不存在".to_string(),
        429 => "请求过于频繁，已触发 Hypixel API 限流，请稍候重试".to_string(),
        500..=599 => "Hypixel 服务器暂时不可用，请稍后重试".to_string(),
        _ => format!("请求失败（HTTP {}）", status),
    };
    let message = cause.clone().unwrap_or_else(|| {
        if body.trim().is_empty() {
            fallback
        } else {
            format!("HTTP {}：{}", status, body.chars().take(180).collect::<String>())
        }
    });
    ApiError {
        message,
        status: Some(status),
        cause,
    }
}

async fn raw_fetch(url: &str, api_key: Option<&str>) -> Result<(String, RateLimit), ApiError> {
    let window = web_sys::window().ok_or_else(|| ApiError::new("无法访问浏览器 window 对象"))?;

    let headers = Headers::new().map_err(|_| ApiError::new("无法创建 Headers"))?;
    headers
        .append("Accept", "application/json")
        .map_err(|_| ApiError::new("无法设置 Accept 头"))?;
    if let Some(key) = api_key.filter(|k| !k.trim().is_empty()) {
        headers
            .append("API-Key", key.trim())
            .map_err(|_| ApiError::new("无法设置 API-Key 头"))?;
    }

    let init = RequestInit::new();
    init.set_method("GET");
    init.set_mode(RequestMode::Cors);
    init.set_headers(&headers);

    let request = Request::new_with_str_and_init(url, &init)
        .map_err(|_| ApiError::new("无法构造 HTTP 请求"))?;

    let fetch_promise = window.fetch_with_request(&request);
    let fetch_future = wasm_bindgen_futures::JsFuture::from(fetch_promise);
    let timeout_future = gloo_timers::future::TimeoutFuture::new(REQUEST_TIMEOUT_MS);
    futures::pin_mut!(fetch_future, timeout_future);
    let response_value = match futures::future::select(fetch_future, timeout_future).await {
        futures::future::Either::Left((res, _)) => {
            res.map_err(|_| ApiError::new("网络请求失败，请检查网络连接"))?
        }
        futures::future::Either::Right((_, _)) => {
            return Err(ApiError::new("请求超时（20 秒），请检查网络或重试"));
        }
    };
    let response: Response = response_value
        .dyn_into()
        .map_err(|_| ApiError::new("无效的 HTTP 响应"))?;

    let rate = parse_rate_limit(&response);
    LAST_RATE_LIMIT.with(|c| c.set(rate.clone()));

    let status = response.status();
    let text_promise = response
        .text()
        .map_err(|_| ApiError::new("无法读取响应内容"))?;
    let text = wasm_bindgen_futures::JsFuture::from(text_promise)
        .await
        .map_err(|_| ApiError::new("无法读取响应内容"))?
        .as_string()
        .unwrap_or_default();

    if !(200..300).contains(&status) {
        let cause = serde_json::from_str::<ApiErrorBody>(&text)
            .ok()
            .and_then(|b| b.cause);
        return Err(friendly_error(status, cause, &text));
    }

    Ok((text, rate))
}

async fn get_cached<T: DeserializeOwned>(
    url: &str,
    api_key: Option<&str>,
    ttl_secs: u64,
) -> Result<T, ApiError> {
    let cache_key = format!("{}|{}", url, api_key.unwrap_or(""));
    if ttl_secs > 0 {
        let hit = CACHE.with(|c| {
            let borrow = c.borrow();
            borrow.get(&cache_key).and_then(|(ts, body)| {
                if now_ms() - *ts < (ttl_secs as f64) * 1000.0 {
                    Some(body.clone())
                } else {
                    None
                }
            })
        });
        if let Some(body) = hit {
            if let Ok(parsed) = serde_json::from_str::<T>(&body) {
                return Ok(parsed);
            }
        }
    }

    let (body, _) = raw_fetch(url, api_key).await?;
    if ttl_secs > 0 {
        CACHE.with(|c| {
            let mut borrow = c.borrow_mut();
            if borrow.len() > 120 {
                borrow.clear();
            }
            borrow.insert(cache_key, (now_ms(), body.clone()));
        });
    }
    serde_json::from_str::<T>(&body)
        .map_err(|e| ApiError::new(format!("解析 API 响应失败：{}", e)))
}

fn ensure_success<T>(_resp: &T, ok: bool, cause: &Option<String>) -> Result<(), ApiError> {
    if ok {
        Ok(())
    } else {
        Err(ApiError {
            message: cause.clone().unwrap_or_else(|| "Hypixel API 返回失败".into()),
            status: None,
            cause: cause.clone(),
        })
    }
}

// ---------------------------------------------------------------------------
// Public endpoint wrappers
// ---------------------------------------------------------------------------

pub fn is_uuid(input: &str) -> bool {
    let clean = input.trim().replace('-', "");
    clean.len() == 32 && clean.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn normalize_uuid(input: &str) -> String {
    let clean = input.trim().replace('-', "").to_lowercase();
    if clean.len() == 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &clean[0..8],
            &clean[8..12],
            &clean[12..16],
            &clean[16..20],
            &clean[20..32]
        )
    } else {
        input.trim().to_string()
    }
}

/// Resolve a Minecraft username or UUID to a canonical `PlayerUuid`.
pub async fn resolve_player(input: &str) -> Result<PlayerUuid, ApiError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ApiError::new("请输入玩家名或 UUID"));
    }
    if is_uuid(trimmed) {
        let uuid = normalize_uuid(trimmed);
        return Ok(PlayerUuid {
            id: uuid.clone(),
            raw_id: uuid.replace('-', ""),
            username: String::new(),
            avatar: None,
            skin_texture: None,
        });
    }
    if data_source() == DataSource::ThirdParty {
        let url = format!(
            "{}/search/player/{}",
            COFLNET_BASE,
            urlencoding(trimmed)
        );
        let matches: Vec<CoflnetPlayerMatch> = get_cached(&url, None, 600).await?;
        let found = matches
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(trimmed))
            .or_else(|| matches.first())
            .filter(|m| m.uuid.len() == 32);
        if let Some(m) = found {
            let dashed = normalize_uuid(&m.uuid);
            return Ok(PlayerUuid {
                id: dashed.clone(),
                raw_id: dashed.replace('-', ""),
                username: m.name.clone(),
                avatar: Some(format!("https://crafthead.net/avatar/{}", dashed)),
                skin_texture: None,
            });
        }
        return Err(ApiError::new(format!(
            "第三方数据源（Coflnet）未找到玩家「{}」",
            trimmed
        )));
    }

    let url = format!(
        "https://playerdb.co/api/player/minecraft/{}",
        urlencoding(trimmed)
    );
    let resp: PlayerUuidResponse = get_cached(&url, None, 600).await?;
    match resp.data.and_then(|d| d.player) {
        Some(p) if !p.id.is_empty() => Ok(p),
        _ => Err(ApiError::new(format!("找不到玩家「{}」", trimmed))),
    }
}

pub async fn fetch_player(uuid: &str, key: &str) -> Result<PlayerResponse, ApiError> {
    let resp: PlayerResponse = get_cached(
        &format!("{}/player?uuid={}", HYPIXEL_BASE, uuid),
        Some(key),
        300,
    )
    .await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_status(uuid: &str, key: &str) -> Result<StatusResponse, ApiError> {
    let resp: StatusResponse = get_cached(
        &format!("{}/status?uuid={}", HYPIXEL_BASE, uuid),
        Some(key),
        30,
    )
    .await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_guild_by_player(uuid: &str, key: &str) -> Result<GuildResponse, ApiError> {
    let resp: GuildResponse = get_cached(
        &format!("{}/guild?player={}", HYPIXEL_BASE, uuid),
        Some(key),
        300,
    )
    .await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_guild_by_name(name: &str, key: &str) -> Result<GuildResponse, ApiError> {
    let resp: GuildResponse = get_cached(
        &format!("{}/guild?name={}", HYPIXEL_BASE, urlencoding(name)),
        Some(key),
        300,
    )
    .await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_profiles(uuid: &str, key: &str) -> Result<ProfilesResponse, ApiError> {
    let resp: ProfilesResponse = get_cached(
        &format!("{}/skyblock/profiles?uuid={}", HYPIXEL_BASE, uuid),
        Some(key),
        180,
    )
    .await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_recent_games(uuid: &str, key: &str) -> Result<RecentGamesResponse, ApiError> {
    let resp: RecentGamesResponse = get_cached(
        &format!("{}/recentgames?uuid={}", HYPIXEL_BASE, uuid),
        Some(key),
        60,
    )
    .await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_counts(key: &str) -> Result<CountsResponse, ApiError> {
    let resp: CountsResponse = get_cached(&format!("{}/counts", HYPIXEL_BASE), Some(key), 60).await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_punishment_stats(key: &str) -> Result<PunishmentStatsResponse, ApiError> {
    let resp: PunishmentStatsResponse =
        get_cached(&format!("{}/punishmentstats", HYPIXEL_BASE), Some(key), 300).await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_bazaar() -> Result<BazaarResponse, ApiError> {
    let resp: BazaarResponse =
        get_cached(&format!("{}/skyblock/bazaar", HYPIXEL_BASE), None, 120).await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_auctions(page: i64) -> Result<AuctionsResponse, ApiError> {
    let resp: AuctionsResponse = get_cached(
        &format!("{}/skyblock/auctions?page={}", HYPIXEL_BASE, page.max(0)),
        None,
        90,
    )
    .await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_news() -> Result<SkyblockNewsResponse, ApiError> {
    let resp: SkyblockNewsResponse =
        get_cached(&format!("{}/skyblock/news", HYPIXEL_BASE), None, 600).await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

pub async fn fetch_skills_resource() -> Result<SkillsResource, ApiError> {
    let resp: SkillsResource =
        get_cached(&format!("{}/resources/skyblock/skills", HYPIXEL_BASE), None, 86_400).await?;
    ensure_success(&resp, resp.success, &resp.cause)?;
    Ok(resp)
}

// ---------------------------------------------------------------------------
// Third-party endpoints (sky.coflnet.com/api, api.mcsrvstat.us)
// These endpoints are provided by external websites, not Hypixel official API.
// ---------------------------------------------------------------------------

pub async fn fetch_coflnet_auctions(
    page_size: usize,
    page: usize,
) -> Result<CoflnetAuctionsPage, ApiError> {
    let url = format!(
        "{}/auctions/active/filter?pageSize={}&page={}",
        COFLNET_BASE,
        page_size.clamp(1, 200),
        page
    );
    get_cached(&url, None, 60).await
}

pub async fn fetch_coflnet_auction_count() -> Result<CoflnetAuctionCount, ApiError> {
    get_cached(&format!("{}/auctions/active/count", COFLNET_BASE), None, 60).await
}

pub async fn fetch_coflnet_mayor() -> Result<Vec<CoflnetMayorTerm>, ApiError> {
    get_cached(&format!("{}/mayor", COFLNET_BASE), None, 600).await
}

#[allow(dead_code)]
pub async fn fetch_coflnet_price(tag: &str) -> Result<serde_json::Value, ApiError> {
    get_cached(
        &format!("{}/item/price/{}/current", COFLNET_BASE, urlencoding(tag)),
        None,
        60,
    )
    .await
}

#[allow(dead_code)]
pub async fn fetch_coflnet_player_auctions(uuid: &str) -> Result<serde_json::Value, ApiError> {
    get_cached(
        &format!("{}/player/{}/auctions", COFLNET_BASE, uuid.replace('-', "")),
        None,
        120,
    )
    .await
}

pub async fn fetch_mcsrvstat() -> Result<McsrvstatResponse, ApiError> {
    get_cached(MCSRVSTAT_URL, None, 60).await
}

fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for byte in s.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}
