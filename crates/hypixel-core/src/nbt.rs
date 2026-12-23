//! Minimal, self-contained NBT decoder for Hypixel SkyBlock inventory containers.
//!
//! Hypixel stores `inv_contents`, `inv_armor`, `ender_chest_contents`, etc. as
//! `{"type": 0, "data": "<base64(gzip(NBT))>"}`, whose root compound has an `i`
//! list of item compounds. This module decodes the common NBT tag types without
//! any external NBT crate.

use crate::format::clean_minecraft;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use base64::Engine;
use flate2::read::{GzDecoder, ZlibDecoder};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;

const MAX_DEPTH: usize = 64;
const MAX_LIST_LEN: i32 = 100_000;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ItemStack {
    /// Minecraft item id (e.g. `minecraft:diamond_sword`, or numeric id as string).
    pub id: String,
    pub count: u8,
    /// `display.Name` with `§` codes stripped.
    pub display_name: Option<String>,
    /// `display.Lore` lines with `§` codes stripped.
    pub lore: Vec<String>,
    /// `(enchantment id, level)` from `ench`.
    pub enchantments: Vec<(String, i32)>,
    /// Canonical uppercase rarity inferred from lore / colour codes.
    pub rarity: Option<String>,
    /// SkyBlock item id from `ExtraAttributes.id`, when present.
    pub tag: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum NbtValue {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List(Vec<NbtValue>),
    Compound(BTreeMap<String, NbtValue>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl NbtValue {
    fn as_compound(&self) -> Option<&BTreeMap<String, NbtValue>> {
        match self {
            NbtValue::Compound(m) => Some(m),
            _ => None,
        }
    }

    fn as_list(&self) -> Option<&[NbtValue]> {
        match self {
            NbtValue::List(l) => Some(l),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            NbtValue::String(s) => Some(s),
            _ => None,
        }
    }

    fn as_i32(&self) -> Option<i32> {
        match self {
            NbtValue::Byte(v) => Some(*v as i32),
            NbtValue::Short(v) => Some(*v as i32),
            NbtValue::Int(v) => Some(*v),
            NbtValue::Long(v) => Some(*v as i32),
            _ => None,
        }
    }

    fn as_string_lossy(&self) -> Option<String> {
        match self {
            NbtValue::String(s) => Some(s.clone()),
            NbtValue::Byte(v) => Some(v.to_string()),
            NbtValue::Short(v) => Some(v.to_string()),
            NbtValue::Int(v) => Some(v.to_string()),
            NbtValue::Long(v) => Some(v.to_string()),
            _ => None,
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.pos.checked_add(n).ok_or("NBT offset overflow")?;
        if end > self.data.len() {
            return Err("unexpected end of NBT data".into());
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn i8(&mut self) -> Result<i8, String> {
        Ok(self.u8()? as i8)
    }

    fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn i16(&mut self) -> Result<i16, String> {
        let b = self.take(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    fn i32(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i64(&mut self) -> Result<i64, String> {
        let b = self.take(8)?;
        Ok(i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.i32()? as u32))
    }

    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(self.i64()? as u64))
    }

    fn string(&mut self) -> Result<String, String> {
        let len = self.u16()? as usize;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).map_err(|e| format!("invalid UTF-8 in NBT string: {}", e))
    }

    fn payload(&mut self, tag: u8, depth: usize) -> Result<NbtValue, String> {
        if depth > MAX_DEPTH {
            return Err("NBT nesting too deep".into());
        }
        Ok(match tag {
            0x00 => NbtValue::End,
            0x01 => NbtValue::Byte(self.i8()?),
            0x02 => NbtValue::Short(self.i16()?),
            0x03 => NbtValue::Int(self.i32()?),
            0x04 => NbtValue::Long(self.i64()?),
            0x05 => NbtValue::Float(self.f32()?),
            0x06 => NbtValue::Double(self.f64()?),
            0x07 => {
                let len = self.i32()?;
                if len < 0 || len > MAX_LIST_LEN {
                    return Err("invalid NBT byte array length".into());
                }
                let bytes = self.take(len as usize)?;
                NbtValue::ByteArray(bytes.iter().map(|b| *b as i8).collect())
            }
            0x08 => NbtValue::String(self.string()?),
            0x09 => {
                let item_type = self.u8()?;
                let len = self.i32()?;
                if len < 0 || len > MAX_LIST_LEN {
                    return Err("invalid NBT list length".into());
                }
                if item_type == 0x00 || len == 0 {
                    NbtValue::List(Vec::new())
                } else {
                    let mut items = Vec::with_capacity(len as usize);
                    for _ in 0..len {
                        items.push(self.payload(item_type, depth + 1)?);
                    }
                    NbtValue::List(items)
                }
            }
            0x0a => self.compound(depth + 1)?,
            0x0b => {
                let len = self.i32()?;
                if len < 0 || len > MAX_LIST_LEN {
                    return Err("invalid NBT int array length".into());
                }
                let mut items = Vec::with_capacity(len as usize);
                for _ in 0..len {
                    items.push(self.i32()?);
                }
                NbtValue::IntArray(items)
            }
            0x0c => {
                let len = self.i32()?;
                if len < 0 || len > MAX_LIST_LEN {
                    return Err("invalid NBT long array length".into());
                }
                let mut items = Vec::with_capacity(len as usize);
                for _ in 0..len {
                    items.push(self.i64()?);
                }
                NbtValue::LongArray(items)
            }
            _ => return Err(format!("unknown NBT tag type 0x{:02x}", tag)),
        })
    }

    fn compound(&mut self, depth: usize) -> Result<NbtValue, String> {
        if depth > MAX_DEPTH {
            return Err("NBT nesting too deep".into());
        }
        let mut map = BTreeMap::new();
        loop {
            let tag = self.u8()?;
            if tag == 0x00 {
                break;
            }
            let name = self.string()?;
            let value = self.payload(tag, depth)?;
            map.insert(name, value);
        }
        Ok(NbtValue::Compound(map))
    }
}

fn parse_root(data: &[u8]) -> Result<NbtValue, String> {
    let mut reader = Reader::new(data);
    let tag = reader.u8()?;
    let _name = reader.string()?;
    reader.payload(tag, 0)
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    STANDARD
        .decode(s.trim())
        .or_else(|_| STANDARD_NO_PAD.decode(s.trim()))
        .ok()
}

/// Decompress gzip (Hypixel's usual format) or zlib, falling back to raw NBT.
fn decompress(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        if GzDecoder::new(bytes).read_to_end(&mut out).is_ok() {
            return out;
        }
        out.clear();
    }
    if bytes.len() >= 2 && bytes[0] & 0x0f == 0x08 {
        if ZlibDecoder::new(bytes).read_to_end(&mut out).is_ok() {
            return out;
        }
        out.clear();
    }
    bytes.to_vec()
}

const RARITIES: &[&str] = &[
    "VERY_SPECIAL",
    "SPECIAL",
    "DIVINE",
    "SUPERB",
    "MYTHIC",
    "LEGENDARY",
    "EPIC",
    "RARE",
    "UNCOMMON",
    "COMMON",
];

fn token_matches_rarity(line: &str, rarity: &str) -> bool {
    let upper = line.to_ascii_uppercase();
    let tokens: Vec<&str> = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let parts: Vec<&str> = rarity.split('_').collect();
    tokens.windows(parts.len()).any(|w| w == parts.as_slice())
}

fn rarity_from_color(line: &str) -> Option<&'static str> {
    // First § colour code in a line (Hypixel rarity colour convention).
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '§' {
            if let Some(&code) = chars.peek() {
                return Some(match code.to_ascii_lowercase() {
                    'a' => "UNCOMMON",
                    '9' => "RARE",
                    '5' => "EPIC",
                    '6' => "LEGENDARY",
                    'd' => "MYTHIC",
                    'b' => "DIVINE",
                    'c' => "SPECIAL",
                    'f' | '7' => "COMMON",
                    _ => "",
                })
                .filter(|s| !s.is_empty());
            }
        }
    }
    None
}

fn extract_rarity(lore: &[&str], name: &str, extra: Option<&BTreeMap<String, NbtValue>>) -> Option<String> {
    if let Some(r) = extra.and_then(|e| e.get("rarity")).and_then(NbtValue::as_str) {
        let r = r.to_ascii_uppercase().replace(' ', "_");
        if RARITIES.contains(&r.as_str()) {
            return Some(r);
        }
    }
    // Rarity is usually on the last line of the lore (e.g. "§5§oLEGENDARY SWORD").
    for line in lore.iter().rev() {
        let clean = clean_minecraft(line);
        for rarity in RARITIES {
            if token_matches_rarity(&clean, rarity) {
                return Some((*rarity).to_string());
            }
        }
    }
    for line in lore.iter().rev() {
        if let Some(r) = rarity_from_color(line) {
            return Some(r.to_string());
        }
    }
    let clean_name = clean_minecraft(name);
    for rarity in RARITIES {
        if token_matches_rarity(&clean_name, rarity) {
            return Some((*rarity).to_string());
        }
    }
    None
}

fn parse_slot(compound: &BTreeMap<String, NbtValue>) -> Option<ItemStack> {
    let id = compound.get("id").and_then(NbtValue::as_string_lossy).unwrap_or_default();
    if id.trim().is_empty() {
        return None;
    }
    let count = compound
        .get("Count")
        .and_then(NbtValue::as_i32)
        .unwrap_or(1);
    if count <= 0 {
        return None;
    }

    let tag_compound = compound.get("tag").and_then(NbtValue::as_compound);
    let display = tag_compound
        .and_then(|t| t.get("display"))
        .and_then(NbtValue::as_compound);
    let raw_name = display
        .and_then(|d| d.get("Name"))
        .and_then(NbtValue::as_str)
        .unwrap_or("");
    let raw_lore: Vec<&str> = display
        .and_then(|d| d.get("Lore"))
        .and_then(NbtValue::as_list)
        .map(|list| list.iter().filter_map(NbtValue::as_str).collect())
        .unwrap_or_default();

    let enchantments = tag_compound
        .and_then(|t| t.get("ench"))
        .and_then(NbtValue::as_list)
        .map(|list| {
            list.iter()
                .filter_map(NbtValue::as_compound)
                .filter_map(|e| {
                    let eid = e.get("id").and_then(NbtValue::as_string_lossy)?;
                    let lvl = e.get("lvl").and_then(NbtValue::as_i32).unwrap_or(0);
                    Some((eid, lvl))
                })
                .collect()
        })
        .unwrap_or_default();

    let extra = tag_compound
        .and_then(|t| t.get("ExtraAttributes"))
        .and_then(NbtValue::as_compound);
    let item_tag = extra
        .and_then(|e| e.get("id"))
        .and_then(NbtValue::as_str)
        .map(str::to_string);
    let rarity = extract_rarity(&raw_lore, raw_name, extra);

    Some(ItemStack {
        id,
        count: count.min(u8::MAX as i32) as u8,
        display_name: if raw_name.is_empty() {
            None
        } else {
            Some(clean_minecraft(raw_name))
        },
        lore: raw_lore.iter().map(|l| clean_minecraft(l)).collect(),
        enchantments,
        rarity,
        tag: item_tag,
    })
}

/// Decode a Hypixel NBT inventory container into slot-indexed items.
///
/// Empty slots (missing/empty `id` or `Count <= 0`) become `None` while keeping
/// their position in the returned vector. Returns `None` if the input is not a
/// usable NBT container.
///
/// Also accepts nested maps of containers (e.g. `backpack_contents`), returning
/// the concatenation of all sub-containers' slot lists.
pub fn decode_nbt_container(value: &Value) -> Option<Vec<Option<ItemStack>>> {
    let data = value
        .as_str()
        .or_else(|| value.get("data").and_then(Value::as_str))?;
    let raw = base64_decode(data)?;
    let bytes = decompress(&raw);
    let root = parse_root(&bytes).ok()?;
    let compound = root.as_compound()?;
    let items = compound.get("i")?.as_list()?;
    Some(
        items
            .iter()
            .map(|entry| entry.as_compound().and_then(parse_slot))
            .collect(),
    )
}

/// Alias for [`decode_nbt_container`].
pub fn decode_inventory_slot(container: &Value) -> Option<Vec<Option<ItemStack>>> {
    decode_nbt_container(container)
}

/// Decode either a single NBT container or a map of named NBT containers.
pub(crate) fn decode_container_or_map(value: &Value) -> Vec<Option<ItemStack>> {
    if value.get("data").is_some() {
        return decode_nbt_container(value).unwrap_or_default();
    }
    if let Some(map) = value.as_object() {
        let mut out = Vec::new();
        for v in map.values() {
            if let Some(slots) = decode_nbt_container(v) {
                out.extend(slots);
            }
        }
        return out;
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD as B64;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    fn tag_field(tag: u8, name: &str, body: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(body);
        out
    }

    fn tag_string(name: &str, value: &str) -> Vec<u8> {
        let mut out = vec![0x08];
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&(value.len() as u16).to_be_bytes());
        out.extend_from_slice(value.as_bytes());
        out
    }

    fn tag_short(name: &str, value: i16) -> Vec<u8> {
        let mut out = vec![0x02];
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&value.to_be_bytes());
        out
    }

    fn tag_byte(name: &str, value: i8) -> Vec<u8> {
        let mut out = vec![0x01];
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.push(value as u8);
        out
    }

    fn tag_int(name: &str, value: i32) -> Vec<u8> {
        let mut out = vec![0x03];
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&value.to_be_bytes());
        out
    }

    fn tag_list_header(name: &str, item_type: u8, len: i32) -> Vec<u8> {
        let mut out = vec![0x09];
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.push(item_type);
        out.extend_from_slice(&len.to_be_bytes());
        out
    }

    fn tag_compound(name: &str, payload: Vec<u8>) -> Vec<u8> {
        let mut out = vec![0x0a];
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend(payload);
        out.push(0x00); // TAG_End
        out
    }

    fn build_nbt() -> Vec<u8> {
        // Item 0: Hyperion with lore, enchantment, ExtraAttributes, HideFlags
        let mut display = Vec::new();
        display.extend(tag_string("Name", "§6§lHyperion §r§7✦"));
        let lines = ["§7Damage: §a+100", "", "§5§oLEGENDARY DUNGEON SWORD"];
        let mut lore = tag_list_header("Lore", 0x08, lines.len() as i32); // TAG_List of TAG_String
        for line in lines {
            lore.extend_from_slice(&(line.len() as u16).to_be_bytes());
            lore.extend_from_slice(line.as_bytes());
        }
        display.extend_from_slice(&lore);

        let mut ench = tag_list_header("ench", 0x0a, 1); // TAG_List of TAG_Compound
        let mut ench_entry = Vec::new();
        ench_entry.extend(tag_short("id", 16));
        ench_entry.extend(tag_short("lvl", 5));
        ench.extend(ench_entry);
        ench.push(0x00);

        let mut extra = Vec::new();
        extra.extend(tag_string("id", "HYPERION"));
        extra.extend(tag_string("upgrade_level", "5"));

        let mut slot0 = Vec::new();
        slot0.extend(tag_string("id", "minecraft:diamond_sword"));
        slot0.extend(tag_byte("Count", 1));
        let mut slot_tag = Vec::new();
        slot_tag.extend(tag_compound("display", display));
        slot_tag.extend_from_slice(&ench);
        slot_tag.extend(tag_compound("ExtraAttributes", extra));
        slot_tag.extend(tag_int("HideFlags", 254));
        slot0.extend(tag_compound("tag", slot_tag));

        // Slot 1: empty
        let mut slot1 = Vec::new();
        slot1.extend(tag_short("id", 0));
        slot1.extend(tag_byte("Count", 0));

        // Slot 2: 64 enchanted diamond
        let mut slot2 = Vec::new();
        slot2.extend(tag_string("id", "minecraft:diamond"));
        slot2.extend(tag_byte("Count", 64));
        let mut disp2 = Vec::new();
        disp2.extend(tag_string("Name", "§aEnchanted Diamond"));
        let mut lore2 = tag_list_header("Lore", 0x08, 1);
        let line = "§9§oRARE";
        lore2.extend_from_slice(&(line.len() as u16).to_be_bytes());
        lore2.extend_from_slice(line.as_bytes());
        disp2.extend_from_slice(&lore2);
        let mut tag2 = Vec::new();
        tag2.extend(tag_compound("display", disp2));
        tag2.extend(tag_compound("ExtraAttributes", tag_string("id", "ENCHANTED_DIAMOND")));
        slot2.extend(tag_compound("tag", tag2));

        // Root compound with "i" list of 3 compounds (each terminated by TAG_End)
        let mut list = tag_list_header("i", 0x0a, 3);
        list.extend(slot0);
        list.push(0x00);
        list.extend(slot1);
        list.push(0x00);
        list.extend(slot2);
        list.push(0x00);

        let mut root = Vec::new();
        root.push(0x0a); // TAG_Compound
        root.extend_from_slice(&0u16.to_be_bytes()); // empty root name
        root.extend_from_slice(&list);
        root.push(0x00); // TAG_End
        root
    }

    fn container_json() -> Value {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&build_nbt()).unwrap();
        let compressed = encoder.finish().unwrap();
        serde_json::json!({ "type": 0, "data": B64.encode(&compressed) })
    }

    #[test]
    fn parses_gzip_base64_container() {
        let container = container_json();
        let slots = decode_nbt_container(&container).expect("valid container");
        assert_eq!(slots.len(), 3);

        let hyperion = slots[0].as_ref().expect("first slot filled");
        assert_eq!(hyperion.id, "minecraft:diamond_sword");
        assert_eq!(hyperion.count, 1);
        assert_eq!(hyperion.display_name.as_deref(), Some("Hyperion ✦"));
        assert_eq!(hyperion.lore[0], "Damage: +100");
        assert_eq!(hyperion.lore[2], "LEGENDARY DUNGEON SWORD");
        assert_eq!(hyperion.enchantments, vec![("16".to_string(), 5)]);
        assert_eq!(hyperion.rarity.as_deref(), Some("LEGENDARY"));
        assert_eq!(hyperion.tag.as_deref(), Some("HYPERION"));

        assert!(slots[1].is_none(), "empty slot kept as None");

        let diamond = slots[2].as_ref().expect("third slot filled");
        assert_eq!(diamond.count, 64);
        assert_eq!(diamond.display_name.as_deref(), Some("Enchanted Diamond"));
        assert_eq!(diamond.rarity.as_deref(), Some("RARE"));
        assert_eq!(diamond.tag.as_deref(), Some("ENCHANTED_DIAMOND"));

        assert_eq!(decode_inventory_slot(&container), Some(slots));
    }

    #[test]
    fn handles_all_nbt_tag_types() {
        let mut compound = Vec::new();
        // Cover TAG_Byte, Short, Int, Long, Float, Double, Byte_Array,
        // String, List, Compound, Int_Array, Long_Array.
        compound.extend(tag_byte("b", -3));
        compound.extend(tag_short("s", -300));
        compound.extend(tag_int("i", 123456));
        compound.extend(tag_field(0x04, "l", &(-9_000_000_000i64).to_be_bytes()));
        compound.extend(tag_field(0x05, "f", &1.5f32.to_bits().to_be_bytes()));
        compound.extend(tag_field(0x06, "d", &2.25f64.to_bits().to_be_bytes()));
        compound.extend(tag_string("str", "hello"));
        let mut byte_array = 2i32.to_be_bytes().to_vec();
        byte_array.extend_from_slice(&[1u8, 2u8]);
        compound.extend(tag_field(0x07, "ba", &byte_array));
        let mut int_array = 2i32.to_be_bytes().to_vec();
        int_array.extend_from_slice(&10i32.to_be_bytes());
        int_array.extend_from_slice(&20i32.to_be_bytes());
        compound.extend(tag_field(0x0b, "ia", &int_array));
        let mut long_array = 1i32.to_be_bytes().to_vec();
        long_array.extend_from_slice(&99i64.to_be_bytes());
        compound.extend(tag_field(0x0c, "la", &long_array));

        let mut root = vec![0x0a, 0x00, 0x00];
        root.extend(compound);
        root.push(0x00);

        let parsed = parse_root(&root).unwrap();
        let map = parsed.as_compound().unwrap();
        assert_eq!(map["b"], NbtValue::Byte(-3));
        assert_eq!(map["s"], NbtValue::Short(-300));
        assert_eq!(map["i"], NbtValue::Int(123456));
        assert_eq!(map["l"], NbtValue::Long(-9_000_000_000));
        assert_eq!(map["f"], NbtValue::Float(1.5));
        assert_eq!(map["d"], NbtValue::Double(2.25));
        assert_eq!(map["str"], NbtValue::String("hello".into()));
        assert_eq!(map["ba"], NbtValue::ByteArray(vec![1, 2]));
        assert_eq!(map["ia"], NbtValue::IntArray(vec![10, 20]));
        assert_eq!(map["la"], NbtValue::LongArray(vec![99]));
    }

    #[test]
    fn invalid_inputs_return_none() {
        assert_eq!(decode_nbt_container(&serde_json::json!({})), None);
        assert_eq!(decode_nbt_container(&serde_json::json!({"data": "!!!"})), None);
        assert_eq!(decode_nbt_container(&serde_json::json!({"data": B64.encode(b"garbage")})), None);
    }

    #[test]
    fn rarity_helpers() {
        assert_eq!(extract_rarity(&["§6§oLEGENDARY BOW"], "", None).as_deref(), Some("LEGENDARY"));
        assert_eq!(extract_rarity(&["§dVERY SPECIAL"], "", None).as_deref(), Some("VERY_SPECIAL"));
        assert_eq!(extract_rarity(&["§aSome item"], "", None).as_deref(), Some("UNCOMMON"));
        assert_eq!(extract_rarity(&[], "§bDIVINE HELMET", None).as_deref(), Some("DIVINE"));
    }
}
