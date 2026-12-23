//! SkyBlock analytics aggregation: levels, slayers, essence and approximate networth.
//!
//! Networth is estimated from coins, bank, NBT item containers and (when a
//! bazaar price table is supplied) `quick_status.sell_price` lookups. Auction
//! House prices are not available here; items without a bazaar match get a
//! conservative rarity-based baseline instead of 0, and are listed separately
//! in `networth_breakdown`.

use crate::leveling;
use crate::models::{
    BazaarProduct, BazaarResponse, JsonMap, Pet, SkillResource, SkyblockMember, SkyblockProfile,
    SkillsResource,
};
use crate::nbt::{self, ItemStack};
use serde::{Deserialize, Serialize};

/// The 10 skills counted by SkyCrypt's "Average Skill Level": integer levels
/// are averaged, Runecrafting / Social / Dungeoneering are excluded.
/// Keys are bare skill names: XP is read from Hypixel's real `SKILL_{key}` key,
/// falling back to bare `{key}` for older payloads.
pub const AVERAGE_SKILL_KEYS: &[&str] = &[
    "FARMING",
    "MINING",
    "COMBAT",
    "FORAGING",
    "FISHING",
    "ENCHANTING",
    "ALCHEMY",
    "TAMING",
    "CARPENTRY",
    "HUNTING",
];

/// All skills shown in the UI. The first [`CORE_SKILL_COUNT`] entries are the
/// average-skill set in the same order as [`AVERAGE_SKILL_KEYS`].
pub const SKILL_KEYS: &[(&str, &str)] = &[
    ("FARMING", "Farming"),
    ("MINING", "Mining"),
    ("COMBAT", "Combat"),
    ("FORAGING", "Foraging"),
    ("FISHING", "Fishing"),
    ("ENCHANTING", "Enchanting"),
    ("ALCHEMY", "Alchemy"),
    ("TAMING", "Taming"),
    ("CARPENTRY", "Carpentry"),
    ("HUNTING", "Hunting"),
    // Extended skills, not part of the average
    ("RUNECRAFTING", "Runecrafting"),
    ("SOCIAL", "Social"),
    ("DUNGEONEERING", "Dungeoneering"),
];

pub const CORE_SKILL_COUNT: usize = AVERAGE_SKILL_KEYS.len();

pub const SLAYER_BOSSES: &[(&str, &str)] = &[
    ("zombie", "Zombie"),
    ("spider", "Spider"),
    ("wolf", "Wolf"),
    ("enderman", "Enderman"),
    ("blaze", "Blaze"),
    ("vampire", "Vampire"),
];

const DUNGEON_CLASSES: &[&str] = &["healer", "mage", "berserker", "archer", "tank"];

const INVENTORY_CONTAINERS: &[&str] = &[
    "inv_contents",
    "inv_armor",
    "equipment_contents",
    "ender_chest_contents",
    "backpack_contents",
    "bag_contents",
    "personal_vault_contents",
    "wardrobe_contents",
    "wardrobe",
];

const COSMETIC_TOKENS: &[&str] = &[
    "WARDED",
    "SKIN",
    "HAT",
    "DYE",
    "PARTICLE",
    "COSTUME",
    "EMOTE",
    "BALLOON",
    "COSMETIC",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkillSummary {
    pub key: String,
    pub name: String,
    pub xp: f64,
    pub level: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnalyticsSummary {
    /// Integer SkyBlock level: `floor(leveling.experience / 100)`.
    pub skyblock_level: f64,
    /// Progress toward the next level, `experience % 100` (0..100 XP).
    pub skyblock_level_progress: f64,
    /// Average of the integer levels of the 10 [`AVERAGE_SKILL_KEYS`], 2 decimals.
    pub skill_average: f64,
    pub total_slayer_xp: f64,
    pub catacombs_level: f64,
    /// Average of the 5 dungeon class levels.
    pub class_average: f64,
    pub networth: f64,
    /// Networth excluding heuristic cosmetic items (warded / skins / hats / dyes).
    pub non_cosmetic_networth: f64,
    pub purse: f64,
    pub bank: f64,
    pub fairy_souls: i64,
    pub skills: Vec<SkillSummary>,
    /// `(display name, xp, level)` per slayer boss.
    pub slayers: Vec<(String, f64, f64)>,
    pub essence_total: f64,
    /// `(category, estimated coins)` contributing to networth.
    pub networth_breakdown: Vec<(String, f64)>,
}

fn product_price(product: &BazaarProduct) -> Option<f64> {
    let qs = product.quick_status.as_ref()?;
    if qs.sell_price > 0.0 {
        Some(qs.sell_price)
    } else if qs.buy_price > 0.0 {
        Some(qs.buy_price)
    } else {
        None
    }
}

fn normalize_id(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.to_ascii_uppercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if ch == ' ' || ch == '-' {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

fn exact_lookup(bazaar: &BazaarResponse, candidate: &str) -> Option<f64> {
    if candidate.is_empty() {
        return None;
    }
    if let Some(p) = bazaar.products.get(candidate) {
        if let Some(price) = product_price(p) {
            return Some(price);
        }
    }
    let lower = candidate.to_ascii_lowercase();
    if let Some(p) = bazaar.products.get(&lower) {
        if let Some(price) = product_price(p) {
            return Some(price);
        }
    }
    let upper = candidate.to_ascii_uppercase();
    if let Some(p) = bazaar.products.get(&upper) {
        if let Some(price) = product_price(p) {
            return Some(price);
        }
    }
    None
}

/// Case-insensitive / prefix fuzzy lookup in bazaar product ids.
fn fuzzy_lookup(bazaar: &BazaarResponse, candidate: &str) -> Option<f64> {
    let needle = normalize_id(candidate);
    if needle.len() < 4 {
        return None;
    }
    let mut best: Option<(usize, f64)> = None;
    for (key, product) in &bazaar.products {
        let normalized = normalize_id(key);
        let score = if normalized == needle {
            usize::MAX
        } else if needle.starts_with(&normalized) && normalized.len() >= 4 {
            normalized.len()
        } else if normalized.starts_with(&needle) && needle.len() >= 4 {
            needle.len()
        } else {
            continue;
        };
        if let Some(price) = product_price(product) {
            if best.map_or(true, |(prev, _)| score > prev) {
                best = Some((score, price));
            }
        }
    }
    best.map(|(_, price)| price)
}

/// Conservative baseline for one item of a given rarity when no bazaar price
/// is available. Auction House prices are unknown, so these stay far below the
/// typical market value of rare gear.
fn rarity_baseline(rarity: Option<&str>) -> f64 {
    match rarity.unwrap_or("").to_ascii_uppercase().as_str() {
        "UNCOMMON" => 10_000.0,
        "RARE" => 100_000.0,
        "EPIC" => 1_000_000.0,
        "LEGENDARY" | "SPECIAL" | "VERY_SPECIAL" => 10_000_000.0,
        "MYTHIC" | "DIVINE" | "SUPERB" => 100_000_000.0,
        // COMMON and unknown rarities alike
        _ => 1_000.0,
    }
}

/// Level hint for pet items, parsed from names like "[Lvl 100] Ender Dragon".
fn pet_level_hint(item: &ItemStack) -> Option<f64> {
    let is_pet = item
        .tag
        .as_deref()
        .is_some_and(|t| t.to_ascii_uppercase().starts_with("PET"))
        || item.display_name.as_deref().is_some_and(|n| n.contains("[Lvl"));
    if !is_pet {
        return None;
    }
    let name = item.display_name.as_deref()?;
    let upper = name.to_ascii_uppercase();
    let start = upper.find("LVL ")? + 4;
    let digits: String = name
        .get(start..)?
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<f64>().ok()
}

/// Value assigned to an item that has no bazaar match: rarity baseline times
/// stack size, with mild bonuses for enchantments and pet level.
pub fn unmatched_item_value(item: &ItemStack) -> f64 {
    if item.count == 0 {
        return 0.0;
    }
    let mut factor = 1.0 + 0.03 * item.enchantments.len().min(10) as f64;
    if let Some(level) = pet_level_hint(item) {
        factor += 0.3 * (level / 100.0).clamp(0.0, 1.0);
    }
    rarity_baseline(item.rarity.as_deref()) * item.count as f64 * factor
}

/// Bazaar-based value of one `ItemStack`, or `None` when no product matches.
///
/// Candidates are tried in order: `ExtraAttributes.id` (`tag`), Minecraft `id`,
/// and cleaned display name; exact lookups precede prefix fuzzy matching.
pub fn item_bazaar_value(item: &ItemStack, bazaar: Option<&BazaarResponse>) -> Option<f64> {
    let bazaar = match bazaar {
        Some(b) if item.count > 0 => b,
        _ => return None,
    };

    let mut candidates: Vec<String> = Vec::new();
    if let Some(tag) = &item.tag {
        candidates.push(tag.clone());
        candidates.push(normalize_id(tag));
    }
    if let Some(mc_id) = item.id.strip_prefix("minecraft:") {
        candidates.push(normalize_id(mc_id));
    } else if !item.id.is_empty() {
        candidates.push(normalize_id(&item.id));
    }
    if let Some(name) = &item.display_name {
        candidates.push(normalize_id(name));
    }

    for candidate in &candidates {
        if let Some(price) = exact_lookup(bazaar, candidate).or_else(|| fuzzy_lookup(bazaar, candidate)) {
            return Some(price * item.count as f64);
        }
    }
    None
}

/// Estimate the coin value of one `ItemStack`: bazaar `sellPrice` when available,
/// otherwise the conservative rarity baseline. Returns 0 without a price table.
pub fn estimate_item_value(item: &ItemStack, bazaar: Option<&BazaarResponse>) -> f64 {
    if bazaar.is_none() {
        return 0.0;
    }
    item_bazaar_value(item, bazaar).unwrap_or_else(|| unmatched_item_value(item))
}

/// Conservative baseline for a pet with no bazaar price: rarity plus a mild
/// level bonus derived from its XP and tier.
fn unmatched_pet_value(pet: &Pet) -> f64 {
    let level = leveling::pet_level(pet.exp, &pet.tier);
    let factor = 1.0 + 0.5 * (level / 100.0).clamp(0.0, 1.0);
    rarity_baseline(Some(&pet.tier)) * factor
}

/// Display an integer SkyBlock level with its `X / 100 XP` progress.
pub fn skyblock_level_label(level: f64, progress: f64) -> String {
    format!(
        "{} · {:.0}/100 XP",
        level.floor() as i64,
        progress.clamp(0.0, 100.0).round()
    )
}

fn contains_token(text: &str, tokens: &[&str]) -> bool {
    let upper = text.to_ascii_uppercase();
    upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| tokens.contains(&word))
}

fn is_cosmetic(item: &ItemStack) -> bool {
    if let Some(name) = &item.display_name {
        if contains_token(name, COSMETIC_TOKENS) {
            return true;
        }
    }
    if let Some(tag) = &item.tag {
        if contains_token(tag, COSMETIC_TOKENS) {
            return true;
        }
    }
    item.lore.iter().any(|line| contains_token(line, COSMETIC_TOKENS))
}

/// Returns the bazaar-matched value of the container (for per-container
/// breakdown); unmatched baseline values are accumulated in `unmatched`.
fn apply_items(
    slots: Vec<Option<ItemStack>>,
    bazaar: Option<&BazaarResponse>,
    total: &mut f64,
    cosmetic: &mut f64,
    unmatched: &mut f64,
) -> f64 {
    let mut matched_value = 0.0;
    for slot in slots.into_iter().flatten() {
        let value = match item_bazaar_value(&slot, bazaar) {
            Some(price) => {
                matched_value += price;
                price
            }
            None => {
                let baseline = if bazaar.is_some() {
                    unmatched_item_value(&slot)
                } else {
                    0.0
                };
                *unmatched += baseline;
                baseline
            }
        };
        if value > 0.0 {
            *total += value;
            if is_cosmetic(&slot) {
                *cosmetic += value;
            }
        }
    }
    matched_value
}

/// `(bazaar-matched pet value, rarity-baseline pet value)`.
fn estimate_pets(member: &SkyblockMember, bazaar: Option<&BazaarResponse>) -> (f64, f64) {
    let bazaar = match bazaar {
        Some(b) => b,
        None => return (0.0, 0.0),
    };
    let pets = member.pets_data.as_ref().map(|p| p.pets.as_slice()).unwrap_or(&[]);
    let mut matched = 0.0;
    let mut baseline = 0.0;
    for pet in pets {
        let mut candidates = vec![
            format!("{}_{}", pet.tier.to_ascii_uppercase(), pet.kind.to_ascii_uppercase()),
            pet.kind.to_ascii_uppercase(),
        ];
        if let Some(held) = &pet.held_item {
            candidates.push(normalize_id(held));
        }
        let price = candidates.iter().find_map(|c| exact_lookup(bazaar, c));
        match price {
            Some(price) => matched += price,
            None => baseline += unmatched_pet_value(pet),
        }
    }
    (matched, baseline)
}

/// Read skill XP from `player_data.experience`, preferring `SKILL_{key}`
/// (Hypixel's real key) and falling back to bare `{key}`.
fn skill_xp(exp_map: Option<&JsonMap>, key: &str) -> f64 {
    let prefixed = format!("SKILL_{}", key);
    exp_map
        .and_then(|m| {
            m.get(prefixed.as_str())
                .or_else(|| m.get(key))
                .and_then(|v| v.as_f64())
        })
        .unwrap_or(0.0)
}

/// Cumulative XP thresholds from a `/v2/resources/skyblock/skills` entry.
fn resource_curve(resource: Option<&SkillResource>) -> Option<Vec<f64>> {
    let mut curve: Vec<f64> = resource?
        .levels
        .iter()
        .map(|l| l.total_exp_required)
        .filter(|xp| xp.is_finite() && *xp > 0.0)
        .collect();
    curve.sort_by(|a, b| a.total_cmp(b));
    curve.dedup();
    (!curve.is_empty()).then_some(curve)
}

/// Aggregate the main analytics metrics for a SkyBlock profile member.
pub fn summarize(
    member: &SkyblockMember,
    profile: &SkyblockProfile,
    skills_res: Option<&SkillsResource>,
    bazaar: Option<&BazaarResponse>,
) -> AnalyticsSummary {
    let mut summary = AnalyticsSummary::default();

    // Hypixel awards 100 SkyBlock XP per level; no upper cap (0.27.2+ allows > 600).
    let sb_xp = member
        .leveling
        .as_ref()
        .and_then(|l| l.experience)
        .filter(|xp| xp.is_finite() && *xp > 0.0)
        .unwrap_or(0.0);
    summary.skyblock_level = (sb_xp / 100.0).floor();
    summary.skyblock_level_progress = (sb_xp - summary.skyblock_level * 100.0).clamp(0.0, 100.0);

    let exp_map = member.player_data.as_ref().map(|p| &p.experience);
    for (key, name) in SKILL_KEYS {
        let xp = skill_xp(exp_map, key);
        let prefixed = format!("SKILL_{}", key);
        let resource = skills_res
            .and_then(|r| r.skills.get(prefixed.as_str()).or_else(|| r.skills.get(*key)));
        let level = leveling::skill_level_from_json(xp, resource);
        summary.skills.push(SkillSummary {
            key: (*key).to_string(),
            name: (*name).to_string(),
            xp,
            level,
        });
    }
    // SkyCrypt "Average Skill Level": arithmetic mean of the 10 integer skill
    // levels (Runecrafting / Social / Dungeoneering excluded), 2 decimals.
    let level_sum: f64 = AVERAGE_SKILL_KEYS
        .iter()
        .map(|key| {
            let xp = skill_xp(exp_map, key);
            let prefixed = format!("SKILL_{}", key);
            let resource = skills_res
                .and_then(|r| r.skills.get(prefixed.as_str()).or_else(|| r.skills.get(*key)));
            leveling::skill_level(xp, resource_curve(resource).as_deref()).floor()
        })
        .sum();
    summary.skill_average =
        (level_sum / AVERAGE_SKILL_KEYS.len() as f64 * 100.0).round() / 100.0;

    let slayer_bosses = member.slayer.as_ref().map(|s| &s.slayer_bosses);
    for (boss, display) in SLAYER_BOSSES {
        let xp = slayer_bosses
            .and_then(|m| m.get(*boss))
            .and_then(|b| b.xp)
            .unwrap_or(0.0);
        let level = leveling::slayer_level(xp, boss);
        summary.total_slayer_xp += xp;
        summary.slayers.push(((*display).to_string(), xp, level));
    }

    let catacombs_xp = member
        .dungeons
        .as_ref()
        .and_then(|d| d.dungeon_types.get("catacombs"))
        .and_then(|v| v.get("experience"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    summary.catacombs_level = leveling::catacombs_level(catacombs_xp);

    if let Some(dungeons) = &member.dungeons {
        let levels: Vec<f64> = DUNGEON_CLASSES
            .iter()
            .map(|class| {
                let xp = dungeons
                    .player_classes
                    .get(*class)
                    .and_then(|c| c.experience)
                    .unwrap_or(0.0);
                leveling::class_level(xp)
            })
            .collect();
        summary.class_average = levels.iter().sum::<f64>() / DUNGEON_CLASSES.len() as f64;
    }

    summary.purse = member.currencies.as_ref().map(|c| c.coin_purse).unwrap_or(0.0);
    summary.bank = profile.banking.as_ref().map(|b| b.balance).unwrap_or(0.0);
    summary.fairy_souls = member.fairy_soul.as_ref().and_then(|f| f.total_collected).unwrap_or(0);
    summary.essence_total = member
        .currencies
        .as_ref()
        .map(|c| c.essence.values().filter_map(|e| e.current).sum())
        .unwrap_or(0.0);

    let mut breakdown = Vec::new();
    breakdown.push(("Purse".to_string(), summary.purse));
    breakdown.push(("Bank".to_string(), summary.bank));

    let mut items_total = 0.0;
    let mut cosmetic_total = 0.0;
    let mut unmatched_total = 0.0;
    match bazaar {
        Some(_) => {
            for key in INVENTORY_CONTAINERS {
                if let Some(container) = member.inventory.get(*key) {
                    let slots = nbt::decode_container_or_map(container);
                    let value = apply_items(
                        slots,
                        bazaar,
                        &mut items_total,
                        &mut cosmetic_total,
                        &mut unmatched_total,
                    );
                    if value > 0.0 {
                        breakdown.push((format!("inventory.{}", key), value));
                    }
                }
            }
            let (pets_value, pets_baseline) = estimate_pets(member, bazaar);
            if pets_value > 0.0 {
                items_total += pets_value;
                breakdown.push(("Pets".to_string(), pets_value));
            }
            if pets_baseline > 0.0 {
                items_total += pets_baseline;
                breakdown.push(("Pets (rarity baseline)".to_string(), pets_baseline));
            }
            if unmatched_total > 0.0 {
                breakdown.push((
                    "Unmatched items (rarity baseline)".to_string(),
                    unmatched_total,
                ));
            }
        }
        None => {
            // Without a bazaar price table, only coins / bank can be valued.
            breakdown.push(("Items (bazaar unavailable)".to_string(), 0.0));
        }
    }

    summary.networth = summary.purse + summary.bank + items_total;
    summary.non_cosmetic_networth = summary.networth - cosmetic_total;
    summary.networth_breakdown = breakdown;
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use serde_json::json;
    use std::io::Write;

    fn nbt_field(tag: u8, name: &str, body: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(body);
        out
    }

    fn nbt_str(name: &str, value: &str) -> Vec<u8> {
        let mut body = (value.len() as u16).to_be_bytes().to_vec();
        body.extend_from_slice(value.as_bytes());
        nbt_field(0x08, name, &body)
    }

    fn nbt_byte(name: &str, value: i8) -> Vec<u8> {
        nbt_field(0x01, name, &[value as u8])
    }

    fn nbt_compound(name: &str, children: Vec<u8>) -> Vec<u8> {
        let mut body = children;
        body.push(0x00);
        nbt_field(0x0a, name, &body)
    }

    fn nbt_list_header(name: &str, item_type: u8, len: i32) -> Vec<u8> {
        let mut body = vec![item_type];
        body.extend_from_slice(&len.to_be_bytes());
        nbt_field(0x09, name, &body)
    }

    fn nbt_string_list(name: &str, lines: &[&str]) -> Vec<u8> {
        let mut out = nbt_list_header(name, 0x08, lines.len() as i32);
        for line in lines {
            out.extend_from_slice(&(line.len() as u16).to_be_bytes());
            out.extend_from_slice(line.as_bytes());
        }
        out
    }

    /// One LEGENDARY item with no bazaar product, to exercise the fallback.
    fn unmatched_inventory_json() -> serde_json::Value {
        let mut slot = Vec::new();
        slot.extend(nbt_str("id", "minecraft:diamond_sword"));
        slot.extend(nbt_byte("Count", 1));
        slot.extend(nbt_compound(
            "tag",
            join(
                nbt_compound(
                    "display",
                    join(
                        nbt_str("Name", "§6§oHyperion"),
                        nbt_string_list("Lore", &["§6§oLEGENDARY SWORD"]),
                    ),
                ),
                nbt_compound("ExtraAttributes", nbt_str("id", "HYPERION")),
            ),
        ));

        let mut list = nbt_list_header("i", 0x0a, 1);
        list.extend(slot);
        list.push(0x00);

        let mut root = vec![0x0a, 0x00, 0x00];
        root.extend(list);
        root.push(0x00);

        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&root).unwrap();
        let compressed = encoder.finish().unwrap();
        json!({ "type": 0, "data": B64.encode(compressed) })
    }

    fn join(mut a: Vec<u8>, b: Vec<u8>) -> Vec<u8> {
        a.extend_from_slice(&b);
        a
    }

    /// Build a minimal gzip+base64 NBT container with two items:
    /// 64x ENCHANTED_DIAMOND (100 coins each) and 1x WARDED_SKIN (500 coins).
    fn inventory_json() -> serde_json::Value {
        let mut slot0 = Vec::new();
        slot0.extend(nbt_str("id", "minecraft:diamond"));
        slot0.extend(nbt_byte("Count", 64));
        slot0.extend(nbt_compound(
            "tag",
            join(
                nbt_compound("display", nbt_str("Name", "§a§oEnchanted Diamond")),
                nbt_compound("ExtraAttributes", nbt_str("id", "ENCHANTED_DIAMOND")),
            ),
        ));

        let mut slot1 = Vec::new();
        slot1.extend(nbt_str("id", "minecraft:skull"));
        slot1.extend(nbt_byte("Count", 1));
        slot1.extend(nbt_compound(
            "tag",
            join(
                nbt_compound("display", nbt_str("Name", "§c§oWARDED SKIN")),
                nbt_compound("ExtraAttributes", nbt_str("id", "WARDED_SKIN")),
            ),
        ));

        let mut list = nbt_list_header("i", 0x0a, 2);
        list.extend(slot0);
        list.push(0x00);
        list.extend(slot1);
        list.push(0x00);

        let mut root = vec![0x0a, 0x00, 0x00];
        root.extend(list);
        root.push(0x00);

        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&root).unwrap();
        let compressed = encoder.finish().unwrap();
        json!({ "type": 0, "data": B64.encode(compressed) })
    }

    fn sample_bazaar() -> BazaarResponse {
        serde_json::from_value(json!({
            "success": true,
            "products": {
                "ENCHANTED_DIAMOND": {
                    "product_id": "ENCHANTED_DIAMOND",
                    "quick_status": { "sellPrice": 100.0, "buyPrice": 110.0 }
                },
                "WARDED_SKIN": {
                    "product_id": "WARDED_SKIN",
                    "quick_status": { "sellPrice": 500.0, "buyPrice": 550.0 }
                }
            }
        }))
        .unwrap()
    }

    #[test]
    fn empty_member_does_not_panic() {
        let summary = summarize(
            &SkyblockMember::default(),
            &SkyblockProfile::default(),
            None,
            None,
        );
        assert_eq!(summary.skyblock_level, 0.0);
        assert_eq!(summary.skyblock_level_progress, 0.0);
        assert_eq!(summary.skill_average, 0.0);
        assert_eq!(summary.total_slayer_xp, 0.0);
        assert_eq!(summary.catacombs_level, 0.0);
        assert_eq!(summary.class_average, 0.0);
        assert_eq!(summary.networth, 0.0);
        assert_eq!(summary.non_cosmetic_networth, 0.0);
        assert_eq!(summary.fairy_souls, 0);
        assert_eq!(summary.skills.len(), SKILL_KEYS.len());
        assert_eq!(summary.slayers.len(), SLAYER_BOSSES.len());
        assert!(summary
            .networth_breakdown
            .iter()
            .any(|(k, _)| k == "Items (bazaar unavailable)"));
    }

    #[test]
    fn summarize_sample_member() {
        let member: SkyblockMember = serde_json::from_value(json!({
            "leveling": { "experience": 12_345.0 },
            "player_data": {
                "experience": {
                    "SKILL_FARMING": 675.0,
                    "SKILL_COMBAT": 175.0,
                    "SKILL_MINING": 375.0,
                    "SKILL_FORAGING": 50.0,
                    "SKILL_FORAGING_extra_level_cap": 999_999_999.0
                }
            },
            "currencies": {
                "coin_purse": 1_000_000.0,
                "essence": { "WITHER": { "current": 500.0 } }
            },
            "dungeons": {
                "dungeon_types": { "catacombs": { "experience": 1_538_895.0 } },
                "player_classes": {
                    "healer": { "experience": 675.0 },
                    "mage": { "experience": 675.0 },
                    "berserker": { "experience": 675.0 },
                    "archer": { "experience": 675.0 },
                    "tank": { "experience": 675.0 }
                }
            },
            "slayer": { "slayer_bosses": { "zombie": { "xp": 1_000_000.0 } } },
            "fairy_soul": { "total_collected": 200 },
            "inventory": { "inv_contents": inventory_json() }
        }))
        .unwrap();

        let profile: SkyblockProfile = serde_json::from_value(json!({
            "profile_id": "abc",
            "cute_name": "Mango",
            "banking": { "balance": 500_000.0 }
        }))
        .unwrap();

        let bazaar = sample_bazaar();
        let summary = summarize(&member, &profile, None, Some(&bazaar));

        assert_eq!(summary.skyblock_level, 123.0);
        assert_eq!(summary.skyblock_level_progress, 45.0);
        assert_eq!(skyblock_level_label(summary.skyblock_level, summary.skyblock_level_progress), "123 · 45/100 XP");
        // 10 integer levels: 4 + 3 + 2 + 1 + six zeros = 10 -> 1.00
        assert_eq!(summary.skill_average, 1.0);
        assert_eq!(summary.total_slayer_xp, 1_000_000.0);
        assert_eq!(summary.slayers[0].1, 1_000_000.0);
        assert_eq!(summary.slayers[0].2, leveling::slayer_level(1_000_000.0, "zombie"));
        assert_eq!(summary.catacombs_level, leveling::catacombs_level(1_538_895.0));
        assert_eq!(summary.class_average, leveling::class_level(675.0));
        assert_eq!(summary.purse, 1_000_000.0);
        assert_eq!(summary.bank, 500_000.0);
        assert_eq!(summary.fairy_souls, 200);
        assert_eq!(summary.essence_total, 500.0);
        // 1,000,000 purse + 500,000 bank + 64*100 enchanted diamond + 500 warded skin
        assert_eq!(summary.networth, 1_506_900.0);
        assert_eq!(summary.non_cosmetic_networth, 1_506_400.0);
        assert!(summary
            .networth_breakdown
            .iter()
            .any(|(k, v)| k == "inventory.inv_contents" && *v == 6_900.0));
    }

    #[test]
    fn estimate_item_value_matching() {
        let bazaar = sample_bazaar();
        let item = ItemStack {
            id: "minecraft:diamond".into(),
            count: 64,
            tag: Some("ENCHANTED_DIAMOND".into()),
            ..Default::default()
        };
        assert_eq!(estimate_item_value(&item, Some(&bazaar)), 6400.0);
        assert_eq!(estimate_item_value(&item, None), 0.0);

        // Fuzzy match from cleaned display name
        let by_name = ItemStack {
            id: "minecraft:diamond".into(),
            count: 2,
            display_name: Some("Enchanted Diamond".into()),
            ..Default::default()
        };
        assert_eq!(estimate_item_value(&by_name, Some(&bazaar)), 200.0);

        // Unmatched item gets a conservative rarity baseline instead of 0.
        let unknown = ItemStack {
            id: "minecraft:bedrock".into(),
            count: 1,
            tag: Some("HYPERION".into()),
            ..Default::default()
        };
        assert_eq!(estimate_item_value(&unknown, Some(&bazaar)), 1_000.0);
        assert_eq!(item_bazaar_value(&unknown, Some(&bazaar)), None);
        assert_eq!(estimate_item_value(&unknown, None), 0.0);

        let legendary = ItemStack {
            rarity: Some("LEGENDARY".into()),
            count: 2,
            enchantments: vec![("sharpness".into(), 6)],
            ..unknown.clone()
        };
        // 10M * 2 * (1 + 0.03) enchantment bonus
        assert_eq!(
            unmatched_item_value(&legendary),
            10_000_000.0 * 2.0 * 1.03
        );
        assert_eq!(estimate_item_value(&legendary, Some(&bazaar)), unmatched_item_value(&legendary));
    }

    #[test]
    fn skills_resource_overrides_builtin_curve() {
        let resource: SkillsResource = serde_json::from_value(json!({
            "success": true,
            "skills": {
                "FARMING": {
                    "name": "Farming",
                    "maxLevel": 2,
                    "levels": [
                        { "level": 1, "totalExpRequired": 50.0 },
                        { "level": 2, "totalExpRequired": 150.0 }
                    ]
                }
            }
        }))
        .unwrap();
        let member: SkyblockMember = serde_json::from_value(json!({
            "player_data": { "experience": { "FARMING": 100.0 } }
        }))
        .unwrap();
        let summary = summarize(&member, &SkyblockProfile::default(), Some(&resource), None);
        assert_eq!(summary.skills[0].level, 1.5);
    }

    #[test]
    fn real_skill_keys_produce_nonzero_average() {
        let member: SkyblockMember = serde_json::from_value(json!({
            "player_data": {
                "experience": {
                    "SKILL_FARMING": 10342289117.115435,
                    "SKILL_FORAGING_extra_level_cap": 999_999_999.0
                }
            }
        }))
        .unwrap();
        let summary = summarize(&member, &SkyblockProfile::default(), None, None);
        assert_eq!(summary.skills[0].xp, 10342289117.115435);
        assert!((summary.skills[0].level - 60.0).abs() < 1e-6);
        // Extra-level-cap keys are not skills and must be ignored.
        assert_eq!(summary.skills[3].xp, 0.0);
        assert_eq!(summary.skills[3].level, 0.0);
        assert!((summary.skill_average - 60.0 / AVERAGE_SKILL_KEYS.len() as f64).abs() < 1e-6);
        assert!(summary.skill_average > 0.0);
    }

    #[test]
    fn average_skill_level_uses_ten_integer_levels() {
        const LEVEL_60_XP: f64 = 10_342_289_117.115435;
        let mut experience = json!({});
        for key in AVERAGE_SKILL_KEYS {
            experience[format!("SKILL_{}", key)] = json!(LEVEL_60_XP);
        }
        // Excluded skills must not move the average.
        for key in ["RUNECRAFTING", "SOCIAL", "DUNGEONEERING"] {
            experience[format!("SKILL_{}", key)] = json!(LEVEL_60_XP);
        }
        let member: SkyblockMember = serde_json::from_value(json!({
            "player_data": { "experience": experience }
        }))
        .unwrap();
        let summary = summarize(&member, &SkyblockProfile::default(), None, None);
        assert_eq!(AVERAGE_SKILL_KEYS.len(), 10);
        assert_eq!(summary.skill_average, 60.0);
        assert_eq!(summary.skills.len(), SKILL_KEYS.len());
    }

    #[test]
    fn skyblock_level_is_integer_with_progress() {
        let member: SkyblockMember = serde_json::from_value(json!({
            "leveling": { "experience": 57_838.0 }
        }))
        .unwrap();
        let summary = summarize(&member, &SkyblockProfile::default(), None, None);
        assert_eq!(summary.skyblock_level, 578.0);
        assert_eq!(summary.skyblock_level_progress, 38.0);
        assert_eq!(
            skyblock_level_label(summary.skyblock_level, summary.skyblock_level_progress),
            "578 · 38/100 XP"
        );

        // No 500 cap: 0.27.2+ profiles can exceed 600.
        let high: SkyblockMember = serde_json::from_value(json!({
            "leveling": { "experience": 60_123.0 }
        }))
        .unwrap();
        let summary = summarize(&high, &SkyblockProfile::default(), None, None);
        assert_eq!(summary.skyblock_level, 601.0);
        assert_eq!(summary.skyblock_level_progress, 23.0);
    }

    #[test]
    fn networth_baseline_is_reported_in_breakdown() {
        let member: SkyblockMember = serde_json::from_value(json!({
            "currencies": { "coin_purse": 1_000_000.0 },
            "inventory": { "inv_contents": unmatched_inventory_json() },
            "pets_data": {
                "pets": [{ "type": "ENDER_DRAGON", "tier": "LEGENDARY", "exp": 25_000_000.0 }]
            }
        }))
        .unwrap();
        let bazaar = sample_bazaar();
        let summary = summarize(&member, &SkyblockProfile::default(), None, Some(&bazaar));

        assert!(summary.networth.is_finite() && summary.networth > 0.0);
        let baseline = summary
            .networth_breakdown
            .iter()
            .find(|(k, _)| k == "Unmatched items (rarity baseline)")
            .map(|(_, v)| *v)
            .expect("unmatched item baseline is listed separately");
        assert_eq!(baseline, 10_000_000.0);
        assert!(summary
            .networth_breakdown
            .iter()
            .any(|(k, v)| k == "Pets (rarity baseline)" && *v > 0.0));
        // Breakdown must be transparent: its entries add up to networth.
        let breakdown_sum: f64 = summary.networth_breakdown.iter().map(|(_, v)| *v).sum();
        assert!((breakdown_sum - summary.networth).abs() < 1e-6);
        // Conservative bounds: a single LEGENDARY item + one pet cannot exceed 100M.
        assert!(summary.networth < 100_000_000.0);
    }

    #[test]
    fn skill_xp_prefers_prefixed_key_over_bare_key() {
        let member: SkyblockMember = serde_json::from_value(json!({
            "player_data": {
                "experience": {
                    "SKILL_FARMING": 675.0,
                    "FARMING": 100.0
                }
            }
        }))
        .unwrap();
        let summary = summarize(&member, &SkyblockProfile::default(), None, None);
        assert_eq!(summary.skills[0].xp, 675.0);
        assert_eq!(summary.skills[0].level, 4.0);
    }
}
