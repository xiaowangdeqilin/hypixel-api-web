//! SkyBlock analytics aggregation: levels, slayers, essence and approximate networth.
//!
//! Networth is estimated from coins, bank, NBT item containers and (when a
//! bazaar price table is supplied) `quick_status.sell_price` lookups. Auction
//! House prices are not available here, so unique / non-bazaar items contribute
//! 0 to the estimate.

use crate::leveling;
use crate::models::{
    BazaarProduct, BazaarResponse, JsonMap, SkyblockMember, SkyblockProfile, SkillsResource,
};
use crate::nbt::{self, ItemStack};
use serde::{Deserialize, Serialize};

/// First 8 entries are core skills used for `skill_average`; the rest are extended skills.
/// Keys are bare skill names: XP is read from Hypixel's real `SKILL_{key}` key,
/// falling back to bare `{key}` for older payloads.
pub const SKILL_KEYS: &[(&str, &str)] = &[
    ("FARMING", "Farming"),
    ("COMBAT", "Combat"),
    ("MINING", "Mining"),
    ("FORAGING", "Foraging"),
    ("FISHING", "Fishing"),
    ("ENCHANTING", "Enchanting"),
    ("ALCHEMY", "Alchemy"),
    ("CARPENTRY", "Carpentry"),
    // Extended skills
    ("TAMING", "Taming"),
    ("SOCIAL", "Social"),
    ("RUNECRAFTING", "Runecrafting"),
    ("HUNTING", "Hunting"),
    ("DUNGEONEERING", "Dungeoneering"),
];

pub const CORE_SKILL_COUNT: usize = 8;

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
    /// Estimated SkyBlock level (`leveling.experience / 100.0`, approx. 100 XP/level).
    pub skyblock_level: f64,
    /// Average of the 8 core skill levels.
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

/// Estimate the coin value of one `ItemStack` using bazaar `sellPrice`.
///
/// Candidates are tried in order: `ExtraAttributes.id` (`tag`), Minecraft `id`,
/// and cleaned display name; exact lookups precede prefix fuzzy matching.
/// Returns `item.count * unit_price`, or 0 if no bazaar product matches.
pub fn estimate_item_value(item: &ItemStack, bazaar: Option<&BazaarResponse>) -> f64 {
    let bazaar = match bazaar {
        Some(b) if item.count > 0 => b,
        _ => return 0.0,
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
            return price * item.count as f64;
        }
    }
    0.0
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

fn apply_items(
    slots: Vec<Option<ItemStack>>,
    bazaar: Option<&BazaarResponse>,
    total: &mut f64,
    cosmetic: &mut f64,
) -> f64 {
    let mut category_value = 0.0;
    for slot in slots.into_iter().flatten() {
        let value = estimate_item_value(&slot, bazaar);
        if value > 0.0 {
            category_value += value;
            *total += value;
            if is_cosmetic(&slot) {
                *cosmetic += value;
            }
        }
    }
    category_value
}

fn estimate_pets(member: &SkyblockMember, bazaar: Option<&BazaarResponse>) -> f64 {
    let bazaar = match bazaar {
        Some(b) => b,
        None => return 0.0,
    };
    let pets = member.pets_data.as_ref().map(|p| p.pets.as_slice()).unwrap_or(&[]);
    let mut total = 0.0;
    for pet in pets {
        let mut candidates = vec![
            format!("{}_{}", pet.tier.to_ascii_uppercase(), pet.kind.to_ascii_uppercase()),
            pet.kind.to_ascii_uppercase(),
        ];
        if let Some(held) = &pet.held_item {
            candidates.push(normalize_id(held));
        }
        for candidate in &candidates {
            if let Some(price) = exact_lookup(bazaar, candidate) {
                total += price;
                break;
            }
        }
    }
    total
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

/// Aggregate the main analytics metrics for a SkyBlock profile member.
pub fn summarize(
    member: &SkyblockMember,
    profile: &SkyblockProfile,
    skills_res: Option<&SkillsResource>,
    bazaar: Option<&BazaarResponse>,
) -> AnalyticsSummary {
    let mut summary = AnalyticsSummary::default();

    // Hypixel SkyBlock levels award roughly 100 XP per level; this is an estimate
    // (official leveling rewards and XP caps are not exposed in the member payload).
    let sb_xp = member.leveling.as_ref().and_then(|l| l.experience).unwrap_or(0.0);
    summary.skyblock_level = sb_xp / 100.0;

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
    let core_count = CORE_SKILL_COUNT.min(summary.skills.len());
    summary.skill_average = summary.skills[..core_count]
        .iter()
        .map(|s| s.level)
        .sum::<f64>()
        / core_count as f64;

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
    match bazaar {
        Some(_) => {
            for key in INVENTORY_CONTAINERS {
                if let Some(container) = member.inventory.get(*key) {
                    let slots = nbt::decode_container_or_map(container);
                    let value = apply_items(slots, bazaar, &mut items_total, &mut cosmetic_total);
                    if value > 0.0 {
                        breakdown.push((format!("inventory.{}", key), value));
                    }
                }
            }
            let pets_value = estimate_pets(member, bazaar);
            if pets_value > 0.0 {
                items_total += pets_value;
                breakdown.push(("Pets".to_string(), pets_value));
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

        assert_eq!(summary.skyblock_level, 123.45);
        assert_eq!(summary.skill_average, (4.0 + 2.0 + 3.0 + 1.0) / 8.0);
        assert_eq!(summary.total_slayer_xp, 1_000_000.0);
        assert_eq!(summary.slayers[0].1, 1_000_000.0);
        assert_eq!(summary.slayers[0].2, 8.0);
        assert_eq!(summary.catacombs_level, 20.0);
        assert_eq!(summary.class_average, 4.0);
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

        // Unknown item contributes 0
        let unknown = ItemStack {
            id: "minecraft:bedrock".into(),
            count: 1,
            tag: Some("HYPERION".into()),
            ..Default::default()
        };
        assert_eq!(estimate_item_value(&unknown, Some(&bazaar)), 0.0);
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
        assert!((summary.skill_average - 60.0 / CORE_SKILL_COUNT as f64).abs() < 1e-6);
        assert!(summary.skill_average > 0.0);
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
