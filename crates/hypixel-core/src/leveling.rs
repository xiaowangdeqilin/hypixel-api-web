//! Hypixel Network / SkyBlock leveling curves (pure Rust).
//!
//! All functions accept an XP value and return a level with fractional progress.
//!
//! # Authoritative curve sources (resources version 0.28.0.15)
//!
//! * Hypixel `/v2/resources/skyblock/skills`, `version: "0.28.0.15"`, field
//!   `levels[].totalExpRequired` of a `maxLevel: 60` skill (Mining, Combat,
//!   Farming, Enchanting, Taming share the same base curve).
//! * NotEnoughUpdates `constants/leveling.json`: `leveling_xp` (per-level skill
//!   deltas), `catacombs` (per-level dungeon deltas) and `slayer_xp` (per-boss
//!   cumulative thresholds). Cumulating `leveling_xp` reproduces the official
//!   `totalExpRequired` array exactly; cumulating `catacombs` reproduces the
//!   SkyCrypt / Elite / SkyPrizm dungeon table.
//! * Pet XP is a separate progression (`50 * L * (L - 1)` with a tabulated
//!   early segment) and is independent of the skill / dungeon / slayer curves.
//!
//! The previous `50 * L * (L - 1) + 75` approximation is no longer used.

const DEFAULT_SKILL_MAX: usize = 60;
const DEFAULT_CLASS_MAX: usize = 50;
const CATACOMBS_MAX: usize = 60;

/// XP per level above the official skill cap when a larger `max_level` is
/// requested (same 200,000,000 XP/level extension used by NEU for dungeons).
const SKILL_XP_OVERCAP: f64 = 200_000_000.0;

/// Official cumulative `totalExpRequired` for skill levels 1..=60
/// (`/v2/resources/skyblock/skills` version 0.28.0.15, e.g. Mining/Combat).
/// Identical to the cumulative sum of NEU `leveling_xp`.
pub const SKILL_XP_TABLE: [f64; 60] = [
    50.0, 175.0, 375.0, 675.0,
    1_175.0, 1_925.0, 2_925.0, 4_425.0,
    6_425.0, 9_925.0, 14_925.0, 22_425.0,
    32_425.0, 47_425.0, 67_425.0, 97_425.0,
    147_425.0, 222_425.0, 322_425.0, 522_425.0,
    822_425.0, 1_222_425.0, 1_722_425.0, 2_322_425.0,
    3_022_425.0, 3_822_425.0, 4_722_425.0, 5_722_425.0,
    6_822_425.0, 8_022_425.0, 9_322_425.0, 10_722_425.0,
    12_222_425.0, 13_822_425.0, 15_522_425.0, 17_322_425.0,
    19_222_425.0, 21_222_425.0, 23_322_425.0, 25_522_425.0,
    27_822_425.0, 30_222_425.0, 32_722_425.0, 35_322_425.0,
    38_072_425.0, 40_972_425.0, 44_072_425.0, 47_472_425.0,
    51_172_425.0, 55_172_425.0, 59_472_425.0, 64_072_425.0,
    68_972_425.0, 74_172_425.0, 79_672_425.0, 85_472_425.0,
    91_572_425.0, 97_972_425.0, 104_672_425.0, 111_672_425.0,
];

/// Cumulative Catacombs / dungeon-class XP for levels 1..=201, i.e. the
/// cumulative sum of NEU `constants/leveling.json` -> `catacombs`.
/// Levels 1..=50 are the in-game ladder; every delta from level 51 on is
/// exactly 200,000,000 XP. `catacombs_level` caps at 60, `class_level` at 50.
pub const CATACOMBS_XP_TABLE: [f64; 201] = [
    50.0, 125.0, 235.0, 395.0,
    625.0, 955.0, 1_425.0, 2_095.0,
    3_045.0, 4_385.0, 6_275.0, 8_940.0,
    12_700.0, 17_960.0, 25_340.0, 35_640.0,
    50_040.0, 70_040.0, 97_640.0, 135_640.0,
    188_140.0, 259_640.0, 356_640.0, 488_640.0,
    668_640.0, 911_640.0, 1_239_640.0, 1_684_640.0,
    2_284_640.0, 3_084_640.0, 4_149_640.0, 5_559_640.0,
    7_459_640.0, 9_959_640.0, 13_259_640.0, 17_559_640.0,
    23_159_640.0, 30_359_640.0, 39_559_640.0, 51_559_640.0,
    66_559_640.0, 85_559_640.0, 109_559_640.0, 139_559_640.0,
    177_559_640.0, 225_559_640.0, 285_559_640.0, 360_559_640.0,
    453_559_640.0, 569_809_640.0, 769_809_640.0, 969_809_640.0,
    1_169_809_640.0, 1_369_809_640.0, 1_569_809_640.0, 1_769_809_640.0,
    1_969_809_640.0, 2_169_809_640.0, 2_369_809_640.0, 2_569_809_640.0,
    2_769_809_640.0, 2_969_809_640.0, 3_169_809_640.0, 3_369_809_640.0,
    3_569_809_640.0, 3_769_809_640.0, 3_969_809_640.0, 4_169_809_640.0,
    4_369_809_640.0, 4_569_809_640.0, 4_769_809_640.0, 4_969_809_640.0,
    5_169_809_640.0, 5_369_809_640.0, 5_569_809_640.0, 5_769_809_640.0,
    5_969_809_640.0, 6_169_809_640.0, 6_369_809_640.0, 6_569_809_640.0,
    6_769_809_640.0, 6_969_809_640.0, 7_169_809_640.0, 7_369_809_640.0,
    7_569_809_640.0, 7_769_809_640.0, 7_969_809_640.0, 8_169_809_640.0,
    8_369_809_640.0, 8_569_809_640.0, 8_769_809_640.0, 8_969_809_640.0,
    9_169_809_640.0, 9_369_809_640.0, 9_569_809_640.0, 9_769_809_640.0,
    9_969_809_640.0, 10_169_809_640.0, 10_369_809_640.0, 10_569_809_640.0,
    10_769_809_640.0, 10_969_809_640.0, 11_169_809_640.0, 11_369_809_640.0,
    11_569_809_640.0, 11_769_809_640.0, 11_969_809_640.0, 12_169_809_640.0,
    12_369_809_640.0, 12_569_809_640.0, 12_769_809_640.0, 12_969_809_640.0,
    13_169_809_640.0, 13_369_809_640.0, 13_569_809_640.0, 13_769_809_640.0,
    13_969_809_640.0, 14_169_809_640.0, 14_369_809_640.0, 14_569_809_640.0,
    14_769_809_640.0, 14_969_809_640.0, 15_169_809_640.0, 15_369_809_640.0,
    15_569_809_640.0, 15_769_809_640.0, 15_969_809_640.0, 16_169_809_640.0,
    16_369_809_640.0, 16_569_809_640.0, 16_769_809_640.0, 16_969_809_640.0,
    17_169_809_640.0, 17_369_809_640.0, 17_569_809_640.0, 17_769_809_640.0,
    17_969_809_640.0, 18_169_809_640.0, 18_369_809_640.0, 18_569_809_640.0,
    18_769_809_640.0, 18_969_809_640.0, 19_169_809_640.0, 19_369_809_640.0,
    19_569_809_640.0, 19_769_809_640.0, 19_969_809_640.0, 20_169_809_640.0,
    20_369_809_640.0, 20_569_809_640.0, 20_769_809_640.0, 20_969_809_640.0,
    21_169_809_640.0, 21_369_809_640.0, 21_569_809_640.0, 21_769_809_640.0,
    21_969_809_640.0, 22_169_809_640.0, 22_369_809_640.0, 22_569_809_640.0,
    22_769_809_640.0, 22_969_809_640.0, 23_169_809_640.0, 23_369_809_640.0,
    23_569_809_640.0, 23_769_809_640.0, 23_969_809_640.0, 24_169_809_640.0,
    24_369_809_640.0, 24_569_809_640.0, 24_769_809_640.0, 24_969_809_640.0,
    25_169_809_640.0, 25_369_809_640.0, 25_569_809_640.0, 25_769_809_640.0,
    25_969_809_640.0, 26_169_809_640.0, 26_369_809_640.0, 26_569_809_640.0,
    26_769_809_640.0, 26_969_809_640.0, 27_169_809_640.0, 27_369_809_640.0,
    27_569_809_640.0, 27_769_809_640.0, 27_969_809_640.0, 28_169_809_640.0,
    28_369_809_640.0, 28_569_809_640.0, 28_769_809_640.0, 28_969_809_640.0,
    29_169_809_640.0, 29_369_809_640.0, 29_569_809_640.0, 29_769_809_640.0,
    29_969_809_640.0, 30_169_809_640.0, 30_369_809_640.0, 30_569_809_640.0,
    30_769_809_640.0,
];

/// Slayer cumulative XP thresholds (levels 1..=9) for Revenant Horror (zombie)
/// and Tarantula Broodfather (spider), from NEU `slayer_xp`.
pub const SLAYER_XP_ZOMBIE_SPIDER: &[f64] = &[
    5.0,
    15.0,
    200.0,
    1_000.0,
    5_000.0,
    20_000.0,
    100_000.0,
    400_000.0,
    1_000_000.0,
];

/// Slayer cumulative XP thresholds (levels 1..=9) for Sven Packmaster (wolf),
/// Voidgloom Seraph (enderman) and Inferno Demonlord (blaze), from NEU `slayer_xp`.
pub const SLAYER_XP_WOLF_ENDERMAN_BLAZE: &[f64] = &[
    10.0,
    30.0,
    250.0,
    1_500.0,
    5_000.0,
    20_000.0,
    100_000.0,
    400_000.0,
    1_000_000.0,
];

/// Slayer cumulative XP thresholds (levels 1..=5) for Riftstalker Bloodfiend
/// (vampire), from NEU `slayer_xp`.
pub const SLAYER_XP_VAMPIRE: &[f64] = &[20.0, 75.0, 240.0, 840.0, 2_400.0];

/// Backwards-compatible level-indexed ladder (`SLAYER_XP[level]`), retained for
/// downstream users. Now authoritative: index 0 = 0 XP, index 1..=9 = the
/// zombie/spider ladder. `slayer_level` uses the boss-specific tables instead.
pub const SLAYER_XP: &[f64] = &[
    0.0,
    5.0,
    15.0,
    200.0,
    1_000.0,
    5_000.0,
    20_000.0,
    100_000.0,
    400_000.0,
    1_000_000.0,
];

/// Cumulative XP required to reach pet levels 1..=20 (level 1 = 0 XP).
const PET_XP_EARLY: &[f64] = &[
    0.0,
    100.0,
    300.0,
    600.0,
    1_000.0,
    1_500.0,
    2_100.0,
    2_800.0,
    3_600.0,
    4_500.0,
    5_500.0,
    6_600.0,
    7_800.0,
    9_100.0,
    10_500.0,
    12_000.0,
    13_600.0,
    15_300.0,
    17_100.0,
    19_000.0,
];

/// Built-in skill curve: the official 60-level table, extended by
/// `SKILL_XP_OVERCAP` per level when a larger `max_level` is requested.
fn builtin_skill_curve(max_level: usize) -> Vec<f64> {
    let mut curve = SKILL_XP_TABLE.to_vec();
    while curve.len() < max_level {
        curve.push(curve[curve.len() - 1] + SKILL_XP_OVERCAP);
    }
    curve
}

/// Select the authoritative slayer ladder for a boss name (case-insensitive).
/// Unknown bosses fall back to the zombie/spider ladder.
fn slayer_thresholds(boss: &str) -> &'static [f64] {
    match boss.trim().to_ascii_lowercase().as_str() {
        "wolf" | "enderman" | "blaze" => SLAYER_XP_WOLF_ENDERMAN_BLAZE,
        "vampire" => SLAYER_XP_VAMPIRE,
        _ => SLAYER_XP_ZOMBIE_SPIDER,
    }
}

/// Interpolate a level from strictly increasing cumulative XP thresholds.
///
/// `thresholds[i]` is the XP needed to reach level `i + 1`. Returns a fractional
/// level in `[0, max_level]`.
pub fn level_from_thresholds(xp: f64, thresholds: &[f64], max_level: f64) -> f64 {
    if !xp.is_finite() || xp <= 0.0 || thresholds.is_empty() || max_level <= 0.0 {
        return 0.0;
    }
    let cap = (max_level as usize).min(thresholds.len());
    if cap == 0 || thresholds[0] <= 0.0 {
        return 0.0;
    }
    if xp < thresholds[0] {
        return (xp / thresholds[0]).min(max_level);
    }
    for i in 1..cap {
        let span = thresholds[i] - thresholds[i - 1];
        if span > 0.0 && xp < thresholds[i] {
            return (i as f64 + (xp - thresholds[i - 1]) / span).min(max_level);
        }
    }
    cap as f64
}

/// Hypixel Network Level from `networkExp`.
///
/// Cumulative XP required for level `L` is `1250*(L-1)^2 + 8750*(L-1)`.
/// Inverting that quadratic gives:
/// `L = 1 + (-8750 + sqrt(8750^2 + 5000*exp)) / 2500`.
///
/// Cross-checked against third-party Plancke displays on real snapshots:
/// YangtzeDelta (103,697,703 XP) -> 285.55 (Plancke 285.54),
/// Refraction (140,694,365 XP) -> 333.01 (Plancke 333.01).
pub fn network_level(exp: f64) -> f64 {
    if !exp.is_finite() || exp <= 0.0 {
        return 1.0;
    }
    // Clamp before multiplication so the discriminant stays finite for absurd inputs.
    let exp = exp.min(1e15);
    let level = 1.0 + (-8750.0 + (8750.0_f64.powi(2) + 5000.0 * exp).sqrt()) / 2500.0;
    (level * 100.0).round() / 100.0
}

/// Skill level with a configurable maximum level.
///
/// If `curve` is `None`, [`SKILL_XP_TABLE`] (official 0.28.0.15
/// `totalExpRequired`) is used for levels 1..=60; requested levels beyond 60
/// add 200,000,000 XP each. If `curve` is `Some`, it must be cumulative XP
/// thresholds in ascending order; the effective maximum is
/// `min(max_level, curve.len())`. Returns fractional progress and caps at
/// `max_level`.
pub fn skill_level_with_max(xp: f64, curve: Option<&[f64]>, max_level: usize) -> f64 {
    let max_level = max_level.max(1);
    let level = match curve {
        Some(c) => {
            let mut sorted: Vec<f64> = c.iter().copied().filter(|v| v.is_finite() && *v > 0.0).collect();
            sorted.sort_by(|a, b| a.total_cmp(b));
            sorted.dedup();
            level_from_thresholds(xp, &sorted, max_level as f64)
        }
        None => {
            let builtin = builtin_skill_curve(max_level);
            level_from_thresholds(xp, &builtin, max_level as f64)
        }
    };
    level.min(max_level as f64)
}

/// Skill level using the default maximum level of 60.
pub fn skill_level(xp: f64, curve: Option<&[f64]>) -> f64 {
    skill_level_with_max(xp, curve, DEFAULT_SKILL_MAX)
}

/// Convenience wrapper around [`skill_level`] for a `/v2/resources/skyblock/skills` entry.
pub fn skill_level_from_json(xp: f64, resource: Option<&crate::models::SkillResource>) -> f64 {
    match resource {
        Some(r) if !r.levels.is_empty() => {
            let mut entries: Vec<(i64, f64)> = r
                .levels
                .iter()
                .map(|l| (l.level, l.total_exp_required))
                .collect();
            entries.sort_by(|a, b| a.1.total_cmp(&b.1));
            let curve: Vec<f64> = entries.into_iter().map(|(_, xp)| xp).collect();
            let max = r.max_level.unwrap_or(curve.len() as i64).max(1) as usize;
            skill_level_with_max(xp, Some(&curve), max)
        }
        _ => skill_level(xp, None),
    }
}

/// Slayer level from boss XP and boss name (case-insensitive).
///
/// Uses NEU `slayer_xp`: `zombie`/`spider` (9 levels),
/// `wolf`/`enderman`/`blaze` (9 levels) or `vampire` (5 levels); unknown boss
/// names default to the zombie/spider ladder. Fractional progress is linearly
/// interpolated between adjacent thresholds. XP past the last threshold is
/// **capped** at that ladder's maximum level (no extrapolation).
pub fn slayer_level(xp: f64, boss: &str) -> f64 {
    let table = slayer_thresholds(boss);
    level_from_thresholds(xp, table, table.len() as f64)
}

/// Catacombs level from `dungeon_types.catacombs.experience`.
///
/// Uses [`CATACOMBS_XP_TABLE`] (NEU cumulative `catacombs` XP, 200,000,000 XP
/// per level after 50) with linear interpolation, capped at 60 to preserve the
/// previous public behavior (the in-game cap per NEU `leveling_caps` is 50).
pub fn catacombs_level(xp: f64) -> f64 {
    level_from_thresholds(xp, &CATACOMBS_XP_TABLE, CATACOMBS_MAX as f64)
}

/// Dungeon class level (Healer / Mage / Berserker / Archer / Tank), capped at 50.
///
/// Classes share the Catacombs curve in [`CATACOMBS_XP_TABLE`].
pub fn class_level(xp: f64) -> f64 {
    level_from_thresholds(xp, &CATACOMBS_XP_TABLE, DEFAULT_CLASS_MAX as f64)
}

/// Pet level from pet XP and tier (`LEGENDARY` 100, `EPIC` 90, `RARE` 80,
/// `UNCOMMON` 70, `COMMON` 60; unknown tiers default to 100).
///
/// Uses the standard Hypixel pet XP progression: 0 XP at level 1,
/// `100` XP for level 2, `300` for level 3, ..., `50 * L * (L - 1)` throughout,
/// with the first 20 values tabulated explicitly. This progression is
/// independent of the skill / dungeon / slayer tables above. Returns an integer
/// level plus fractional progress toward the next level, capped at the tier
/// maximum.
pub fn pet_level(exp: f64, tier: &str) -> f64 {
    let max_level: usize = match tier.to_ascii_uppercase().as_str() {
        "COMMON" => 60,
        "UNCOMMON" => 70,
        "RARE" => 80,
        "EPIC" => 90,
        _ => 100, // LEGENDARY or unknown
    };
    if !exp.is_finite() || exp <= 0.0 {
        return 1.0;
    }

    let threshold = |level: usize| -> f64 {
        if level <= PET_XP_EARLY.len() {
            PET_XP_EARLY[level - 1]
        } else {
            50.0 * level as f64 * (level as f64 - 1.0)
        }
    };

    let lvl2 = threshold(2);
    if exp < lvl2 {
        return 1.0 + exp / lvl2;
    }
    for level in 2..max_level {
        let next = threshold(level + 1);
        if exp < next {
            let current = threshold(level);
            return level as f64 + (exp - current) / (next - current);
        }
    }
    max_level as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{SkillLevel, SkillResource};

    #[test]
    fn network_level_boundaries() {
        assert_eq!(network_level(0.0), 1.0);
        assert_eq!(network_level(-100.0), 1.0);
        assert_eq!(network_level(f64::NAN), 1.0);
        // Level 2 requires 10,000 cumulative XP; level 100 requires 13,117,500.
        assert_eq!(network_level(10_000.0), 2.0);
        assert_eq!(network_level(13_117_500.0), 100.0);
        assert_eq!(network_level(1_000_000.0), 26.0); // exactly level 26
        assert!(network_level(f64::MAX).is_finite());
    }

    #[test]
    fn network_level_matches_third_party_displays() {
        // Real snapshots verified against plancke.io/hypixel/player/stats/<IGN>.
        assert_eq!(network_level(103_697_703.0), 285.55); // YangtzeDelta, Plancke 285.54
        assert_eq!(network_level(140_694_365.0), 333.01); // Refraction, Plancke 333.01
        let mut prev = 0.0;
        for exp in [0.0, 10_000.0, 1_000_000.0, 13_117_500.0, 103_697_703.0] {
            let level = network_level(exp);
            assert!(level >= prev);
            assert_eq!(level, (level * 100.0).round() / 100.0);
            prev = level;
        }
    }

    #[test]
    fn authoritative_tables_are_strictly_increasing() {
        assert_eq!(SKILL_XP_TABLE.len(), 60);
        assert_eq!(CATACOMBS_XP_TABLE.len(), 201);
        assert!(SKILL_XP_TABLE.windows(2).all(|w| w[1] > w[0]));
        assert!(CATACOMBS_XP_TABLE.windows(2).all(|w| w[1] > w[0]));
        // NEU `catacombs` deltas are all 200,000,000 from level 51 onwards.
        assert!(CATACOMBS_XP_TABLE.windows(2).skip(50).all(|w| w[1] - w[0] == 200_000_000.0));
        assert_eq!(SLAYER_XP[1..], *SLAYER_XP_ZOMBIE_SPIDER);
    }

    #[test]
    fn skill_level_matches_official_table() {
        // Every official threshold must map back to its exact level.
        for (i, &threshold) in SKILL_XP_TABLE.iter().enumerate() {
            assert_eq!(skill_level(threshold, None), (i + 1) as f64);
        }
        assert_eq!(SKILL_XP_TABLE[0], 50.0);
        assert_eq!(SKILL_XP_TABLE[9], 9_925.0);
        assert_eq!(SKILL_XP_TABLE[49], 55_172_425.0); // L50
        assert_eq!(SKILL_XP_TABLE[54], 79_672_425.0); // L55
        assert_eq!(SKILL_XP_TABLE[59], 111_672_425.0); // L60
        assert_eq!(skill_level(9_925.0, None), 10.0); // required anchor
        assert_eq!(skill_level(10_342_289_117.0, None), 60.0); // cap anchor
        assert_eq!(skill_level(111_672_425.0, None), 60.0);
    }

    #[test]
    fn skill_level_interpolation_and_boundaries() {
        assert_eq!(skill_level(0.0, None), 0.0);
        assert_eq!(skill_level(25.0, None), 0.5);
        assert_eq!(skill_level(50.0, None), 1.0);
        assert_eq!(skill_level(175.0, None), 2.0);
        assert_eq!(skill_level(375.0, None), 3.0);
        assert_eq!(skill_level(675.0, None), 4.0);
        // Midpoint between level 1 (50) and level 2 (175) -> 1.5
        assert_eq!(skill_level(112.5, None), 1.5);
        // Midpoint between level 50 (55,172,425) and 51 (59,472,425) -> 50.5
        assert_eq!(skill_level(57_322_425.0, None), 50.5);
        assert_eq!(skill_level(-5.0, None), 0.0);
        assert_eq!(skill_level(f64::NAN, None), 0.0);
        assert_eq!(skill_level(f64::INFINITY, None), 0.0);
        assert_eq!(skill_level(f64::MAX, None), 60.0);
    }

    #[test]
    fn skill_level_with_custom_curve() {
        let curve = [50.0, 150.0, 300.0];
        assert_eq!(skill_level(0.0, Some(&curve)), 0.0);
        assert_eq!(skill_level(50.0, Some(&curve)), 1.0);
        assert_eq!(skill_level(100.0, Some(&curve)), 1.5);
        assert_eq!(skill_level(300.0, Some(&curve)), 3.0);
        assert_eq!(skill_level(1e12, Some(&curve)), 3.0);
        // max_level override extends the official curve by 200M XP/level.
        let l61 = SKILL_XP_TABLE[59] + SKILL_XP_OVERCAP;
        assert_eq!(skill_level_with_max(l61, None, 70), 61.0);
        assert_eq!(skill_level_with_max(l61 - 100_000_000.0, None, 70), 60.5);
        assert!(skill_level_with_max(1e9, None, 70) > 60.0);
        assert_eq!(skill_level_with_max(f64::MAX, None, 70), 70.0);
        assert_eq!(skill_level_with_max(1e12, None, 0), 1.0);
    }

    #[test]
    fn skill_level_from_json_works() {
        let resource = SkillResource {
            name: "Farming".into(),
            max_level: Some(2),
            levels: vec![
                SkillLevel { level: 1, total_exp_required: 50.0 },
                SkillLevel { level: 2, total_exp_required: 150.0 },
            ],
        };
        assert_eq!(skill_level_from_json(100.0, Some(&resource)), 1.5);
        assert_eq!(skill_level_from_json(150.0, Some(&resource)), 2.0);
        assert_eq!(skill_level_from_json(150.0, None), 1.8);
        assert_eq!(skill_level_from_json(1e15, Some(&resource)), 2.0);
        // No resource -> authoritative built-in table.
        assert_eq!(skill_level_from_json(55_172_425.0, None), 50.0);
        assert_eq!(skill_level_from_json(f64::MAX, None), 60.0);
    }

    #[test]
    fn slayer_level_zombie_spider_branch() {
        assert_eq!(SLAYER_XP_ZOMBIE_SPIDER.len(), 9);
        assert_eq!(slayer_level(0.0, "zombie"), 0.0);
        assert_eq!(slayer_level(5.0, "zombie"), 1.0);
        assert_eq!(slayer_level(15.0, "spider"), 2.0);
        assert_eq!(slayer_level(200.0, "spider"), 3.0);
        assert_eq!(slayer_level(1_000.0, "zombie"), 4.0);
        assert_eq!(slayer_level(1_000_000.0, "zombie"), 9.0); // required anchor
        assert_eq!(slayer_level(10.0, "zombie"), 1.5); // interpolation 5 -> 15
        assert_eq!(slayer_level(10.0, "ZoMbIE"), 1.5); // case-insensitive
    }

    #[test]
    fn slayer_level_wolf_enderman_blaze_branch() {
        assert_eq!(slayer_level(10.0, "wolf"), 1.0);
        assert_eq!(slayer_level(30.0, "enderman"), 2.0);
        assert_eq!(slayer_level(250.0, "blaze"), 3.0);
        assert_eq!(slayer_level(1_500.0, "wolf"), 4.0);
        assert_eq!(slayer_level(5_000.0, "blaze"), 5.0);
        assert_eq!(slayer_level(1_000_000.0, "enderman"), 9.0);
        assert_eq!(slayer_level(20.0, "wolf"), 1.5); // interpolation 10 -> 30
        // Different ladder from zombie: 10 XP is level 1, not > 1.
        assert_eq!(slayer_level(10.0, "zombie"), 1.5);
    }

    #[test]
    fn slayer_level_vampire_branch() {
        assert_eq!(SLAYER_XP_VAMPIRE.len(), 5);
        assert_eq!(slayer_level(20.0, "vampire"), 1.0);
        assert_eq!(slayer_level(75.0, "vampire"), 2.0);
        assert_eq!(slayer_level(240.0, "vampire"), 3.0);
        assert_eq!(slayer_level(840.0, "vampire"), 4.0);
        assert_eq!(slayer_level(2_400.0, "vampire"), 5.0);
        assert!((slayer_level(1_000.0, "vampire") - (4.0 + 160.0 / 1_560.0)).abs() < 1e-12);
        assert_eq!(slayer_level(10.0, "VAMPIRE"), 0.5);
    }

    #[test]
    fn slayer_level_caps_and_boundaries() {
        // XP beyond the last threshold is capped (no extrapolation).
        assert_eq!(slayer_level(f64::MAX, "enderman"), 9.0);
        assert_eq!(slayer_level(f64::MAX, "vampire"), 5.0);
        assert_eq!(slayer_level(80_000_000.0, "zombie"), 9.0);
        assert_eq!(slayer_level(-1.0, "zombie"), 0.0);
        assert_eq!(slayer_level(f64::NAN, "vampire"), 0.0);
        assert_eq!(slayer_level(f64::INFINITY, "blaze"), 0.0);
        // Unknown bosses default to the zombie/spider ladder.
        assert_eq!(slayer_level(1_000_000.0, "unknown_boss"), 9.0);
    }

    #[test]
    fn catacombs_level_matches_neu_table() {
        for (i, &threshold) in CATACOMBS_XP_TABLE.iter().take(CATACOMBS_MAX).enumerate() {
            assert_eq!(catacombs_level(threshold), (i + 1) as f64);
        }
        // First 20 levels, cumulative.
        let first_20 = [
            50, 125, 235, 395, 625, 955, 1_425, 2_095, 3_045, 4_385, 6_275, 8_940, 12_700,
            17_960, 25_340, 35_640, 50_040, 70_040, 97_640, 135_640,
        ];
        for (i, &xp) in first_20.iter().enumerate() {
            assert_eq!(CATACOMBS_XP_TABLE[i], xp as f64);
            assert_eq!(catacombs_level(xp as f64), (i + 1) as f64);
        }
        assert_eq!(catacombs_level(135_640.0), 20.0); // required anchor
        assert_eq!(CATACOMBS_XP_TABLE[38], 39_559_640.0); // anchor corresponds to L39 in NEU
        assert_eq!(CATACOMBS_XP_TABLE[39], 51_559_640.0); // L40
        assert_eq!(CATACOMBS_XP_TABLE[48], 453_559_640.0); // L49
        assert_eq!(CATACOMBS_XP_TABLE[49], 569_809_640.0); // L50
        assert_eq!(CATACOMBS_XP_TABLE[50], 769_809_640.0); // L51 (+200M)
        assert_eq!(CATACOMBS_XP_TABLE[59], 2_569_809_640.0); // L60
    }

    #[test]
    fn catacombs_level_interpolation_and_boundaries() {
        assert_eq!(catacombs_level(0.0), 0.0);
        assert_eq!(catacombs_level(25.0), 0.5);
        assert_eq!(catacombs_level(-10.0), 0.0);
        assert_eq!(catacombs_level(f64::NAN), 0.0);
        assert_eq!(catacombs_level(f64::MAX), 60.0);
        // 100 XP lies halfway between L1 (50) and L2 (125).
        assert_eq!(catacombs_level(87.5), 1.5);
        // 100,000 XP lies between L18 (70,040) and L19 (97,640) -> L19.x
        assert!(catacombs_level(100_000.0) > 19.0 && catacombs_level(100_000.0) < 20.0);
    }

    #[test]
    fn class_level_uses_catacombs_curve_capped_at_50() {
        assert_eq!(class_level(0.0), 0.0);
        assert_eq!(class_level(50.0), 1.0);
        assert_eq!(class_level(395.0), 4.0);
        assert_eq!(class_level(135_640.0), 20.0);
        assert_eq!(class_level(569_809_640.0), 50.0);
        assert_eq!(class_level(f64::MAX), 50.0);
        assert_eq!(class_level(-10.0), 0.0);
        assert_eq!(class_level(675.0), 5.0 + 50.0 / 330.0);
        assert!(class_level(1e7) <= 50.0);
    }

    #[test]
    fn pet_level_boundaries() {
        assert_eq!(pet_level(0.0, "LEGENDARY"), 1.0);
        assert_eq!(pet_level(-10.0, "EPIC"), 1.0);
        assert_eq!(pet_level(50.0, "LEGENDARY"), 1.5);
        assert_eq!(pet_level(100.0, "LEGENDARY"), 2.0);
        assert_eq!(pet_level(300.0, "LEGENDARY"), 3.0);
        assert_eq!(pet_level(19_000.0, "LEGENDARY"), 20.0);
        assert_eq!(pet_level(50.0 * 100.0 * 99.0, "LEGENDARY"), 100.0);
        assert_eq!(pet_level(50.0 * 60.0 * 59.0, "COMMON"), 60.0);
        assert_eq!(pet_level(f64::MAX, "RARE"), 80.0);
        assert_eq!(pet_level(f64::MAX, "UNCOMMON"), 70.0);
        assert_eq!(pet_level(f64::MAX, "EPIC"), 90.0);
        assert_eq!(pet_level(1_000.0, "UNKNOWN_TIER"), 5.0);
    }
}
