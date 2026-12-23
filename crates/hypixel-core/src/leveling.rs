//! Hypixel Network / SkyBlock leveling curves (pure Rust).
//!
//! All functions accept an XP value and return a level with fractional progress.

const DEFAULT_SKILL_MAX: usize = 60;
const DEFAULT_CLASS_MAX: usize = 50;
const CATACOMBS_MAX: usize = 60;

/// Standard Slayer cumulative XP thresholds, index = level (level 0 -> 0 XP,
/// level 1 -> 5 XP, ..., level 16 -> 80,000,000 XP).
/// Vampire uses the same table here (per spec; in-game Vampire has its own
/// shorter ladder, but no separate thresholds are supplied by the public API).
pub const SLAYER_XP: &[f64] = &[
    0.0,
    5.0,
    15.0,
    200.0,
    1_500.0,
    15_000.0,
    100_000.0,
    400_000.0,
    1_000_000.0,
    2_000_000.0,
    3_500_000.0,
    6_500_000.0,
    12_000_000.0,
    20_000_000.0,
    35_000_000.0,
    55_000_000.0,
    80_000_000.0,
];

/// Hypixel Catacombs cumulative XP thresholds for levels 1..=50 (exact values
/// from the community XP table). Levels above 50 are extrapolated linearly
/// using the last level's delta, as documented in [`catacombs_level`].
const CATACOMBS_XP_50: &[f64] = &[
    50.0,
    175.0,
    375.0,
    675.0,
    1_175.0,
    1_975.0,
    3_275.0,
    5_325.0,
    8_545.0,
    13_645.0,
    21_745.0,
    34_545.0,
    55_295.0,
    88_895.0,
    142_895.0,
    229_895.0,
    369_895.0,
    594_895.0,
    956_895.0,
    1_538_895.0,
    2_474_895.0,
    3_980_895.0,
    6_404_895.0,
    10_296_895.0,
    16_560_895.0,
    26_628_895.0,
    42_810_895.0,
    68_847_895.0,
    110_690_895.0,
    177_950_895.0,
    286_050_895.0,
    459_620_895.0,
    738_390_895.0,
    1_186_630_895.0,
    1_907_230_895.0,
    3_065_030_895.0,
    4_925_430_895.0,
    7_918_230_895.0,
    12_726_830_895.0,
    20_452_830_895.0,
    32_870_830_895.0,
    52_822_830_895.0,
    84_888_830_895.0,
    136_393_830_895.0,
    219_113_830_895.0,
    352_023_830_895.0,
    565_593_830_895.0,
    908_883_830_895.0,
    1_460_143_830_895.0,
    2_345_323_830_895.0,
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

/// Return the cumulative XP needed to reach `level` on the built-in skill curve.
///
/// Level 1 = 50, level 2 = 175, level 3 = 375, level 4 = 675, continuing with
/// `50 * L * (L - 1) + 75` through level 60, then `+100_000` per extra level.
fn skill_threshold(level: usize) -> f64 {
    if level <= 1 {
        return 50.0;
    }
    let base = 50.0 * level as f64 * (level as f64 - 1.0) + 75.0;
    if level <= DEFAULT_SKILL_MAX {
        base
    } else {
        base + 100_000.0 * (level - DEFAULT_SKILL_MAX) as f64
    }
}

fn builtin_skill_curve(max_level: usize) -> Vec<f64> {
    (1..=max_level).map(skill_threshold).collect()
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
/// Community quadratic formula: `level = (sqrt(8 * exp / 100 + 25) - 5) / 2 + 1`,
/// rounded to two decimals. Zero XP yields level 1.
pub fn network_level(exp: f64) -> f64 {
    if !exp.is_finite() || exp <= 0.0 {
        return 1.0;
    }
    // Use `0.08 * exp` rather than `8.0 * exp / 100.0` to avoid overflow on huge exp.
    let level = ((0.08 * exp + 25.0).sqrt() - 5.0) / 2.0 + 1.0;
    (level * 100.0).round() / 100.0
}

/// Skill level with a configurable maximum level.
///
/// If `curve` is `None`, the built-in Hypixel skill curve is used.
/// If `curve` is `Some`, it must be cumulative XP thresholds in ascending order
/// (e.g. `totalExpRequired` from `/v2/resources/skyblock/skills`); the effective
/// maximum is `min(max_level, curve.len())`.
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

/// Slayer level from boss XP and boss name.
///
/// Uses [`SLAYER_XP`] for all bosses; `vampire` uses the same table here.
pub fn slayer_level(xp: f64, _boss: &str) -> f64 {
    let max = (SLAYER_XP.len() - 1) as f64;
    level_from_thresholds(xp, &SLAYER_XP[1..], max)
}

/// Catacombs level from `dungeon_types.catacombs.experience`.
///
/// Exact community XP table through level 50; levels 51..=60 use linear
/// extrapolation with the level 49 -> 50 delta (885,180,000,000 XP/level),
/// as requested. Returns fractional progress between levels.
pub fn catacombs_level(xp: f64) -> f64 {
    let last_delta = CATACOMBS_XP_50[49] - CATACOMBS_XP_50[48];
    let mut thresholds: Vec<f64> = CATACOMBS_XP_50.to_vec();
    for _ in (CATACOMBS_XP_50.len() + 1)..=CATACOMBS_MAX {
        thresholds.push(thresholds[thresholds.len() - 1] + last_delta);
    }
    level_from_thresholds(xp, &thresholds, CATACOMBS_MAX as f64)
}

/// Dungeon class level (Healer / Mage / Berserker / Archer / Tank), capped at 50.
pub fn class_level(xp: f64) -> f64 {
    skill_level_with_max(xp, None, DEFAULT_CLASS_MAX)
}

/// Pet level from pet XP and tier (`LEGENDARY` 100, `EPIC` 90, `RARE` 80,
/// `UNCOMMON` 70, `COMMON` 60; unknown tiers default to 100).
///
/// Uses the standard Hypixel pet XP progression: 0 XP at level 1,
/// `100` XP for level 2, `300` for level 3, ..., `50 * L * (L - 1)` throughout,
/// with the first 20 values tabulated explicitly. Returns an integer level plus
/// fractional progress toward the next level, capped at the tier maximum.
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
        // 10,000 XP: (sqrt(825) - 5)/2 + 1 = 12.8614... -> 12.86
        assert_eq!(network_level(10_000.0), 12.86);
        // 1,000,000 XP: (sqrt(80025) - 5)/2 + 1 = 139.9439... -> 139.94
        assert_eq!(network_level(1_000_000.0), 139.94);
        assert!(network_level(f64::MAX).is_finite());
    }

    #[test]
    fn skill_level_exact_and_boundaries() {
        assert_eq!(skill_level(0.0, None), 0.0);
        assert_eq!(skill_level(25.0, None), 0.5);
        assert_eq!(skill_level(50.0, None), 1.0);
        assert_eq!(skill_level(175.0, None), 2.0);
        assert_eq!(skill_level(375.0, None), 3.0);
        assert_eq!(skill_level(675.0, None), 4.0);
        assert_eq!(skill_level(-5.0, None), 0.0);
        assert_eq!(skill_level(f64::NAN, None), 0.0);
        assert_eq!(skill_level(f64::MAX, None), 60.0);
        // Midpoint between level 1 (50) and level 2 (175) is 112.5 XP -> 1.5
        assert_eq!(skill_level(112.5, None), 1.5);
    }

    #[test]
    fn skill_level_with_custom_curve() {
        let curve = [50.0, 150.0, 300.0];
        assert_eq!(skill_level(0.0, Some(&curve)), 0.0);
        assert_eq!(skill_level(50.0, Some(&curve)), 1.0);
        assert_eq!(skill_level(100.0, Some(&curve)), 1.5);
        assert_eq!(skill_level(300.0, Some(&curve)), 3.0);
        assert_eq!(skill_level(1e12, Some(&curve)), 3.0);
        // max_level override allows levels beyond 60 on the built-in curve
        assert!(skill_level_with_max(1e9, None, 70) > 60.0);
        assert_eq!(skill_level_with_max(f64::MAX, None, 70), 70.0);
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
    }

    #[test]
    fn slayer_level_boundaries() {
        assert_eq!(slayer_level(0.0, "zombie"), 0.0);
        assert_eq!(slayer_level(5.0, "zombie"), 1.0);
        assert_eq!(slayer_level(15.0, "spider"), 2.0);
        assert_eq!(slayer_level(200.0, "wolf"), 3.0);
        assert_eq!(slayer_level(1_000_000.0, "blaze"), 8.0);
        assert_eq!(slayer_level(2_000_000.0, "blaze"), 9.0);
        assert_eq!(slayer_level(80_000_000.0, "vampire"), 16.0);
        assert_eq!(slayer_level(f64::MAX, "enderman"), 16.0);
        assert_eq!(slayer_level(10.0, "zombie"), 1.5);
        assert_eq!(slayer_level(-1.0, "zombie"), 0.0);
    }

    #[test]
    fn catacombs_level_boundaries() {
        assert_eq!(catacombs_level(0.0), 0.0);
        assert_eq!(catacombs_level(25.0), 0.5);
        assert_eq!(catacombs_level(50.0), 1.0);
        assert_eq!(catacombs_level(175.0), 2.0);
        assert_eq!(catacombs_level(375.0), 3.0);
        assert_eq!(catacombs_level(675.0), 4.0);
        assert_eq!(catacombs_level(1_175.0), 5.0);
        assert_eq!(catacombs_level(1_975.0), 6.0);
        assert_eq!(catacombs_level(3_275.0), 7.0);
        assert_eq!(catacombs_level(5_325.0), 8.0);
        assert_eq!(catacombs_level(8_545.0), 9.0);
        assert_eq!(catacombs_level(13_645.0), 10.0);
        assert_eq!(catacombs_level(21_745.0), 11.0);
        assert_eq!(catacombs_level(1_538_895.0), 20.0);
        assert_eq!(catacombs_level(20_452_830_895.0), 40.0);
        assert_eq!(catacombs_level(2_345_323_830_895.0), 50.0);
        assert_eq!(catacombs_level(3_230_503_830_895.0), 51.0);
        assert_eq!(catacombs_level(f64::MAX), 60.0);
        assert_eq!(catacombs_level(-10.0), 0.0);
    }

    #[test]
    fn class_level_boundaries() {
        assert_eq!(class_level(0.0), 0.0);
        assert_eq!(class_level(50.0), 1.0);
        assert_eq!(class_level(675.0), 4.0);
        assert_eq!(class_level(f64::MAX), 50.0);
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
