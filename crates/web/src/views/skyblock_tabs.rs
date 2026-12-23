//! SkyBlock 各分区标签页：对标 SkyCrypt 的高信息密度中文视图。

use crate::components::common;
use hypixel_core::analytics::{
    self, skyblock_level_label, SkillSummary, CORE_SKILL_COUNT, SLAYER_BOSSES,
};
use hypixel_core::leveling;
use hypixel_core::models::{
    BazaarResponse, JsonMap, SkillsResource, SkyblockMember, SkyblockProfile,
};
use hypixel_core::nbt::{self, ItemStack};
use serde_json::Value;
use wasm_bindgen::JsValue;
use yew::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SkyblockTab {
    Overview,
    Gear,
    Pets,
    Skills,
    Slayer,
    Dungeons,
    Collections,
    Accessories,
    Bestiary,
    Misc,
}

impl SkyblockTab {
    pub fn all() -> &'static [SkyblockTab] {
        &[
            Self::Overview,
            Self::Gear,
            Self::Pets,
            Self::Skills,
            Self::Slayer,
            Self::Dungeons,
            Self::Collections,
            Self::Accessories,
            Self::Bestiary,
            Self::Misc,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Overview => "总览",
            Self::Gear => "装备与背包",
            Self::Pets => "宠物",
            Self::Skills => "技能",
            Self::Slayer => "屠夫",
            Self::Dungeons => "地牢",
            Self::Collections => "收藏",
            Self::Accessories => "配饰",
            Self::Bestiary => "图鉴",
            Self::Misc => "其他",
        }
    }
}

pub fn render_tab(
    tab: SkyblockTab,
    member: &SkyblockMember,
    profile: &SkyblockProfile,
    bazaar: Option<&BazaarResponse>,
    skills: Option<&SkillsResource>,
) -> Html {
    match tab {
        SkyblockTab::Overview => render_overview(member, profile, bazaar, skills),
        SkyblockTab::Gear => render_gear(member, bazaar),
        SkyblockTab::Pets => render_pets(member),
        SkyblockTab::Skills => render_skills(member, profile, bazaar, skills),
        SkyblockTab::Slayer => render_slayer(member, profile, bazaar, skills),
        SkyblockTab::Dungeons => render_dungeons(member, profile, bazaar, skills),
        SkyblockTab::Collections => render_collections(member),
        SkyblockTab::Accessories => render_accessories(member, bazaar),
        SkyblockTab::Bestiary => render_bestiary(member),
        SkyblockTab::Misc => render_misc(member, profile),
    }
}

// ---------------------------------------------------------------------------
// 安全的 Value 访问 helper（绝不 panic）
// ---------------------------------------------------------------------------

fn value_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn value_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn value_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn get_f64(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(value_f64).unwrap_or(0.0)
}

fn get_i64(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(value_i64).unwrap_or(0)
}

fn get_str(v: &Value, key: &str) -> String {
    v.get(key).and_then(value_str).unwrap_or_default()
}

fn num(n: f64) -> String {
    common::format_num(n)
}

/// 将毫秒时间戳格式化为本地可读时间（zh-CN）。
fn fmt_timestamp(ms: Option<i64>) -> String {
    match ms {
        Some(ts) if ts > 0 => js_sys::Date::new(&JsValue::from_f64(ts as f64))
            .to_locale_string("zh-CN", &JsValue::UNDEFINED)
            .as_string()
            .unwrap_or_else(|| "—".to_string()),
        _ => "—".to_string(),
    }
}

fn ratio(part: f64, total: f64) -> f64 {
    if total.is_finite() && total > 0.0 && part.is_finite() {
        (part / total).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn kv(label: &str, value: String) -> Html {
    html! {
        <div style="display:flex;justify-content:space-between;gap:12px;padding:5px 0;border-bottom:1px solid var(--border);font-size:12px;">
            <span class="muted">{ label }</span>
            <span class="num">{ value }</span>
        </div>
    }
}

fn kpi(label: &str, value: String, sub: String) -> Html {
    common::kpi(label, value, sub)
}

fn kpi_strip(items: Vec<Html>) -> Html {
    html! { <div class="kpi-grid">{ for items }</div> }
}

fn skill_name(key: &str) -> String {
    let zh = match key {
        "FARMING" => "农业",
        "COMBAT" => "战斗",
        "MINING" => "挖矿",
        "FORAGING" => "伐木",
        "FISHING" => "钓鱼",
        "ENCHANTING" => "附魔",
        "ALCHEMY" => "炼药",
        "CARPENTRY" => "木工",
        "TAMING" => "驯兽",
        "SOCIAL" => "社交",
        "RUNECRAFTING" => "符文制作",
        "HUNTING" => "狩猎",
        "DUNGEONEERING" => "地牢学",
        _ => "",
    };
    if zh.is_empty() {
        common::title_case(key)
    } else {
        format!("{} ({})", zh, common::title_case(key))
    }
}

fn boss_name(key: &str) -> &'static str {
    match key {
        "zombie" => "僵尸",
        "spider" => "蜘蛛",
        "wolf" => "狼",
        "enderman" => "末影人",
        "blaze" => "烈焰人",
        "vampire" => "吸血鬼",
        _ => "未知屠夫",
    }
}

fn class_name(key: &str) -> &'static str {
    match key {
        "healer" => "治疗师",
        "mage" => "法师",
        "berserker" => "狂战士",
        "archer" => "弓箭手",
        "tank" => "坦克",
        _ => "未知职业",
    }
}

fn fmt_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "—".to_string();
    }
    let total = seconds.round() as i64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{}:{:02}:{:02}", hours, minutes, secs)
    } else {
        format!("{}:{:02}", minutes, secs)
    }
}

fn scalar_rows(v: &Value, limit: usize) -> Vec<Html> {
    match v.as_object() {
        Some(map) => map
            .iter()
            .filter(|(_, val)| val.is_number() || val.is_string() || val.is_boolean())
            .take(limit)
            .map(|(k, val)| {
                let text = match val {
                    Value::Number(n) => num(n.as_f64().unwrap_or(0.0)),
                    Value::String(s) => common::clean(s),
                    Value::Bool(b) => if *b { "是" } else { "否" }.to_string(),
                    _ => String::new(),
                };
                kv(&common::title_case(k), text)
            })
            .collect(),
        None => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// 1. 总览
// ---------------------------------------------------------------------------

fn render_overview(
    member: &SkyblockMember,
    profile: &SkyblockProfile,
    bazaar: Option<&BazaarResponse>,
    skills: Option<&SkillsResource>,
) -> Html {
    let summary = analytics::summarize(member, profile, skills, bazaar);
    let empty = Value::Null;
    let stats = member.player_stats.as_ref().unwrap_or(&empty);
    let currencies = member.currencies.as_ref();
    let purse = currencies.map(|c| c.coin_purse).unwrap_or(0.0);
    let motes = currencies.and_then(|c| c.motes_purse).unwrap_or(0.0);
    let bank = profile.banking.as_ref().map(|b| b.balance).unwrap_or(0.0);
    let ab = member.accessory_bag_storage.as_ref();
    let magical_power = ab.and_then(|a| a.highest_magical_power).unwrap_or(0.0);
    let selected_power = ab
        .and_then(|a| a.selected_power.as_deref())
        .filter(|s| !s.is_empty())
        .unwrap_or("未选择");
    let pets = member
        .pets_data
        .as_ref()
        .map(|p| p.pets.as_slice())
        .unwrap_or(&[]);
    let active_pets = pets.iter().filter(|p| p.active).count();
    let collection_total: f64 = member.collection.values().filter_map(value_f64).sum();
    let soulflow = get_f64(stats, "soulflow");
    let deaths = {
        let d = get_f64(stats, "deaths");
        if d > 0.0 {
            d
        } else {
            member
                .player_data
                .as_ref()
                .and_then(|p| p.death_count)
                .unwrap_or(0.0)
        }
    };
    let kills = get_f64(stats, "kills");
    let fished = get_f64(stats, "items_fished");
    let fairy = member.fairy_soul.as_ref();

    let top_kpis = kpi_strip(vec![
        kpi(
            "SkyBlock 等级",
            skyblock_level_label(summary.skyblock_level, summary.skyblock_level_progress),
            "整数等级 · 100 XP/级".to_string(),
        ),
        kpi(
            "估算净值",
            num(summary.networth),
            format!(
                "去装饰化 {} · 基于 Bazaar 行情的估算值，与 SkyCrypt/Elite 口径可能不同",
                num(summary.non_cosmetic_networth)
            ),
        ),
        kpi(
            "平均技能等级",
            num(summary.skill_average),
            "10 项技能整数等级均值（对齐 SkyCrypt）".to_string(),
        ),
        kpi(
            "总屠夫经验",
            num(summary.total_slayer_xp),
            "6 个 Boss 合计".to_string(),
        ),
        kpi(
            "地牢等级",
            num(summary.catacombs_level),
            format!("职业均值 {}", num(summary.class_average)),
        ),
        kpi(
            "宠物数量",
            num(pets.len() as f64),
            format!("活跃 {} 只", active_pets),
        ),
    ]);

    // 核心属性一览
    let mut core_rows = Vec::new();
    core_rows.push(kv("钱包金币 (Purse)", num(purse)));
    core_rows.push(kv("银行余额 (Bank)", num(bank)));
    core_rows.push(kv("Motes 货币", num(motes)));
    core_rows.push(kv("灵魂之流 (Soulflow)", num(soulflow)));
    core_rows.push(kv(
        "仙女之魂（已收集 / 未使用）",
        format!(
            "{} / {}",
            num(fairy
                .and_then(|f| f.total_collected)
                .unwrap_or(summary.fairy_souls) as f64),
            num(fairy.and_then(|f| f.unspent_souls).unwrap_or(0) as f64)
        ),
    ));
    core_rows.push(kv("最高魔力 (Magical Power)", num(magical_power)));
    core_rows.push(kv(
        "当前力量 (Selected Power)",
        common::title_case(selected_power),
    ));
    core_rows.push(kv("死亡次数", num(deaths)));
    core_rows.push(kv("击杀数", num(kills)));
    core_rows.push(kv("钓鱼数量", num(fished)));
    if let Some(c) = currencies {
        let essence: Vec<Html> = c
            .essence
            .iter()
            .map(|(k, e)| {
                kv(
                    &format!("{} 精华", common::title_case(k)),
                    num(e.current.unwrap_or(0.0)),
                )
            })
            .collect();
        core_rows.push(html! { <div class="spacer-sm"></div> });
        core_rows.push(kv("精华总计", num(summary.essence_total)));
        core_rows.extend(essence);
    }
    let core_card = common::card("核心属性一览", core_rows);

    // 技能进度概览（参与平均的前 10 项）
    let mut skill_nodes = Vec::new();
    for s in summary.skills.iter().take(CORE_SKILL_COUNT) {
        let res = skills.and_then(|r| r.skills.get(s.key.as_str()));
        let max_level = res.and_then(|r| r.max_level).unwrap_or(60).max(1) as f64;
        let pct = if s.level >= max_level {
            100.0
        } else {
            s.level.fract() * 100.0
        };
        skill_nodes.push(common::bar(
            &skill_name(&s.key),
            pct,
            100.0,
            &format!(
                "Lv {} / {} · {} XP",
                s.level.floor() as i64,
                max_level as i64,
                num(s.xp)
            ),
        ));
    }
    skill_nodes.push(html! {
        <div class="muted" style="font-size:11px;margin-top:8px;">
            { format!("平均技能等级（10 项整数等级均值）：{} · 总技能经验：{}", num(summary.skill_average), num(summary.skills.iter().map(|s| s.xp).sum::<f64>())) }
        </div>
    });
    let skill_card = common::card("技能进度概览", skill_nodes);

    // Slayer 进度
    let slayer_map = member.slayer.as_ref().map(|s| &s.slayer_bosses);
    let mut slayer_nodes = Vec::new();
    for (boss, _) in SLAYER_BOSSES {
        let xp = slayer_map
            .and_then(|m| m.get(*boss))
            .and_then(|b| b.xp)
            .unwrap_or(0.0);
        let lvl = leveling::slayer_level(xp, boss);
        let pct = if lvl >= 16.0 {
            100.0
        } else {
            lvl.fract() * 100.0
        };
        slayer_nodes.push(common::bar(
            boss_name(boss),
            pct,
            100.0,
            &format!("Lv {} · {} XP", lvl.floor() as i64, num(xp)),
        ));
    }
    let slayer_card = common::card("屠夫进度", slayer_nodes);

    // Dungeons 进度
    let dungeons = member.dungeons.as_ref();
    let cat_xp = dungeons
        .and_then(|d| d.dungeon_types.get("catacombs"))
        .map(|v| get_f64(v, "experience"))
        .unwrap_or(0.0);
    let cat_lvl = leveling::catacombs_level(cat_xp);
    let mut dungeon_nodes = Vec::new();
    dungeon_nodes.push(common::bar(
        "Catacombs",
        if cat_lvl >= 60.0 {
            100.0
        } else {
            cat_lvl.fract() * 100.0
        },
        100.0,
        &format!("Lv {} · {} XP", cat_lvl.floor() as i64, num(cat_xp)),
    ));
    for key in ["healer", "mage", "berserker", "archer", "tank"] {
        let xp = dungeons
            .and_then(|d| d.player_classes.get(key))
            .and_then(|c| c.experience)
            .unwrap_or(0.0);
        let lvl = leveling::class_level(xp);
        dungeon_nodes.push(common::bar(
            class_name(key),
            if lvl >= 50.0 {
                100.0
            } else {
                lvl.fract() * 100.0
            },
            100.0,
            &format!("Lv {} · {} XP", lvl.floor() as i64, num(xp)),
        ));
    }
    dungeon_nodes.push(kv(
        "Secrets",
        num(dungeons.and_then(|d| d.secrets).unwrap_or(0.0)),
    ));
    dungeon_nodes.push(kv(
        "当前职业",
        dungeons
            .and_then(|d| d.selected_dungeon_class.as_deref())
            .map(class_name)
            .unwrap_or("未选择")
            .to_string(),
    ));
    let dungeon_card = common::card("地牢进度", dungeon_nodes);

    // 宠物与收藏
    let mut misc_nodes = Vec::new();
    misc_nodes.push(kv("宠物总数", num(pets.len() as f64)));
    misc_nodes.push(kv("活跃宠物", num(active_pets as f64)));
    misc_nodes.push(kv(
        "传奇宠物",
        num(pets
            .iter()
            .filter(|p| p.tier.eq_ignore_ascii_case("LEGENDARY"))
            .count() as f64),
    ));
    if let Some(active) = pets.iter().find(|p| p.active) {
        misc_nodes.push(kv(
            "当前宠物",
            format!(
                "{} {} (Lv {})",
                common::title_case(active.tier.as_str()),
                common::title_case(active.display_type()),
                leveling::pet_level(active.exp, &active.tier).floor() as i64
            ),
        ));
    }
    misc_nodes.push(kv("收藏种类", num(member.collection.len() as f64)));
    misc_nodes.push(kv("收藏总量", num(collection_total)));
    let pet_col_card = common::card("宠物与收藏", misc_nodes);

    // 净值构成
    let breakdown: Vec<(String, f64)> = summary
        .networth_breakdown
        .iter()
        .filter(|(_, v)| *v > 0.0)
        .map(|(k, v)| {
            let label = if k == "Purse" {
                "钱包".to_string()
            } else if k == "Bank" {
                "银行".to_string()
            } else if k == "Pets" {
                "宠物".to_string()
            } else if k == "Unmatched items (rarity baseline)" {
                "未匹配物品基础估值".to_string()
            } else if k == "Pets (rarity baseline)" {
                "宠物基础估值".to_string()
            } else if let Some(rest) = k.strip_prefix("inventory.") {
                format!("物品·{}", common::title_case(rest))
            } else {
                common::title_case(k)
            };
            (label, *v)
        })
        .collect();
    let mut networth_nodes = Vec::new();
    networth_nodes.push(kv("估算净值", num(summary.networth)));
    networth_nodes.push(kv("去装饰化净值", num(summary.non_cosmetic_networth)));
    networth_nodes.push(html! {
        <div class="chart">
            { common::bar_chart_svg(&breakdown, 420.0, (breakdown.len() as f64 * 22.0).clamp(60.0, 240.0)) }
        </div>
    });
    if bazaar.is_none() {
        networth_nodes.push(html! {
            <div class="muted" style="font-size:11px;">
                { "未提供 Bazaar 行情，物品部分暂按 0 估算。" }
            </div>
        });
    } else {
        networth_nodes.push(html! {
            <div class="muted" style="font-size:11px;">
                { "未匹配 Bazaar 的物品与宠物按稀有度给保守基础估值（已单列）；基于 Bazaar 行情的估算值，与 SkyCrypt/Elite 口径可能不同。" }
            </div>
        });
    }
    let networth_card = common::card("净值构成", networth_nodes);

    // API 状态与数据说明
    let mut api_nodes = Vec::new();
    api_nodes.push(common::alert(
        "info",
        "数据来源与精度说明",
        "数据直接来自 Hypixel Public API；物品估值以 Bazaar 即时卖价为主，无行情的稀有物品按稀有度给保守基础价，不含拍卖行成交价，与 SkyCrypt/Elite 口径可能不同。",
    ));
    if bazaar.is_none() {
        api_nodes.push(common::alert(
            "warn",
            "Bazaar 行情未加载",
            "物品与净值估算可能偏低，请稍后刷新重试。",
        ));
    }
    if skills.is_none() {
        api_nodes.push(common::alert(
            "info",
            "技能资源未加载",
            "当前使用内置技能经验曲线计算等级。",
        ));
    }
    api_nodes.push(kv("资料 ID", profile.profile_id.clone()));
    api_nodes.push(kv(
        "资料模式",
        profile
            .game_mode
            .as_deref()
            .map(common::title_case)
            .unwrap_or_else(|| "普通".to_string()),
    ));
    api_nodes.push(kv("合作成员数", num(profile.members.len() as f64)));
    api_nodes.push(kv(
        "Bazaar 更新时间",
        fmt_timestamp(bazaar.and_then(|b| b.last_updated)),
    ));
    api_nodes.push(kv(
        "技能资源版本",
        skills
            .and_then(|r| r.version.clone())
            .unwrap_or_else(|| "内置曲线".to_string()),
    ));
    let api_card = common::card("API 状态与数据说明", api_nodes);

    html! {
        <>
            { top_kpis }
            <div class="grid grid-2">
                { core_card }
                { skill_card }
                { slayer_card }
                { dungeon_card }
                { pet_col_card }
                { networth_card }
                { api_card }
            </div>
        </>
    }
}

// ---------------------------------------------------------------------------
// 2. 装备与背包
// ---------------------------------------------------------------------------

fn decode_slots(inv: &JsonMap, key: &str) -> Vec<Option<ItemStack>> {
    inv.get(key)
        .and_then(nbt::decode_nbt_container)
        .unwrap_or_default()
}

fn render_item(item: &ItemStack, bazaar: Option<&BazaarResponse>) -> Html {
    let name = item.display_name.clone().unwrap_or_else(|| {
        if let Some(tag) = &item.tag {
            common::title_case(tag)
        } else {
            common::title_case(item.id.as_str())
        }
    });
    let value = analytics::estimate_item_value(item, bazaar);
    let mut lines = item.lore.clone();
    if !item.enchantments.is_empty() {
        let ench: Vec<String> = item
            .enchantments
            .iter()
            .take(6)
            .map(|(id, lvl)| format!("{} {}", common::title_case(id), lvl))
            .collect();
        lines.push(format!("附魔：{}", ench.join("、")));
    }
    if value > 0.0 {
        lines.push(format!("估算价值：{} 金币", num(value)));
    }
    let lore = lines.join("\n");
    let rarity = item.rarity.as_deref().unwrap_or("");
    let slot = common::item_slot(&name, rarity, &lore, item.count);
    if value > 0.0 {
        html! {
            <div style="position:relative;">
                { slot }
                <span style="position:absolute;right:3px;bottom:2px;font-size:9px;font-weight:700;color:var(--warning);text-shadow:0 1px 2px #000;pointer-events:none;">
                    { num(value) }
                </span>
            </div>
        }
    } else {
        slot
    }
}

fn render_slots(
    slots: Vec<Option<ItemStack>>,
    pad_to: usize,
    bazaar: Option<&BazaarResponse>,
) -> Html {
    let mut nodes: Vec<Html> = Vec::new();
    let mut has_item = false;
    for slot in slots.iter().flatten() {
        has_item = true;
        nodes.push(render_item(slot, bazaar));
    }
    if !has_item {
        return common::empty_state("暂无物品", "该容器为空或无法解码 NBT 数据");
    }
    for _ in slots.len()..pad_to {
        nodes.push(html! { <div class="item-slot empty"></div> });
    }
    html! { <div class="item-grid">{ for nodes }</div> }
}

fn container_card(
    title: &str,
    slots: Vec<Option<ItemStack>>,
    pad_to: usize,
    bazaar: Option<&BazaarResponse>,
) -> Html {
    let count = slots.iter().flatten().count();
    let value: f64 = slots
        .iter()
        .flatten()
        .map(|item| analytics::estimate_item_value(item, bazaar))
        .sum();
    let children = vec![
        html! {
            <div style="display:flex;justify-content:space-between;gap:8px;font-size:12px;margin-bottom:10px;color:var(--text-muted);">
                <span>{ format!("物品 {} 件", count) }</span>
                <span class="num">{ format!("估算价值 {} 金币", num(value)) }</span>
            </div>
        },
        render_slots(slots, pad_to, bazaar),
    ];
    common::card(title, children)
}

fn render_gear(member: &SkyblockMember, bazaar: Option<&BazaarResponse>) -> Html {
    let inv = &member.inventory;
    let mut cards: Vec<Html> = Vec::new();
    let mut total_value = 0.0;
    let mut total_items = 0usize;
    let mut container_count = 0usize;

    let mut push = |title: String, slots: Vec<Option<ItemStack>>, pad: usize| {
        total_items += slots.iter().flatten().count();
        total_value += slots
            .iter()
            .flatten()
            .map(|item| analytics::estimate_item_value(item, bazaar))
            .sum::<f64>();
        container_count += 1;
        cards.push(container_card(&title, slots, pad, bazaar));
    };

    push(
        "盔甲（4 槽）".to_string(),
        decode_slots(inv, "inv_armor"),
        4,
    );
    push(
        "装备（4 槽）".to_string(),
        decode_slots(inv, "equipment_contents"),
        4,
    );
    push(
        "背包（36 槽）".to_string(),
        decode_slots(inv, "inv_contents"),
        36,
    );
    push(
        "末影箱（27 槽）".to_string(),
        decode_slots(inv, "ender_chest_contents"),
        27,
    );
    push(
        "私人保险箱".to_string(),
        decode_slots(inv, "personal_vault_contents"),
        0,
    );

    if let Some(map) = inv.get("backpack_contents").and_then(Value::as_object) {
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort_by_key(|k| k.parse::<u32>().unwrap_or(u32::MAX));
        for key in keys {
            if let Some(container) = map.get(key) {
                let slots = nbt::decode_nbt_container(container).unwrap_or_default();
                push(format!("背包 #{}", key), slots, 0);
            }
        }
    }

    if let Some(map) = inv.get("bag_contents").and_then(Value::as_object) {
        for (key, container) in map {
            let slots = nbt::decode_nbt_container(container).unwrap_or_default();
            push(format!("袋子：{}", common::title_case(key)), slots, 0);
        }
    }

    let top_kpis = kpi_strip(vec![
        kpi(
            "物品总估值",
            num(total_value),
            "Bazaar 卖价 + 未匹配物品稀有度基础估值".to_string(),
        ),
        kpi(
            "物品总数",
            num(total_items as f64),
            "已解码槽位".to_string(),
        ),
        kpi(
            "容器数量",
            num(container_count as f64),
            "含背包与袋子".to_string(),
        ),
        kpi(
            "行情状态",
            if bazaar.is_some() {
                "已加载"
            } else {
                "未加载"
            }
            .to_string(),
            if bazaar.is_some() {
                "可估算物品价值".to_string()
            } else {
                "估值显示为 0".to_string()
            },
        ),
    ]);

    let notice = if bazaar.is_some() {
        html! {}
    } else {
        common::alert(
            "warn",
            "缺少 Bazaar 行情",
            "当前仅显示物品名称、数量与稀有度；悬停物品格可查看 lore，估值需等待行情加载。",
        )
    };

    html! {
        <>
            { top_kpis }
            { notice }
            <div class="grid grid-2">
                { for cards }
            </div>
        </>
    }
}

// ---------------------------------------------------------------------------
// 3. 宠物
// ---------------------------------------------------------------------------

fn render_pets(member: &SkyblockMember) -> Html {
    let pets = member
        .pets_data
        .as_ref()
        .map(|p| p.pets.as_slice())
        .unwrap_or(&[]);
    let legendary = pets
        .iter()
        .filter(|p| p.tier.eq_ignore_ascii_case("LEGENDARY"))
        .count();
    let active: Vec<_> = pets.iter().filter(|p| p.active).collect();
    let total_exp: f64 = pets.iter().map(|p| p.exp).sum();

    let top_kpis = kpi_strip(vec![
        kpi("宠物总数", num(pets.len() as f64), "全部已拥有".to_string()),
        kpi("传奇宠物", num(legendary as f64), "LEGENDARY".to_string()),
        kpi(
            "活跃宠物",
            num(active.len() as f64),
            "当前装备中".to_string(),
        ),
        kpi("宠物总经验", num(total_exp), "按经验降序排列".to_string()),
    ]);

    if pets.is_empty() {
        return html! {
            <>
                { top_kpis }
                { common::empty_state("暂无宠物数据", "该资料尚未公开宠物信息，或玩家尚未拥有宠物。") }
            </>
        };
    }

    let mut sorted: Vec<&hypixel_core::models::Pet> = pets.iter().collect();
    sorted.sort_by(|a, b| b.exp.total_cmp(&a.exp));

    let mut rows: Vec<Html> = Vec::new();
    for pet in sorted {
        let lvl = leveling::pet_level(pet.exp, &pet.tier);
        let rarity_cls = common::rarity_class(&pet.tier);
        let rarity_pill = common::pill(&common::title_case(&pet.tier), &rarity_cls);
        let held = pet
            .held_item
            .as_deref()
            .map(common::clean)
            .unwrap_or_else(|| "—".to_string());
        let active_pill = if pet.active {
            common::pill("已装备", "badge-online")
        } else {
            common::pill("未装备", "badge-offline")
        };
        rows.push(html! {
            <tr>
                <td class="num">
                    { format!("Lv {}", lvl.floor() as i64) }
                    <div style="font-size:10px;color:var(--text-dim);">
                        { format!("{:.0}%", lvl.fract() * 100.0) }
                    </div>
                </td>
                <td>{ common::title_case(pet.display_type()) }</td>
                <td>{ rarity_pill }</td>
                <td class="num">{ num(pet.exp) }</td>
                <td>{ held }</td>
                <td>{ active_pill }</td>
                <td class="num">{ num(pet.candy_used.unwrap_or(0) as f64) }</td>
            </tr>
        });
    }

    let table = html! {
        <table class="table table-compact">
            <thead>
                <tr>
                    <th>{ "等级" }</th>
                    <th>{ "类型" }</th>
                    <th>{ "稀有度" }</th>
                    <th>{ "经验" }</th>
                    <th>{ "持有物品" }</th>
                    <th>{ "状态" }</th>
                    <th>{ "糖果" }</th>
                </tr>
            </thead>
            <tbody>
                { for rows }
            </tbody>
        </table>
    };

    html! {
        <>
            { top_kpis }
            { common::card("宠物列表（按经验降序）", vec![table]) }
        </>
    }
}

// ---------------------------------------------------------------------------
// 4. 技能
// ---------------------------------------------------------------------------

fn skill_bar(s: &SkillSummary, skills: Option<&SkillsResource>) -> Html {
    let resource = skills.and_then(|r| r.skills.get(s.key.as_str()));
    let max_level = resource
        .and_then(|r| r.max_level)
        .or_else(|| resource.map(|r| r.levels.len() as i64))
        .unwrap_or(60)
        .max(1) as f64;
    let pct = if s.level >= max_level {
        100.0
    } else {
        s.level.fract() * 100.0
    };
    common::bar(
        &skill_name(&s.key),
        pct,
        100.0,
        &format!(
            "Lv {} / {} · {} XP",
            s.level.floor() as i64,
            max_level as i64,
            num(s.xp)
        ),
    )
}

fn render_skills(
    member: &SkyblockMember,
    profile: &SkyblockProfile,
    bazaar: Option<&BazaarResponse>,
    skills: Option<&SkillsResource>,
) -> Html {
    let summary = analytics::summarize(member, profile, skills, bazaar);
    let total_xp: f64 = summary.skills.iter().map(|s| s.xp).sum();
    let highest = summary
        .skills
        .iter()
        .max_by(|a, b| a.level.total_cmp(&b.level));

    let top_kpis = kpi_strip(vec![
        kpi(
            "平均技能等级",
            num(summary.skill_average),
            "10 项技能整数等级均值（对齐 SkyCrypt）".to_string(),
        ),
        kpi("总技能经验", num(total_xp), "全部技能合计".to_string()),
        kpi(
            "SkyBlock 等级",
            skyblock_level_label(summary.skyblock_level, summary.skyblock_level_progress),
            "整数等级 · 100 XP/级".to_string(),
        ),
        kpi(
            "最高技能",
            highest
                .map(|s| skill_name(&s.key))
                .unwrap_or_else(|| "—".to_string()),
            highest
                .map(|s| format!("Lv {}", s.level.floor() as i64))
                .unwrap_or_default(),
        ),
    ]);

    let core: Vec<Html> = summary
        .skills
        .iter()
        .take(CORE_SKILL_COUNT)
        .map(|s| skill_bar(s, skills))
        .collect();
    let extra: Vec<Html> = summary
        .skills
        .iter()
        .skip(CORE_SKILL_COUNT)
        .map(|s| skill_bar(s, skills))
        .collect();

    let note = if skills.is_some() {
        "最大等级与经验曲线来自 Hypixel 技能资源；平均技能等级为 10 项技能整数等级的算术平均，排除 Runecrafting / Social / Dungeoneering，对齐 SkyCrypt 口径。".to_string()
    } else {
        "未获取技能资源，当前按内置曲线与 60 级上限计算；平均技能等级为 10 项技能整数等级的算术平均，排除 Runecrafting / Social / Dungeoneering，对齐 SkyCrypt 口径。".to_string()
    };

    html! {
        <>
            { top_kpis }
            <div class="grid grid-2">
                { common::card("核心技能（计入平均的 10 项）", core) }
                { common::card("非核心技能", extra) }
            </div>
            { common::alert("info", "等级计算说明", &note) }
        </>
    }
}

// ---------------------------------------------------------------------------
// 5. 屠夫
// ---------------------------------------------------------------------------

fn render_slayer(
    member: &SkyblockMember,
    profile: &SkyblockProfile,
    bazaar: Option<&BazaarResponse>,
    skills: Option<&SkillsResource>,
) -> Html {
    let summary = analytics::summarize(member, profile, skills, bazaar);
    let bosses = member.slayer.as_ref().map(|s| &s.slayer_bosses);
    let total_kills: i64 = bosses
        .map(|m| m.values().filter_map(|b| b.boss_kills_tier_0).sum())
        .unwrap_or(0);
    let best = summary.slayers.iter().max_by(|a, b| a.2.total_cmp(&b.2));

    let top_kpis = kpi_strip(vec![
        kpi(
            "总屠夫经验",
            num(summary.total_slayer_xp),
            "6 个 Boss 合计".to_string(),
        ),
        kpi(
            "最高屠夫等级",
            num(best.map(|b| b.2.floor()).unwrap_or(0.0)),
            best.map(|b| b.0.clone()).unwrap_or_else(|| "—".to_string()),
        ),
        kpi(
            "Boss 击杀总数",
            num(total_kills as f64),
            "Tier 0 击杀合计".to_string(),
        ),
        kpi(
            "当前任务",
            member
                .slayer
                .as_ref()
                .and_then(|s| s.slayer_quest.as_ref())
                .map(|q| common::title_case(&get_str(q, "type")))
                .unwrap_or_else(|| "无".to_string()),
            member
                .slayer
                .as_ref()
                .and_then(|s| s.slayer_quest.as_ref())
                .map(|q| format!("Tier {}", get_i64(q, "tier")))
                .unwrap_or_else(|| "未接取任务".to_string()),
        ),
    ]);

    let mut bars = Vec::new();
    let mut detail_rows: Vec<Html> = Vec::new();
    for (key, display) in SLAYER_BOSSES {
        let boss = bosses.and_then(|m| m.get(*key));
        let xp = boss.and_then(|b| b.xp).unwrap_or(0.0);
        let lvl = leveling::slayer_level(xp, key);
        let kills = boss.and_then(|b| b.boss_kills_tier_0).unwrap_or(0);
        let claimed = boss.map(|b| b.claimed_levels.len()).unwrap_or(0);
        let pct = if lvl >= 16.0 {
            100.0
        } else {
            lvl.fract() * 100.0
        };
        bars.push(common::bar(
            &format!("{} ({})", boss_name(key), display),
            pct,
            100.0,
            &format!("Lv {} · {} XP", lvl.floor() as i64, num(xp)),
        ));
        detail_rows.push(html! {
            <tr>
                <td>{ boss_name(key) }</td>
                <td class="num">{ format!("Lv {}", lvl.floor() as i64) }</td>
                <td class="num">{ num(xp) }</td>
                <td class="num">{ num(kills as f64) }</td>
                <td class="num">{ num(claimed as f64) }</td>
            </tr>
        });
    }

    let details = html! {
        <table class="table table-compact">
            <thead>
                <tr>
                    <th>{ "Boss" }</th>
                    <th>{ "等级" }</th>
                    <th>{ "经验" }</th>
                    <th>{ "击杀数" }</th>
                    <th>{ "已领取等级" }</th>
                </tr>
            </thead>
            <tbody>{ for detail_rows }</tbody>
        </table>
    };

    let quest_nodes = match member.slayer.as_ref().and_then(|s| s.slayer_quest.as_ref()) {
        Some(q) => vec![
            kv("任务类型 (type)", common::title_case(&get_str(q, "type"))),
            kv("任务阶数 (tier)", num(get_i64(q, "tier") as f64)),
            kv("任务经验 (xp)", num(get_f64(q, "xp"))),
            kv("任务状态", common::clean(&get_str(q, "status"))),
        ],
        None => vec![common::empty_state(
            "暂无进行中的任务",
            "当前没有激活的 Slayer Quest。",
        )],
    };

    html! {
        <>
            { top_kpis }
            <div class="grid grid-2">
                { common::card("屠夫等级与进度", bars) }
                { common::card("击杀与领取明细", vec![details]) }
                { common::card("当前屠夫任务", quest_nodes) }
                { common::card("说明", vec![common::alert("info", "屠夫经验曲线", "等级依据 Hypixel 标准屠夫经验表计算；击杀数来自 boss_kills_tier_0。")]) }
            </div>
        </>
    }
}

// ---------------------------------------------------------------------------
// 6. 地牢
// ---------------------------------------------------------------------------

fn tier_completions(v: Option<&Value>) -> Vec<(i64, f64)> {
    let mut out = Vec::new();
    if let Some(map) = v
        .and_then(|x| x.get("tier_completions"))
        .and_then(Value::as_object)
    {
        for (k, val) in map {
            if let Some(n) = value_f64(val) {
                out.push((k.parse::<i64>().unwrap_or(0), n.max(0.0)));
            }
        }
    }
    out.sort_by_key(|(tier, _)| *tier);
    out
}

fn fastest_time(v: Option<&Value>) -> Option<f64> {
    let field = v?.get("fastest_time")?;
    let value = match field {
        Value::Object(map) => map
            .values()
            .filter_map(value_f64)
            .filter(|n| *n > 0.0)
            .fold(f64::INFINITY, f64::min),
        _ => value_f64(field).unwrap_or(0.0),
    };
    if value.is_finite() && value > 0.0 {
        Some(value)
    } else {
        None
    }
}

fn render_dungeons(
    member: &SkyblockMember,
    profile: &SkyblockProfile,
    bazaar: Option<&BazaarResponse>,
    skills: Option<&SkillsResource>,
) -> Html {
    let summary = analytics::summarize(member, profile, skills, bazaar);
    let dungeons = member.dungeons.as_ref();
    let cat = dungeons.and_then(|d| d.dungeon_types.get("catacombs"));
    let master = dungeons.and_then(|d| d.dungeon_types.get("master_catacombs"));
    let cat_xp = cat.map(|v| get_f64(v, "experience")).unwrap_or(0.0);
    let cat_lvl = leveling::catacombs_level(cat_xp);
    let cat_tiers = tier_completions(cat);
    let master_tiers = tier_completions(master);
    let master_total: f64 = master_tiers.iter().map(|(_, c)| *c).sum();
    let master_max_tier = master_tiers
        .iter()
        .filter(|(_, c)| *c > 0.0)
        .map(|(t, _)| *t)
        .max()
        .unwrap_or(0);
    let secrets = dungeons.and_then(|d| d.secrets).unwrap_or(0.0);
    let selected = dungeons
        .and_then(|d| d.selected_dungeon_class.as_deref())
        .unwrap_or("");

    let top_kpis = kpi_strip(vec![
        kpi(
            "Catacombs 等级",
            num(summary.catacombs_level),
            format!("{} XP", num(cat_xp)),
        ),
        kpi(
            "Master 完成层数",
            num(master_total),
            format!("最高 Tier {}", master_max_tier),
        ),
        kpi("Secrets 数量", num(secrets), "已发现地牢秘密".to_string()),
        kpi(
            "职业平均等级",
            num(summary.class_average),
            format!(
                "当前职业：{}",
                if selected.is_empty() {
                    "未选择".to_string()
                } else {
                    class_name(selected).to_string()
                }
            ),
        ),
    ]);

    let mut cat_nodes = Vec::new();
    cat_nodes.push(common::progress_row(
        "Catacombs 等级进度",
        if cat_lvl >= 60.0 {
            1.0
        } else {
            cat_lvl.fract()
        },
        &format!("Lv {} / 60", cat_lvl.floor() as i64),
    ));
    cat_nodes.push(kv("Catacombs 经验", num(cat_xp)));
    cat_nodes.push(kv(
        "普通模式总通关",
        num(cat_tiers.iter().map(|(_, c)| *c).sum()),
    ));
    cat_nodes.push(kv(
        "最快通关（普通）",
        fmt_time(fastest_time(cat).unwrap_or(0.0)),
    ));
    cat_nodes.push(kv(
        "最快通关（Master）",
        fmt_time(fastest_time(master).unwrap_or(0.0)),
    ));
    cat_nodes.push(kv("Master 总通关", num(master_total)));
    let cat_card = common::card("Catacombs 与通关记录", cat_nodes);

    let mut class_nodes = Vec::new();
    for key in ["healer", "mage", "berserker", "archer", "tank"] {
        let xp = dungeons
            .and_then(|d| d.player_classes.get(key))
            .and_then(|c| c.experience)
            .unwrap_or(0.0);
        let lvl = leveling::class_level(xp);
        let label = if selected.eq_ignore_ascii_case(key) {
            format!("{} ★", class_name(key))
        } else {
            class_name(key).to_string()
        };
        class_nodes.push(common::bar(
            &label,
            if lvl >= 50.0 {
                100.0
            } else {
                lvl.fract() * 100.0
            },
            100.0,
            &format!("Lv {} · {} XP", lvl.floor() as i64, num(xp)),
        ));
    }
    let class_card = common::card("职业等级", class_nodes);

    let chart_items: Vec<(String, f64)> = cat_tiers
        .iter()
        .map(|(tier, count)| (format!("Tier {}", tier), *count))
        .collect();
    let mut tier_nodes = Vec::new();
    tier_nodes.push(html! {
        <div class="chart">
            { common::bar_chart_svg(&chart_items, 420.0, (chart_items.len() as f64 * 24.0).clamp(80.0, 220.0)) }
        </div>
    });
    for (tier, count) in &cat_tiers {
        tier_nodes.push(kv(&format!("Tier {}", tier), num(*count)));
    }
    if cat_tiers.is_empty() {
        tier_nodes.push(common::empty_state(
            "暂无通关分布",
            "当前资料尚未记录 Catacombs 层数通关数据。",
        ));
    }
    let tier_card = common::card("Tier Completions 分布", tier_nodes);

    html! {
        <>
            { top_kpis }
            <div class="grid grid-2">
                { cat_card }
                { class_card }
                { tier_card }
            </div>
        </>
    }
}

// ---------------------------------------------------------------------------
// 7. 收藏
// ---------------------------------------------------------------------------

fn render_collections(member: &SkyblockMember) -> Html {
    let mut items: Vec<(String, f64)> = member
        .collection
        .iter()
        .filter_map(|(k, v)| {
            let amount = v
                .as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))?;
            Some((common::title_case(k), amount.max(0.0)))
        })
        .collect();
    items.sort_by(|a, b| b.1.total_cmp(&a.1));
    let total: f64 = items.iter().map(|(_, v)| *v).sum();
    let top12: Vec<(String, f64)> = items.iter().take(12).cloned().collect();
    let head_rows: Vec<Html> = items.iter().take(40).map(|(k, v)| kv(k, num(*v))).collect();
    let rest_rows: Vec<Html> = items.iter().skip(40).map(|(k, v)| kv(k, num(*v))).collect();

    let top_kpis = kpi_strip(vec![
        kpi(
            "收藏种类",
            num(items.len() as f64),
            "已解锁条目".to_string(),
        ),
        kpi("收藏总量", num(total), "全部条目合计".to_string()),
        kpi(
            "最高收藏",
            items
                .first()
                .map(|(k, _)| k.clone())
                .unwrap_or_else(|| "—".to_string()),
            items
                .first()
                .map(|(_, v)| num(*v))
                .unwrap_or_else(|| "0".to_string()),
        ),
        kpi(
            "前 12 占比",
            format!(
                "{:.1}%",
                ratio(top12.iter().map(|(_, v)| *v).sum(), total) * 100.0
            ),
            "图表展示范围".to_string(),
        ),
    ]);

    let mut list_nodes = head_rows;
    if !rest_rows.is_empty() {
        list_nodes.push(html! {
            <details style="margin-top:8px;">
                <summary class="muted" style="cursor:pointer;font-size:12px;">
                    { format!("展开全部（其余 {} 项）", rest_rows.len()) }
                </summary>
                <div style="margin-top:6px;">
                    { for rest_rows }
                </div>
            </details>
        });
    }

    let mut chart_nodes = Vec::new();
    if top12.is_empty() {
        chart_nodes.push(common::empty_state(
            "暂无收藏数据",
            "该资料尚未公开收藏信息。",
        ));
    } else {
        chart_nodes.push(html! {
            <div class="chart">
                { common::bar_chart_svg(&top12, 420.0, (top12.len() as f64 * 22.0).clamp(80.0, 280.0)) }
            </div>
        });
    }

    html! {
        <>
            { top_kpis }
            <div class="grid grid-2">
                { common::card("收藏排行（前 12）", chart_nodes) }
                { common::card("收藏明细（按总量降序）", list_nodes) }
            </div>
        </>
    }
}

// ---------------------------------------------------------------------------
// 8. 配饰
// ---------------------------------------------------------------------------

fn find_key_array<'a>(v: &'a Value, target: &str, depth: usize) -> Option<&'a Vec<Value>> {
    if depth > 4 {
        return None;
    }
    if let Some(map) = v.as_object() {
        for (k, val) in map {
            if k.eq_ignore_ascii_case(target) {
                if let Some(arr) = val.as_array() {
                    return Some(arr);
                }
            }
            if let Some(found) = find_key_array(val, target, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

fn unlocked_powers_count(member: &SkyblockMember) -> Option<usize> {
    let candidates = [
        member.player_stats.as_ref(),
        member.item_data.as_ref(),
        member.profile.as_ref(),
        member.loadout.as_ref(),
    ];
    for c in candidates.iter().flatten() {
        if let Some(arr) = find_key_array(c, "unlocked_powers", 0) {
            return Some(arr.len());
        }
    }
    None
}

fn render_accessories(member: &SkyblockMember, bazaar: Option<&BazaarResponse>) -> Html {
    let ab = member.accessory_bag_storage.as_ref();
    let selected_power = ab
        .and_then(|a| a.selected_power.as_deref())
        .filter(|s| !s.is_empty())
        .map(common::title_case)
        .unwrap_or_else(|| "未选择".to_string());
    let highest = ab.and_then(|a| a.highest_magical_power).unwrap_or(0.0);
    let tuning = ab.and_then(|a| a.tuning.as_ref());
    let tuning_len = tuning.map(|m| m.len()).unwrap_or(0);
    let powers = unlocked_powers_count(member);

    let top_kpis = kpi_strip(vec![
        kpi("最高魔力", num(highest), "Magical Power".to_string()),
        kpi("已选力量", selected_power.clone(), "Selected Power".to_string()),
        kpi(
            "调谐属性",
            num(tuning_len as f64),
            "Tuning 条目数".to_string(),
        ),
        kpi(
            "已解锁力量",
            powers
                .map(|n| num(n as f64))
                .unwrap_or_else(|| "—".to_string()),
            if powers.is_some() {
                "unlocked_powers".to_string()
            } else {
                "当前 API 模型未提供".to_string()
            },
        ),
    ]);

    let mut power_rows = Vec::new();
    power_rows.push(kv("当前力量 (selected_power)", selected_power));
    power_rows.push(kv("最高魔力 (highest_magical_power)", num(highest)));
    power_rows.push(kv(
        "已解锁力量数量 (unlocked_powers)",
        powers
            .map(|n| num(n as f64))
            .unwrap_or_else(|| "未提供".to_string()),
    ));
    if let Some(t) = tuning {
        power_rows.push(html! { <div class="spacer-sm"></div> });
        power_rows.push(kv("调谐属性汇总 (Tuning)", format!("{} 项", tuning_len)));
        for (k, v) in t {
            power_rows.push(kv(
                &common::title_case(k),
                num(value_f64(v).unwrap_or(0.0)),
            ));
        }
    }
    let power_card = common::card("力量与调谐", power_rows);

    let inv = &member.inventory;
    let talisman = inv
        .get("talisman_bag")
        .and_then(nbt::decode_nbt_container)
        .unwrap_or_default();
    let accessory_bag = inv
        .get("bag_contents")
        .and_then(|v| v.get("accessory_bag"))
        .and_then(nbt::decode_nbt_container)
        .unwrap_or_default();

    let mut grid_cards: Vec<Html> = Vec::new();
    if !talisman.is_empty() {
        grid_cards.push(container_card(
            "配饰袋（talisman_bag）",
            talisman,
            0,
            bazaar,
        ));
    }
    if !accessory_bag.is_empty() {
        grid_cards.push(container_card(
            "配饰袋（accessory_bag）",
            accessory_bag,
            0,
            bazaar,
        ));
    }
    if grid_cards.is_empty() {
        grid_cards.push(common::card(
            "配饰网格",
            vec![common::empty_state(
                "暂无配饰数据",
                "未找到 talisman_bag 或 bag_contents.accessory_bag 的可解码物品。",
            )],
        ));
    }

    html! {
        <>
            { top_kpis }
            <div class="grid grid-2">
                { power_card }
                { for grid_cards }
            </div>
        </>
    }
}

// ---------------------------------------------------------------------------
// 9. 图鉴
// ---------------------------------------------------------------------------

fn collect_counts(section: &Value, out: &mut Vec<(String, f64)>) {
    let map = match section.as_object() {
        Some(m) => m,
        None => return,
    };
    for (key, val) in map {
        if let Some(n) = value_f64(val) {
            if n > 0.0 {
                out.push((common::title_case(key), n));
            }
            continue;
        }
        if let Some(sub) = val.as_object() {
            let mut total = 0.0;
            for (sk, sv) in sub {
                if let Some(n) = value_f64(sv) {
                    if matches!(sk.as_str(), "kills" | "deaths" | "total" | "amount") {
                        total += n.max(0.0);
                    }
                } else if let Some(deep) = sv.as_object() {
                    total += deep
                        .values()
                        .filter_map(value_f64)
                        .map(|n| n.max(0.0))
                        .sum::<f64>();
                }
            }
            if total > 0.0 {
                out.push((common::title_case(key), total));
            }
        }
    }
}

fn render_bestiary(member: &SkyblockMember) -> Html {
    let empty = Value::Null;
    let bestiary = member.bestiary.as_ref().unwrap_or(&empty);
    let kills_section = bestiary.get("kills").unwrap_or(&empty);
    let deaths_section = bestiary.get("deaths").unwrap_or(&empty);
    let misc_section = bestiary.get("miscellaneous").unwrap_or(&empty);
    let milestone_section = bestiary.get("milestone").unwrap_or(&empty);

    let mut kills: Vec<(String, f64)> = Vec::new();
    collect_counts(kills_section, &mut kills);
    kills.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut deaths: Vec<(String, f64)> = Vec::new();
    collect_counts(deaths_section, &mut deaths);
    deaths.sort_by(|a, b| b.1.total_cmp(&a.1));

    let total_kills: f64 = kills.iter().map(|(_, v)| *v).sum();
    let total_deaths: f64 = deaths.iter().map(|(_, v)| *v).sum();
    let max_kills = kills.first().map(|(_, v)| *v).unwrap_or(0.0);
    let top12: Vec<(String, f64)> = kills.iter().take(12).cloned().collect();

    let top_kpis = kpi_strip(vec![
        kpi("图鉴总击杀", num(total_kills), "kills 汇总".to_string()),
        kpi("图鉴总死亡", num(total_deaths), "deaths 汇总".to_string()),
        kpi(
            "家族 / 条目数",
            num(kills.len() as f64),
            "有击杀记录的生物".to_string(),
        ),
        kpi(
            "里程碑条目",
            num(milestone_section
                .as_object()
                .map(|m| m.len() as f64)
                .unwrap_or(0.0)),
            "milestone 字段数".to_string(),
        ),
    ]);

    let mut bars: Vec<Html> = kills
        .iter()
        .take(15)
        .map(|(name, count)| {
            common::bar(
                name,
                ratio(*count, max_kills) * 100.0,
                100.0,
                &format!(
                    "{} ({:.1}%)",
                    num(*count),
                    ratio(*count, total_kills) * 100.0
                ),
            )
        })
        .collect();
    if bars.is_empty() {
        bars.push(common::empty_state(
            "暂无图鉴击杀数据",
            "该资料尚未公开 Bestiary 击杀记录。",
        ));
    }
    let kills_card = common::card("家族击杀进度", bars);

    let mut chart_nodes = Vec::new();
    if top12.is_empty() {
        chart_nodes.push(common::empty_state(
            "暂无图表数据",
            "没有可用于绘制的击杀记录。",
        ));
    } else {
        chart_nodes.push(html! {
            <div class="chart">
                { common::bar_chart_svg(&top12, 420.0, (top12.len() as f64 * 22.0).clamp(80.0, 280.0)) }
            </div>
        });
    }
    let chart_card = common::card("击杀排行（前 12）", chart_nodes);

    let mut misc_nodes = Vec::new();
    let misc_rows = scalar_rows(misc_section, 20);
    if misc_rows.is_empty() {
        misc_nodes.push(html! { <div class="muted" style="font-size:12px;">{ "暂无 miscellaneous 数据" }</div> });
    } else {
        misc_nodes.extend(misc_rows);
    }
    misc_nodes.push(html! { <div class="spacer-sm"></div> });
    let milestone_rows = scalar_rows(milestone_section, 20);
    if milestone_rows.is_empty() {
        misc_nodes
            .push(html! { <div class="muted" style="font-size:12px;">{ "暂无里程碑数值" }</div> });
    } else {
        misc_nodes.extend(milestone_rows);
    }
    let misc_card = common::card("杂项与里程碑", misc_nodes);

    let mut death_nodes = Vec::new();
    for (name, count) in deaths.iter().take(12) {
        death_nodes.push(kv(name, num(*count)));
    }
    if death_nodes.is_empty() {
        death_nodes.push(
            html! { <div class="muted" style="font-size:12px;">{ "暂无图鉴死亡记录" }</div> },
        );
    }
    let death_card = common::card("图鉴死亡记录", death_nodes);

    html! {
        <>
            { top_kpis }
            <div class="grid grid-2">
                { kills_card }
                { chart_card }
                { misc_card }
                { death_card }
            </div>
        </>
    }
}

// ---------------------------------------------------------------------------
// 10. 其他
// ---------------------------------------------------------------------------

fn rift_souls(v: &Value) -> i64 {
    match v.get("found_souls") {
        Some(Value::Array(arr)) => arr.len() as i64,
        Some(val) => value_i64(val).unwrap_or(0),
        None => 0,
    }
}

fn render_misc(member: &SkyblockMember, profile: &SkyblockProfile) -> Html {
    let empty = Value::Null;
    let rift = member.rift.as_ref().unwrap_or(&empty);
    let garden = member.garden_player_data.as_ref().unwrap_or(&empty);
    let mining = member.mining_core.as_ref().unwrap_or(&empty);
    let stats = member.player_stats.as_ref().unwrap_or(&empty);

    let found_souls = rift_souls(rift);
    let summary = analytics::summarize(member, profile, None, None);
    let hotm = get_f64(mining, "level");
    let powder = mining.get("powder").unwrap_or(&empty);
    let powder_total = powder
        .as_object()
        .map(|m| m.values().filter_map(value_f64).sum::<f64>())
        .unwrap_or(0.0);
    let tokens = get_f64(mining, "tokens");
    let garden_empty = garden.as_object().map(|m| m.is_empty()).unwrap_or(true);

    let top_kpis = kpi_strip(vec![
        kpi(
            "SkyBlock 等级",
            skyblock_level_label(summary.skyblock_level, summary.skyblock_level_progress),
            "整数等级 · 100 XP/级".to_string(),
        ),
        kpi(
            "裂隙灵魂",
            num(found_souls as f64),
            "Rift found_souls".to_string(),
        ),
        kpi("HOTM 等级", num(hotm), "Heart of the Mountain".to_string()),
        kpi(
            "Powder 总量",
            num(powder_total),
            "Mithril / Gemstone 等".to_string(),
        ),
        kpi(
            "合作成员数",
            num(profile.members.len() as f64),
            profile
                .cute_name
                .clone()
                .unwrap_or_else(|| "资料".to_string()),
        ),
    ]);

    // Rift
    let mut rift_nodes = vec![kv("已发现灵魂 (found_souls)", num(found_souls as f64))];
    rift_nodes.extend(scalar_rows(rift, 20));
    let rift_card = common::card("裂隙 (The Rift)", rift_nodes);

    // Garden
    let garden_nodes = if garden_empty {
        vec![common::empty_state(
            "暂无花园数据",
            "该资料尚未记录 Garden 进度。",
        )]
    } else {
        scalar_rows(garden, 30)
    };
    let garden_card = common::card("花园 (Garden)", garden_nodes);

    // Mining core
    let mut mining_nodes = vec![
        kv("HOTM 等级 (level)", num(hotm)),
        kv("Powder 总量", num(powder_total)),
        kv("可用 Token", num(tokens)),
    ];
    if let Some(map) = powder.as_object() {
        for (k, v) in map {
            mining_nodes.push(kv(
                &format!("{} Powder", common::title_case(k)),
                num(value_f64(v).unwrap_or(0.0)),
            ));
        }
    }
    mining_nodes.extend(scalar_rows(mining, 20));
    let mining_card = common::card("挖矿核心 (Mining Core)", mining_nodes);

    // player_stats 详细统计表
    let mut stat_rows: Vec<Html> = Vec::new();
    if let Some(map) = stats.as_object() {
        for (k, v) in map {
            if !(v.is_number() || v.is_string() || v.is_boolean()) {
                continue;
            }
            let text = match v {
                Value::Number(n) => num(n.as_f64().unwrap_or(0.0)),
                Value::String(s) => common::clean(s),
                Value::Bool(b) => if *b { "是" } else { "否" }.to_string(),
                _ => String::new(),
            };
            stat_rows.push(html! {
                <tr>
                    <td>{ common::title_case(k) }</td>
                    <td class="num">{ text }</td>
                </tr>
            });
        }
    }
    let stats_table = if stat_rows.is_empty() {
        common::empty_state("暂无玩家统计", "player_stats 为空或无可展示字段。")
    } else {
        html! {
            <div style="max-height:420px;overflow:auto;">
                <table class="table table-compact">
                    <thead>
                        <tr>
                            <th>{ "统计项" }</th>
                            <th>{ "数值" }</th>
                        </tr>
                    </thead>
                    <tbody>{ for stat_rows }</tbody>
                </table>
            </div>
        }
    };
    let stats_card = common::card("玩家统计明细 (player_stats)", vec![stats_table]);

    // Profile 元数据与最近银行交易
    let mut meta_nodes = vec![
        kv("资料 ID (profile_id)", profile.profile_id.clone()),
        kv(
            "资料名称",
            profile.cute_name.clone().unwrap_or_else(|| "—".to_string()),
        ),
        kv(
            "游戏模式 (game_mode)",
            profile
                .game_mode
                .as_deref()
                .map(common::title_case)
                .unwrap_or_else(|| "普通".to_string()),
        ),
        kv("合作成员数", num(profile.members.len() as f64)),
        kv(
            "银行余额",
            num(profile.banking.as_ref().map(|b| b.balance).unwrap_or(0.0)),
        ),
        kv(
            "是否选中",
            if profile.selected { "是" } else { "否" }.to_string(),
        ),
    ];

    let mut tx_nodes: Vec<Html> = Vec::new();
    let mut found_tx: Option<Vec<Value>> = None;
    for candidate in [
        profile.community_upgrades.as_ref(),
        member.profile.as_ref(),
        member.item_data.as_ref(),
        member.player_stats.as_ref(),
    ]
    .iter()
    .flatten()
    {
        if let Some(arr) = find_key_array(candidate, "transactions", 0) {
            found_tx = Some(arr.iter().rev().take(6).cloned().collect());
            break;
        }
    }
    match found_tx {
        Some(txs) if !txs.is_empty() => {
            for tx in txs {
                let amount = get_f64(&tx, "amount");
                let action = common::clean(&get_str(&tx, "action"));
                let who = common::clean(&get_str(&tx, "initiator_name"));
                let ts = get_i64(&tx, "timestamp");
                tx_nodes.push(kv(
                    &format!(
                        "{} · {} · {}",
                        if action.is_empty() { "交易" } else { &action },
                        who,
                        ts
                    ),
                    format!("{} 金币", num(amount)),
                ));
            }
        }
        _ => {
            tx_nodes.push(html! {
                <div class="muted" style="font-size:11px;">
                    { "银行交易明细（banking.transactions）未包含在当前数据模型中，仅显示银行余额。" }
                </div>
            });
        }
    }
    let meta_card = common::card("资料元数据与最近 6 条交易", {
        meta_nodes.extend(tx_nodes);
        meta_nodes
    });

    html! {
        <>
            { top_kpis }
            <div class="grid grid-2">
                { rift_card }
                { garden_card }
                { mining_card }
                { meta_card }
                { stats_card }
            </div>
        </>
    }
}
