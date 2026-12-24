//! Serde models for Hypixel API v2 and companion services.
//! Every optional field is defaulted so partial / schema-drifted responses never fail parsing.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub type JsonMap = BTreeMap<String, Value>;

// ---------------------------------------------------------------------------
// Generic envelope helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ApiErrorBody {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
}

// ---------------------------------------------------------------------------
// Player / UUID resolution
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct PlayerUuidResponse {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub status: Option<bool>,
    #[serde(default)]
    pub data: Option<PlayerUuidData>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlayerUuidData {
    #[serde(default)]
    pub player: Option<PlayerUuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct PlayerUuid {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub raw_id: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub skin_texture: Option<String>,
}

impl PlayerUuid {
    pub fn dashed_uuid(&self) -> String {
        if self.id.len() == 32 && !self.id.contains('-') {
            format!(
                "{}-{}-{}-{}-{}",
                &self.id[0..8],
                &self.id[8..12],
                &self.id[12..16],
                &self.id[16..20],
                &self.id[20..32]
            )
        } else {
            self.id.clone()
        }
    }

    pub fn undashed_uuid(&self) -> String {
        self.id.replace('-', "")
    }

    pub fn avatar_url(&self) -> String {
        format!("https://crafthead.net/helm/{}", self.dashed_uuid())
    }

    pub fn body_url(&self) -> String {
        format!("https://crafthead.net/body/{}", self.dashed_uuid())
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlayerResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub player: Option<Player>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Player {
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub displayname: String,
    #[serde(default)]
    pub playername: Option<String>,
    #[serde(rename = "firstLogin", default)]
    pub first_login: Option<i64>,
    #[serde(rename = "lastLogin", default)]
    pub last_login: Option<i64>,
    #[serde(rename = "networkExp", default)]
    pub network_exp: Option<f64>,
    #[serde(rename = "achievementPoints", default)]
    pub achievement_points: Option<i64>,
    #[serde(default)]
    pub rank: Option<String>,
    #[serde(rename = "newPackageRank", default)]
    pub new_package_rank: Option<String>,
    #[serde(rename = "packageRank", default)]
    pub package_rank: Option<String>,
    #[serde(rename = "monthlyRankColor", default)]
    pub monthly_rank_color: Option<String>,
    #[serde(rename = "rankPlusColor", default)]
    pub rank_plus_color: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub stats: JsonMap,
    #[serde(default)]
    pub achievements: JsonMap,
    #[serde(rename = "socialMedia", default)]
    pub social_media: Option<Value>,
    #[serde(default)]
    pub leveling: Option<Value>,
    #[serde(rename = "timePlaying", default)]
    pub time_playing: Option<f64>,
}

impl Player {
    pub fn name(&self) -> &str {
        if !self.displayname.is_empty() {
            &self.displayname
        } else {
            self.playername.as_deref().unwrap_or("Unknown")
        }
    }

    /// Effective rank label, honouring custom prefixes (e.g. YOUTUBER / GAME_MASTER).
    pub fn effective_rank(&self) -> Option<&str> {
        self.rank
            .as_deref()
            .or(self.new_package_rank.as_deref())
            .or(self.package_rank.as_deref())
    }
}

// ---------------------------------------------------------------------------
// Status / Recent games / Punishment stats / Counts
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
pub struct StatusResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub session: Option<Session>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Session {
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub game_type: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub map: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RecentGamesResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub games: Vec<RecentGame>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RecentGame {
    #[serde(default)]
    pub date: i64,
    #[serde(rename = "gameType", default)]
    pub game_type: String,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub map: Option<String>,
    #[serde(default)]
    pub ended: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PunishmentStatsResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(rename = "watchdog_lastMinute", default)]
    pub watchdog_last_minute: i64,
    #[serde(rename = "staff_rollingDaily", default)]
    pub staff_rolling_daily: i64,
    #[serde(rename = "watchdog_total", default)]
    pub watchdog_total: i64,
    #[serde(rename = "watchdog_rollingDaily", default)]
    pub watchdog_rolling_daily: i64,
    #[serde(rename = "staff_total", default)]
    pub staff_total: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CountsResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub games: BTreeMap<String, Value>,
}

// ---------------------------------------------------------------------------
// Guild
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
pub struct GuildResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub guild: Option<Guild>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Guild {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_lower: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub created: Option<i64>,
    #[serde(default)]
    pub coins: Option<f64>,
    #[serde(default)]
    pub coins_ever: Option<f64>,
    #[serde(default)]
    pub exp: Option<f64>,
    #[serde(default)]
    pub guild_exp_by_game: Option<JsonMap>,
    #[serde(default)]
    pub members: Vec<GuildMember>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct GuildMember {
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub rank: String,
    #[serde(default)]
    pub joined: Option<i64>,
    #[serde(default)]
    pub exp_history: BTreeMap<String, f64>,
    #[serde(default)]
    pub quest_participation: Option<i64>,
    #[serde(default)]
    pub muted_till: Option<i64>,
}

impl Guild {
    pub fn total_weekly_exp(&self) -> f64 {
        self.members
            .iter()
            .map(|m| m.exp_history.values().copied().sum::<f64>())
            .sum()
    }
}

// ---------------------------------------------------------------------------
// SkyBlock profiles
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ProfilesResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub profiles: Vec<SkyblockProfile>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SkyblockProfile {
    #[serde(default)]
    pub profile_id: String,
    #[serde(rename = "cute_name", default)]
    pub cute_name: Option<String>,
    #[serde(default)]
    pub selected: bool,
    #[serde(rename = "game_mode", default)]
    pub game_mode: Option<String>,
    #[serde(default)]
    pub banking: Option<Banking>,
    #[serde(default)]
    pub members: BTreeMap<String, SkyblockMember>,
    #[serde(rename = "community_upgrades", default)]
    pub community_upgrades: Option<Value>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Banking {
    #[serde(default)]
    pub balance: f64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SkyblockMember {
    #[serde(rename = "player_data", default)]
    pub player_data: Option<PlayerData>,
    #[serde(default)]
    pub leveling: Option<Leveling>,
    #[serde(default)]
    pub currencies: Option<Currencies>,
    #[serde(default)]
    pub dungeons: Option<Dungeons>,
    #[serde(default)]
    pub slayer: Option<Slayer>,
    #[serde(rename = "pets_data", default)]
    pub pets_data: Option<PetsData>,
    #[serde(default)]
    pub inventory: JsonMap,
    #[serde(rename = "accessory_bag_storage", default)]
    pub accessory_bag_storage: Option<AccessoryBag>,
    #[serde(default)]
    pub collection: JsonMap,
    #[serde(default)]
    pub bestiary: Option<Value>,
    #[serde(rename = "fairy_soul", default)]
    pub fairy_soul: Option<FairySoul>,
    #[serde(rename = "player_stats", default)]
    pub player_stats: Option<Value>,
    #[serde(rename = "item_data", default)]
    pub item_data: Option<Value>,
    #[serde(default)]
    pub loadout: Option<Value>,
    #[serde(rename = "mining_core", default)]
    pub mining_core: Option<Value>,
    #[serde(rename = "garden_player_data", default)]
    pub garden_player_data: Option<Value>,
    #[serde(default)]
    pub rift: Option<Value>,
    #[serde(default)]
    pub profile: Option<Value>,
    #[serde(rename = "foraging_core", default)]
    pub foraging_core: Option<Value>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlayerData {
    #[serde(default)]
    pub experience: JsonMap,
    #[serde(default)]
    pub perks: JsonMap,
    #[serde(rename = "death_count", default)]
    pub death_count: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Leveling {
    #[serde(default)]
    pub experience: Option<f64>,
    #[serde(default)]
    pub completions: JsonMap,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Currencies {
    #[serde(rename = "coin_purse", default)]
    pub coin_purse: f64,
    #[serde(rename = "motes_purse", default)]
    pub motes_purse: Option<f64>,
    #[serde(default)]
    pub essence: BTreeMap<String, Essence>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Essence {
    #[serde(default)]
    pub current: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Dungeons {
    #[serde(rename = "dungeon_types", default)]
    pub dungeon_types: JsonMap,
    #[serde(default)]
    pub player_classes: BTreeMap<String, ClassExperience>,
    #[serde(rename = "selected_dungeon_class", default)]
    pub selected_dungeon_class: Option<String>,
    #[serde(default)]
    pub secrets: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ClassExperience {
    #[serde(default)]
    pub experience: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Slayer {
    #[serde(rename = "slayer_bosses", default)]
    pub slayer_bosses: BTreeMap<String, SlayerBoss>,
    #[serde(rename = "slayer_quest", default)]
    pub slayer_quest: Option<Value>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SlayerBoss {
    #[serde(default)]
    pub xp: Option<f64>,
    #[serde(default)]
    pub claimed_levels: BTreeMap<String, bool>,
    #[serde(default)]
    pub boss_kills_tier_0: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PetsData {
    #[serde(default)]
    pub pets: Vec<Pet>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Pet {
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(rename = "uniqueId", default)]
    pub unique_id: Option<String>,
    #[serde(default)]
    pub pet_type: Option<String>,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub exp: f64,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub tier: String,
    #[serde(rename = "heldItem", default)]
    pub held_item: Option<String>,
    #[serde(rename = "candyUsed", default)]
    pub candy_used: Option<i64>,
    #[serde(default)]
    pub skin: Option<String>,
    #[serde(default)]
    pub extra: Option<Value>,
}

impl Pet {
    pub fn display_type(&self) -> &str {
        self.kind.as_str()
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AccessoryBag {
    #[serde(rename = "selected_power", default)]
    pub selected_power: Option<String>,
    #[serde(rename = "highest_magical_power", default)]
    pub highest_magical_power: Option<f64>,
    #[serde(default)]
    pub tuning: Option<JsonMap>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct FairySoul {
    #[serde(rename = "total_collected", default)]
    pub total_collected: Option<i64>,
    #[serde(rename = "unspent_souls", default)]
    pub unspent_souls: Option<i64>,
    #[serde(rename = "fairy_exchanges", default)]
    pub fairy_exchanges: Option<i64>,
}

// ---------------------------------------------------------------------------
// Market: Bazaar, Auctions, News, Resources
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
pub struct BazaarResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub products: BTreeMap<String, BazaarProduct>,
    #[serde(rename = "lastUpdated", default)]
    pub last_updated: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct BazaarProduct {
    #[serde(default)]
    pub product_id: Option<String>,
    #[serde(default)]
    pub quick_status: Option<QuickStatus>,
    #[serde(default)]
    pub sell_summary: Vec<OrderSummary>,
    #[serde(default)]
    pub buy_summary: Vec<OrderSummary>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct QuickStatus {
    #[serde(rename = "sellPrice", default)]
    pub sell_price: f64,
    #[serde(rename = "buyPrice", default)]
    pub buy_price: f64,
    #[serde(rename = "sellVolume", default)]
    pub sell_volume: f64,
    #[serde(rename = "buyVolume", default)]
    pub buy_volume: f64,
    #[serde(rename = "sellOrders", default)]
    pub sell_orders: f64,
    #[serde(rename = "buyOrders", default)]
    pub buy_orders: f64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct OrderSummary {
    #[serde(default)]
    pub amount: f64,
    #[serde(rename = "pricePerUnit", default)]
    pub price_per_unit: f64,
    #[serde(default)]
    pub orders: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AuctionsResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub page: i64,
    #[serde(rename = "totalPages", default)]
    pub total_pages: i64,
    #[serde(rename = "totalAuctions", default)]
    pub total_auctions: i64,
    #[serde(rename = "lastUpdated", default)]
    pub last_updated: Option<i64>,
    #[serde(default)]
    pub auctions: Vec<Auction>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Auction {
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub auctioneer: String,
    #[serde(rename = "profile_id", default)]
    pub profile_id: String,
    #[serde(default)]
    pub coop: Vec<String>,
    #[serde(default)]
    pub start: i64,
    #[serde(default)]
    pub end: i64,
    #[serde(rename = "item_name", default)]
    pub item_name: String,
    #[serde(rename = "item_lore", default)]
    pub item_lore: Option<String>,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(rename = "starting_bid", default)]
    pub starting_bid: f64,
    #[serde(rename = "highest_bid_amount", default)]
    pub highest_bid_amount: f64,
    #[serde(default)]
    pub bids: Vec<Value>,
    #[serde(default)]
    pub claimed: bool,
    #[serde(default)]
    pub bin: bool,
    #[serde(rename = "item_bytes", default)]
    pub item_bytes: Option<Value>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub rarity: Option<String>,
}

impl Auction {
    pub fn current_price(&self) -> f64 {
        if self.highest_bid_amount > 0.0 {
            self.highest_bid_amount
        } else {
            self.starting_bid
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SkyblockNewsResponse {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub items: Vec<SkyblockNewsItem>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SkyblockNewsItem {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub item: Option<Value>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SkillsResource {
    pub success: bool,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub skills: BTreeMap<String, SkillResource>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SkillResource {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "maxLevel", default)]
    pub max_level: Option<i64>,
    #[serde(default)]
    pub levels: Vec<SkillLevel>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SkillLevel {
    #[serde(default)]
    pub level: i64,
    #[serde(rename = "totalExpRequired", default)]
    pub total_exp_required: f64,
}

// ---------------------------------------------------------------------------
// Third-party data source models (sky.coflnet.com/api, api.mcsrvstat.us)
// Data from these endpoints is NOT from Hypixel official API; display a
// reliability disclaimer wherever it is used.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoflnetPlayerMatch {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub uuid: String,
    #[serde(rename = "hitCount", default)]
    pub hit_count: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoflnetActiveAuction {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub uuid: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub tag: String,
    #[serde(rename = "itemName", default, deserialize_with = "deserialize_null_default")]
    pub item_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub tier: String,
    #[serde(default)]
    pub bin: bool,
    #[serde(rename = "startingBid", default)]
    pub starting_bid: f64,
    #[serde(rename = "highestBidAmount", default)]
    pub highest_bid_amount: f64,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
    #[serde(default)]
    pub count: Option<i64>,
    #[serde(rename = "auctioneerId", default, deserialize_with = "deserialize_null_default")]
    pub auctioneer_id: String,
    #[serde(rename = "playerName", default, deserialize_with = "deserialize_null_default")]
    pub player_name: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoflnetAuctionsPage {
    #[serde(default)]
    pub items: Vec<CoflnetActiveAuction>,
    #[serde(default)]
    pub total: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoflnetAuctionCount {
    #[serde(default)]
    pub count: i64,
    #[serde(default)]
    pub ready: Option<bool>,
    #[serde(rename = "snapshotAt", default)]
    pub snapshot_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoflnetMayorPerk {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub minister: Option<bool>,
}

/// 将第三方 API 中可能出现的 `null` 字段反序列化为类型默认值。
fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    let opt = Option::<T>::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoflnetMayorWinner {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub perks: Vec<CoflnetMayorPerk>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoflnetMayorTerm {
    #[serde(default)]
    pub winner: Option<CoflnetMayorWinner>,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
    #[serde(default)]
    pub year: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct McsrvstatMotd {
    #[serde(default)]
    pub clean: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct McsrvstatPlayers {
    #[serde(default)]
    pub online: i64,
    #[serde(default)]
    pub max: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct McsrvstatResponse {
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub players: Option<McsrvstatPlayers>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub motd: Option<McsrvstatMotd>,
}
