//! Human-friendly formatting helpers (pure Rust, wasm-compatible).

/// Current wall-clock time in milliseconds since Unix epoch.
/// On wasm32 there is no `SystemTime::now()` backing clock; return 0 so callers
/// fall back to treating small `ms` arguments as elapsed durations.
#[cfg(not(target_arch = "wasm32"))]
fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn now_ms() -> i64 {
    0
}

/// Abbreviate a number with `K / M / B / T` suffixes, keeping 1-2 decimals.
///
/// e.g. `1234 -> "1.23K"`, `4560000 -> "4.56M"`, `-7890000000 -> "-7.89B"`.
/// Absolute values below 1000 render as an integer or a single decimal.
pub fn compact(n: f64) -> String {
    if n.is_nan() {
        return "NaN".to_string();
    }
    if n.is_infinite() {
        return if n.is_sign_negative() {
            "-Infinity".to_string()
        } else {
            "Infinity".to_string()
        };
    }
    if n == 0.0 {
        return "0".to_string();
    }

    let sign = if n < 0.0 { "-" } else { "" };
    let mut value = n.abs();
    const UNITS: &[&str] = &["", "K", "M", "B", "T", "Qa", "Qi", "Sx"];
    let mut unit = 0;

    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    // Handle rounding up into the next unit (e.g. 999.96 -> 1.0K, 999999.9 -> 1.0M).
    let decimals = if unit == 0 { 10.0 } else { 100.0 };
    let threshold = 1000.0 * decimals;
    if unit + 1 < UNITS.len() && (value * decimals).round() >= threshold {
        value /= 1000.0;
        unit += 1;
    }

    if unit == 0 {
        // Below 1000: integer when whole, otherwise one decimal.
        let s = format!("{:.1}", value);
        let s = s.strip_suffix(".0").unwrap_or(&s);
        format!("{}{}", sign, s)
    } else {
        let mut s = format!("{:.2}", value);
        // Keep at least one decimal, trim only a second trailing zero.
        if s.ends_with('0') {
            s.pop();
        }
        format!("{}{}{}", sign, s, UNITS[unit])
    }
}

/// Format an integer with thousands separators, e.g. `1234567 -> "1,234,567"`.
pub fn integer(n: f64) -> String {
    if n.is_nan() {
        return "NaN".to_string();
    }
    if n.is_infinite() {
        return if n.is_sign_negative() {
            "-Infinity".to_string()
        } else {
            "Infinity".to_string()
        };
    }

    let sign = if n < 0.0 { "-" } else { "" };
    let digits = format!("{:.0}", n.abs());
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{}{}", sign, out)
}

/// Relative time from a past Unix timestamp in milliseconds.
///
/// Also accepts a raw elapsed millisecond duration when `ms` is smaller than
/// `1_000_000_000_000` (i.e. earlier than year 2001 in epoch ms), which makes
/// the helper convenient for both `lastLogin` timestamps and plain durations.
pub fn duration_ms(ms: i64) -> String {
    let elapsed = if ms < 1_000_000_000_000 {
        ms
    } else {
        now_ms().saturating_sub(ms)
    };
    if elapsed < 60_000 {
        return "刚刚".to_string();
    }

    let total_minutes = elapsed / 60_000;
    let days = total_minutes / (24 * 60);
    let hours = (total_minutes / 60) % 24;
    let minutes = total_minutes % 60;

    if days > 0 {
        if hours > 0 {
            format!("{} 天 {} 小时", days, hours)
        } else {
            format!("{} 天", days)
        }
    } else {
        let hours = total_minutes / 60;
        if hours == 0 {
            format!("{} 分", minutes)
        } else if minutes > 0 {
            format!("{} 小时 {} 分", hours, minutes)
        } else {
            format!("{} 小时", hours)
        }
    }
}

/// Convert Hypixel `timePlaying` (seconds) into a formatted hour count.
pub fn playtime_hours(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "0 小时".to_string();
    }
    format!("{} 小时", integer((seconds / 3600.0).round()))
}

/// Strip Minecraft `§` colour / formatting codes and control characters.
pub fn clean_minecraft(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_control() {
            continue;
        }
        if c == '§' || c == '\u{00A7}' {
            match chars.peek() {
                Some(next) if next.is_ascii_hexdigit() || matches!(next.to_ascii_lowercase(), 'k' | 'l' | 'm' | 'n' | 'o' | 'r') => {
                    chars.next(); // consume the formatting code
                }
                _ => out.push(c),
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Turn an enum-like key into a friendly title-cased display name.
///
/// e.g. `SKILL_FARMING -> "Farming"`, `catacombs -> "Catacombs"`, `blaze -> "Blaze"`.
pub fn title_case(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() {
        return String::new();
    }
    let upper = s.to_ascii_uppercase();
    // Common Hypixel key prefixes that carry no display meaning.
    let stripped = upper
        .strip_prefix("SKILL_")
        .or_else(|| upper.strip_prefix("SLAYER_"))
        .unwrap_or(&upper);

    let mut out = String::new();
    let mut start_of_word = true;
    for ch in stripped.chars() {
        if ch == '_' || ch == '-' || ch == ' ' || ch == '/' {
            start_of_word = true;
            continue;
        }
        if start_of_word {
            out.extend(ch.to_uppercase());
            start_of_word = false;
        } else {
            out.extend(ch.to_lowercase());
        }
    }
    out
}

/// Percentage of `part` in `total` (0.0 when total is non-positive / non-finite).
pub fn percent(part: f64, total: f64) -> f64 {
    if !total.is_finite() || total <= 0.0 || !part.is_finite() {
        return 0.0;
    }
    (part / total) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_values() {
        assert_eq!(compact(0.0), "0");
        assert_eq!(compact(42.0), "42");
        assert_eq!(compact(12.36), "12.4");
        assert_eq!(compact(999.0), "999");
        assert_eq!(compact(1234.0), "1.23K");
        assert_eq!(compact(4560000.0), "4.56M");
        assert_eq!(compact(7890000000.0), "7.89B");
        assert_eq!(compact(1230000000000.0), "1.23T");
        assert_eq!(compact(1000.0), "1.0K");
        assert_eq!(compact(1200.0), "1.2K");
        assert_eq!(compact(-1234.0), "-1.23K");
        assert_eq!(compact(-42.0), "-42");
        assert_eq!(compact(999999.9), "1.0M");
        assert_eq!(compact(f64::NAN), "NaN");
        assert_eq!(compact(f64::INFINITY), "Infinity");
        assert_eq!(compact(f64::NEG_INFINITY), "-Infinity");
    }

    #[test]
    fn integer_values() {
        assert_eq!(integer(0.0), "0");
        assert_eq!(integer(999.0), "999");
        assert_eq!(integer(1234.0), "1,234");
        assert_eq!(integer(1_234_567.0), "1,234,567");
        assert_eq!(integer(-98765.4), "-98,765");
        assert_eq!(integer(f64::NAN), "NaN");
        assert_eq!(integer(f64::INFINITY), "Infinity");
    }

    #[test]
    fn duration_values() {
        let day = 86_400_000;
        let hour = 3_600_000;
        let minute = 60_000;
        assert_eq!(duration_ms(5_000), "刚刚");
        assert_eq!(duration_ms(45 * minute), "45 分");
        assert_eq!(duration_ms(2 * hour + 15 * minute), "2 小时 15 分");
        assert_eq!(duration_ms(3 * day + 4 * hour), "3 天 4 小时");
        assert_eq!(duration_ms(3 * day), "3 天");
        // Past epoch timestamp (year 2020-01-01) must not panic.
        assert!(!duration_ms(1_577_836_800_000).is_empty());
    }

    #[test]
    fn playtime_values() {
        assert_eq!(playtime_hours(0.0), "0 小时");
        assert_eq!(playtime_hours(3600.0), "1 小时");
        assert_eq!(playtime_hours(4_442_400.0), "1,234 小时");
        assert_eq!(playtime_hours(f64::NAN), "0 小时");
    }

    #[test]
    fn clean_minecraft_codes() {
        assert_eq!(clean_minecraft("§6§lHyperion §r§7Sword"), "Hyperion Sword");
        assert_eq!(clean_minecraft("§a§o§kSecret§m§n"), "Secret");
        assert_eq!(clean_minecraft("plain\ntext\r\t\x00"), "plaintext");
        assert_eq!(clean_minecraft("§"), "§");
        assert_eq!(clean_minecraft("§zkept"), "§zkept");
    }

    #[test]
    fn title_case_values() {
        assert_eq!(title_case("SKILL_FARMING"), "Farming");
        assert_eq!(title_case("catacombs"), "Catacombs");
        assert_eq!(title_case("blaze"), "Blaze");
        assert_eq!(title_case("SLAYER_ENDERMAN"), "Enderman");
        assert_eq!(title_case(""), "");
    }

    #[test]
    fn percent_values() {
        assert_eq!(percent(25.0, 100.0), 25.0);
        assert!((percent(1.0, 3.0) - 33.333_333_333_333_33).abs() < 1e-9);
        assert_eq!(percent(1.0, 0.0), 0.0);
        assert_eq!(percent(-1.0, 10.0), -10.0);
    }
}
