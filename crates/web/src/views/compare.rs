//! 玩家对比视图：解析两名玩家，比较 Network / SkyBlock 核心指标。

use crate::api;
use crate::components::common::{
    alert, card, empty_state, format_num, kpi, loading, pill, section_title,
};
use crate::state;
use hypixel_core::analytics::{skyblock_level_label, summarize};
use hypixel_core::leveling::network_level;
use hypixel_core::models::SkyblockMember;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
use yew::prelude::*;

#[derive(Properties, Clone, PartialEq)]
pub struct CompareProps {
    pub api_key: String,
}

struct SideMetrics {
    display_name: String,
    profile_name: String,
    network_level: f64,
    skyblock_level: f64,
    skyblock_level_progress: f64,
    avg_skill: f64,
    purse: f64,
    bank: f64,
    net_worth: f64,
    slayer_total_xp: f64,
    catacombs_level: f64,
    fairy_souls: f64,
    pet_count: f64,
}

struct CompareRow {
    label: &'static str,
    va: f64,
    vb: f64,
    text_a: String,
    text_b: String,
}

fn numeric_row(label: &'static str, va: f64, vb: f64) -> CompareRow {
    CompareRow {
        label,
        va,
        vb,
        text_a: format_num(va),
        text_b: format_num(vb),
    }
}

fn input_value(e: &InputEvent) -> Option<String> {
    e.target()
        .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
}

fn undashed(s: &str) -> String {
    s.replace('-', "").to_lowercase()
}

/// 在 profile.members 中定位玩家（键通常是无连字符 UUID）。
fn find_member<'a>(
    profile: &'a hypixel_core::models::SkyblockProfile,
    uuid: &str,
) -> Option<&'a SkyblockMember> {
    let plain = undashed(uuid);
    let dashed = api::normalize_uuid(uuid).to_lowercase();
    profile
        .members
        .get(&plain)
        .or_else(|| profile.members.get(&dashed))
        .or_else(|| {
            profile
                .members
                .iter()
                .find(|(k, _)| undashed(k) == plain)
                .map(|(_, m)| m)
        })
}

async fn load_side(name: &str, key: &str) -> Result<SideMetrics, String> {
    let pu = api::resolve_player(name).await.map_err(|e| e.to_string())?;
    let player_resp = api::fetch_player(&pu.id, key)
        .await
        .map_err(|e| e.to_string())?;
    let player = player_resp.player.unwrap_or_default();
    let profiles_resp = api::fetch_profiles(&pu.id, key)
        .await
        .map_err(|e| e.to_string())?;

    let profile = profiles_resp
        .profiles
        .iter()
        .find(|p| p.selected)
        .or_else(|| profiles_resp.profiles.first())
        .ok_or_else(|| "该玩家没有 SkyBlock 档案".to_string())?;

    let member = find_member(profile, &pu.id)
        .ok_or_else(|| "在所选档案中找不到该玩家的成员数据".to_string())?;

    let summary = summarize(member, profile, None, None);
    let display_name = if !player.displayname.is_empty() {
        player.displayname.clone()
    } else if !pu.username.is_empty() {
        pu.username.clone()
    } else {
        name.to_string()
    };

    Ok(SideMetrics {
        display_name,
        profile_name: profile
            .cute_name
            .clone()
            .unwrap_or_else(|| "未命名档案".to_string()),
        network_level: network_level(player.network_exp.unwrap_or(0.0)),
        skyblock_level: summary.skyblock_level,
        skyblock_level_progress: summary.skyblock_level_progress,
        avg_skill: summary.skill_average,
        purse: summary.purse,
        bank: summary.bank,
        net_worth: summary.networth,
        slayer_total_xp: summary.total_slayer_xp,
        catacombs_level: summary.catacombs_level,
        fairy_souls: summary.fairy_souls as f64,
        pet_count: member
            .pets_data
            .as_ref()
            .map(|p| p.pets.len() as f64)
            .unwrap_or(0.0),
    })
}

#[function_component]
pub fn CompareView(props: &CompareProps) -> Html {
    let api_key = props.api_key.clone();
    let initial_a = state::parse_route().player.unwrap_or_default();

    let name_a = use_state(|| initial_a.clone());
    let name_b = use_state(|| String::new());
    let query_a = use_state(|| initial_a);
    let query_b = use_state(|| String::new());

    let side_a = use_state(|| Option::<SideMetrics>::None);
    let side_b = use_state(|| Option::<SideMetrics>::None);
    let loading_a = use_state(|| false);
    let loading_b = use_state(|| false);
    let error_a = use_state(|| Option::<String>::None);
    let error_b = use_state(|| Option::<String>::None);

    // 玩家 A 数据加载
    {
        let side_a = side_a.clone();
        let loading_a = loading_a.clone();
        let error_a = error_a.clone();
        use_effect_with(((*query_a).clone(), api_key.clone()), move |(q, key)| {
            let side_a = side_a.clone();
            let loading_a = loading_a.clone();
            let error_a = error_a.clone();
            let q = q.clone();
            let key = key.clone();

            side_a.set(None);
            error_a.set(None);
            if q.trim().is_empty() || key.trim().is_empty() {
                loading_a.set(false);
            } else {
                loading_a.set(true);
                wasm_bindgen_futures::spawn_local(async move {
                    match load_side(&q, &key).await {
                        Ok(metrics) => side_a.set(Some(metrics)),
                        Err(e) => error_a.set(Some(e)),
                    }
                    loading_a.set(false);
                });
            }
            || ()
        });
    }

    // 玩家 B 数据加载
    {
        let side_b = side_b.clone();
        let loading_b = loading_b.clone();
        let error_b = error_b.clone();
        use_effect_with(((*query_b).clone(), api_key.clone()), move |(q, key)| {
            let side_b = side_b.clone();
            let loading_b = loading_b.clone();
            let error_b = error_b.clone();
            let q = q.clone();
            let key = key.clone();

            side_b.set(None);
            error_b.set(None);
            if q.trim().is_empty() || key.trim().is_empty() {
                loading_b.set(false);
            } else {
                loading_b.set(true);
                wasm_bindgen_futures::spawn_local(async move {
                    match load_side(&q, &key).await {
                        Ok(metrics) => side_b.set(Some(metrics)),
                        Err(e) => error_b.set(Some(e)),
                    }
                    loading_b.set(false);
                });
            }
            || ()
        });
    }

    let on_a_input = {
        let name_a = name_a.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(v) = input_value(&e) {
                name_a.set(v);
            }
        })
    };
    let on_b_input = {
        let name_b = name_b.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(v) = input_value(&e) {
                name_b.set(v);
            }
        })
    };
    let on_a_keydown = {
        let name_a = name_a.clone();
        let query_a = query_a.clone();
        Callback::from(move |e: KeyboardEvent| {
            if e.key() == "Enter" {
                query_a.set((*name_a).trim().to_string());
            }
        })
    };
    let on_b_keydown = {
        let name_b = name_b.clone();
        let query_b = query_b.clone();
        Callback::from(move |e: KeyboardEvent| {
            if e.key() == "Enter" {
                query_b.set((*name_b).trim().to_string());
            }
        })
    };
    let on_a_submit = {
        let name_a = name_a.clone();
        let query_a = query_a.clone();
        Callback::from(move |_| query_a.set((*name_a).trim().to_string()))
    };
    let on_b_submit = {
        let name_b = name_b.clone();
        let query_b = query_b.clone();
        Callback::from(move |_| query_b.set((*name_b).trim().to_string()))
    };

    let has_key = !api_key.trim().is_empty();

    let rows: Vec<CompareRow> = match (side_a.as_ref(), side_b.as_ref()) {
        (Some(a), Some(b)) => vec![
            numeric_row("Network Level", a.network_level, b.network_level),
            CompareRow {
                label: "SkyBlock Level",
                va: a.skyblock_level,
                vb: b.skyblock_level,
                text_a: skyblock_level_label(a.skyblock_level, a.skyblock_level_progress),
                text_b: skyblock_level_label(b.skyblock_level, b.skyblock_level_progress),
            },
            numeric_row("平均技能", a.avg_skill, b.avg_skill),
            numeric_row("Purse", a.purse, b.purse),
            numeric_row("Bank", a.bank, b.bank),
            numeric_row("估算净值", a.net_worth, b.net_worth),
            numeric_row("Slayer 总 XP", a.slayer_total_xp, b.slayer_total_xp),
            numeric_row("Catacombs 等级", a.catacombs_level, b.catacombs_level),
            numeric_row("Fairy Souls", a.fairy_souls, b.fairy_souls),
            numeric_row("宠物数", a.pet_count, b.pet_count),
        ],
        _ => Vec::new(),
    };

    let compare_rows_html: Vec<Html> = rows
        .iter()
        .map(|row| {
            let (label, va, vb) = (row.label, row.va, row.vb);
            let pa = va.max(0.0);
            let pb = vb.max(0.0);
            let total = pa + pb;
            let pct_a = if total > 0.0 { pa / total * 100.0 } else { 50.0 };
            let pct_b = 100.0 - pct_a;
            let (leader, leader_cls) = if (va - vb).abs() < 1e-9 {
                ("持平", "")
            } else if va > vb {
                ("A 领先", "rarity-LEGENDARY")
            } else {
                ("B 领先", "rarity-UNCOMMON")
            };
            html! {
                <tr>
                    <td>{ label }</td>
                    <td class="num">{ row.text_a.clone() }</td>
                    <td>
                        <div class="progress" style="display:flex">
                            <div
                                class="progress-fill"
                                style={format!("width:{:.1}%;background:var(--accent);", pct_a)}
                            ></div>
                            <div
                                class="progress-fill"
                                style={format!("width:{:.1}%;background:var(--warning);", pct_b)}
                            ></div>
                        </div>
                    </td>
                    <td class="num">{ row.text_b.clone() }</td>
                    <td>{ pill(leader, leader_cls) }</td>
                </tr>
            }
        })
        .collect();

    html! {
        <div>
            { section_title("玩家对比", "两名玩家的 Network 与 SkyBlock 核心指标对照") }

            if !has_key {
                { alert("warn", "缺少 API Key", "玩家信息、SkyBlock 档案与玩家对比都需要 API Key，请在顶部填写后再查询。") }
            }

            <div class="compare-layout">
                { card("玩家 A", vec![
                    html! {
                        <div class="btn-row">
                            <div class="search-box" style="max-width:320px">
                                <input
                                    class="search-input"
                                    type="text"
                                    placeholder="输入玩家名或 UUID"
                                    value={(*name_a).clone()}
                                    oninput={on_a_input}
                                    onkeydown={on_a_keydown}
                                />
                            </div>
                            <button type="button" class="btn btn-primary" onclick={on_a_submit}>
                                { "加载 A" }
                            </button>
                        </div>
                    },
                ]) }
                { card("玩家 B", vec![
                    html! {
                        <div class="btn-row">
                            <div class="search-box" style="max-width:320px">
                                <input
                                    class="search-input"
                                    type="text"
                                    placeholder="输入玩家名或 UUID"
                                    value={(*name_b).clone()}
                                    oninput={on_b_input}
                                    onkeydown={on_b_keydown}
                                />
                            </div>
                            <button type="button" class="btn btn-primary" onclick={on_b_submit}>
                                { "加载 B" }
                            </button>
                        </div>
                    },
                ]) }
            </div>

            if *loading_a {
                { loading("正在加载玩家 A 数据…") }
            } else if let Some(err) = &*error_a {
                { alert("error", "玩家 A 加载失败", err) }
            }

            if *loading_b {
                { loading("正在加载玩家 B 数据…") }
            } else if let Some(err) = &*error_b {
                { alert("error", "玩家 B 加载失败", err) }
            }

            if let (Some(a), Some(b)) = (side_a.as_ref(), side_b.as_ref()) {
                <div class="spacer" />
                <div class="kpi-grid">
                    { kpi("玩家 A", a.display_name.clone(), format!("档案：{}", a.profile_name)) }
                    { kpi("A 估算净值", format_num(a.net_worth), format!("Network Level {} · 基于 Bazaar 行情的估算值，与 SkyCrypt/Elite 口径可能不同", format_num(a.network_level))) }
                    { kpi("玩家 B", b.display_name.clone(), format!("档案：{}", b.profile_name)) }
                    { kpi("B 估算净值", format_num(b.net_worth), format!("Network Level {} · 基于 Bazaar 行情的估算值，与 SkyCrypt/Elite 口径可能不同", format_num(b.network_level))) }
                </div>

                { section_title("指标对比", "青色为 A，橙色为 B · SkyBlock Level 显示整数等级与 100 XP 进度") }
                <div class="card">
                    <table class="table">
                        <thead>
                            <tr>
                                <th>{ "指标" }</th>
                                <th>{ format!("A · {}", a.display_name) }</th>
                                <th>{ "A vs B 占比" }</th>
                                <th>{ format!("B · {}", b.display_name) }</th>
                                <th>{ "领先方" }</th>
                            </tr>
                        </thead>
                        <tbody>
                            { for compare_rows_html }
                        </tbody>
                    </table>
                </div>
            } else if !*loading_a && !*loading_b && error_a.is_none() && error_b.is_none() {
                { empty_state("等待双方数据", "在上方分别输入两名玩家名并点击「加载」，即可查看对比结果。") }
            }
        </div>
    }
}
