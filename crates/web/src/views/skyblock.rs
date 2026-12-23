//! SkyBlock 分区主视图：档案切换、总览 KPI 与子标签页导航。

use crate::api;
use crate::components::common;
use crate::state::{self, PlayerUuid};
use crate::views::skyblock_tabs::{self, SkyblockTab};
use hypixel_core::analytics::{skyblock_level_label, summarize};
use hypixel_core::models::{BazaarResponse, SkillsResource, SkyblockMember, SkyblockProfile};
use yew::prelude::*;

#[derive(Properties, Clone)]
pub struct SkyblockProps {
    pub player: PlayerUuid,
    pub api_key: String,
    pub profile_hint: Option<String>,
}

// PlayerUuid 未实现 PartialEq，按驱动数据加载的关键字段比较即可。
impl PartialEq for SkyblockProps {
    fn eq(&self, other: &Self) -> bool {
        self.player.id == other.player.id
            && self.api_key == other.api_key
            && self.profile_hint == other.profile_hint
    }
}

fn undashed(s: &str) -> String {
    s.replace('-', "").to_lowercase()
}

fn is_self_uuid(uuid: &str, player: &PlayerUuid) -> bool {
    undashed(uuid) == undashed(&player.id)
}

/// 在 profile.members 中定位当前玩家；键通常是无连字符 UUID，同时兼容带连字符形式。
fn find_member<'a>(
    profile: &'a SkyblockProfile,
    player: &PlayerUuid,
) -> Option<(&'a String, &'a SkyblockMember)> {
    let plain = undashed(&player.id);
    let dashed = player.dashed_uuid().to_lowercase();
    profile
        .members
        .get_key_value(&plain)
        .or_else(|| profile.members.get_key_value(&dashed))
        .or_else(|| profile.members.iter().find(|(k, _)| undashed(k) == plain))
}

/// Hypixel 在游戏内关闭 SkyBlock API 时，member 会返回空对象 `{}`。
fn member_is_empty(m: &SkyblockMember) -> bool {
    m.player_data.is_none()
        && m.leveling.is_none()
        && m.currencies.is_none()
        && m.dungeons.is_none()
        && m.slayer.is_none()
        && m.pets_data.is_none()
        && m.inventory.is_empty()
        && m.accessory_bag_storage.is_none()
        && m.collection.is_empty()
        && m.bestiary.is_none()
        && m.fairy_soul.is_none()
        && m.player_stats.is_none()
        && m.item_data.is_none()
        && m.loadout.is_none()
        && m.mining_core.is_none()
        && m.garden_player_data.is_none()
        && m.rift.is_none()
        && m.profile.is_none()
        && m.foraging_core.is_none()
}

fn short_uuid(s: &str) -> String {
    let clean: Vec<char> = s.replace('-', "").chars().collect();
    if clean.len() > 12 {
        format!(
            "{}…{}",
            clean[..6].iter().collect::<String>(),
            clean[clean.len() - 4..].iter().collect::<String>()
        )
    } else {
        clean.into_iter().collect()
    }
}

fn short_profile_id(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() > 18 {
        format!(
            "{}…{}",
            chars[..8].iter().collect::<String>(),
            chars[chars.len() - 6..].iter().collect::<String>()
        )
    } else {
        s.to_string()
    }
}

fn fmt_timestamp(ms: i64) -> Option<String> {
    if ms <= 0 {
        return None;
    }
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms as f64));
    date.to_locale_string("zh-CN", &wasm_bindgen::JsValue::UNDEFINED)
        .as_string()
}

fn game_mode_badge(mode: Option<&str>) -> Html {
    match mode.map(|m| m.to_ascii_lowercase()).as_deref() {
        Some("ironman") => html! { <span class="badge badge-mode-ironman">{"铁人"}</span> },
        Some("bingo") => html! { <span class="badge badge-mode-bingo">{"宾果"}</span> },
        Some(m) if !m.is_empty() => html! { <span class="badge">{m.to_string()}</span> },
        _ => html! {},
    }
}

#[function_component]
pub fn SkyblockView(props: &SkyblockProps) -> Html {
    let profiles = use_state(|| None::<Vec<SkyblockProfile>>);
    let bazaar = use_state(|| None::<BazaarResponse>);
    let skills = use_state(|| None::<SkillsResource>);
    let loading = use_state(|| true);
    let error = use_state(|| None::<String>);
    let api_disabled = use_state(|| false);
    let selected_profile_id = use_state(String::new);
    let active_tab = use_state(|| SkyblockTab::Overview);
    let copy_state = use_state(|| None::<bool>);

    {
        let profiles_set = profiles.clone();
        let bazaar_set = bazaar.clone();
        let skills_set = skills.clone();
        let loading = loading.clone();
        let error = error.clone();
        let api_disabled = api_disabled.clone();
        let selected_profile_id = selected_profile_id.clone();
        let active_tab = active_tab.clone();
        let copy_state = copy_state.clone();
        let player = props.player.clone();
        let uuid = props.player.undashed_uuid();
        let api_key = props.api_key.clone();
        let profile_hint = props.profile_hint.clone();

        use_effect_with(
            (
                props.player.id.clone(),
                props.api_key.clone(),
                props.profile_hint.clone(),
            ),
            move |_| {
                wasm_bindgen_futures::spawn_local(async move {
                    profiles_set.set(None);
                    bazaar_set.set(None);
                    skills_set.set(None);
                    error.set(None);
                    api_disabled.set(false);
                    active_tab.set(SkyblockTab::Overview);
                    copy_state.set(None);

                    if api_key.trim().is_empty() {
                        loading.set(false);
                        return;
                    }
                    loading.set(true);

                    match api::fetch_profiles(&uuid, &api_key).await {
                        Ok(resp) => {
                            let list = resp.profiles;
                            let has_member_data = list.iter().any(|p| {
                                find_member(p, &player)
                                    .map(|(_, m)| !member_is_empty(m))
                                    .unwrap_or(false)
                            });
                            if !has_member_data {
                                api_disabled.set(true);
                            } else if let Some(chosen) = profile_hint
                                .as_deref()
                                .and_then(|hint| {
                                    list.iter().find(|p| {
                                        p.cute_name.as_deref() == Some(hint)
                                            || p.profile_id.eq_ignore_ascii_case(hint)
                                    })
                                })
                                .or_else(|| list.iter().find(|p| p.selected))
                                .or_else(|| list.iter().find(|p| find_member(p, &player).is_some()))
                                .or_else(|| list.first())
                            {
                                selected_profile_id.set(chosen.profile_id.clone());
                            }
                            profiles_set.set(Some(list));
                        }
                        Err(e) => {
                            error.set(Some(format!("加载 SkyBlock 档案失败：{}", e)));
                        }
                    }

                    // 行情与技能曲线为辅助数据，失败时不影响主档案展示。
                    if let Ok(b) = api::fetch_bazaar().await {
                        bazaar_set.set(Some(b));
                    }
                    if let Ok(s) = api::fetch_skills_resource().await {
                        skills_set.set(Some(s));
                    }
                    loading.set(false);
                });
                || ()
            },
        );
    }

    if props.api_key.trim().is_empty() {
        return common::alert(
            "warn",
            "缺少 API Key",
            "请先在页面顶部的 API Key 输入框中填写你的 Hypixel API Key，然后重新查询 SkyBlock 数据。",
        );
    }

    if *loading {
        return common::loading("正在加载 SkyBlock 档案…");
    }

    if let Some(err) = &*error {
        return common::alert("error", "SkyBlock 数据加载失败", err);
    }

    if *api_disabled {
        return html! {
            <div class="card">
                <div class="card-header">
                    <div class="card-title">{"SkyBlock API 未开启"}</div>
                    <span class="pill">{"数据不可用"}</span>
                </div>
                <div class="card-body">
                    <div class="alert alert-warn">
                        <div>
                            <p>{format!("无法读取玩家「{}」的 SkyBlock 档案数据（成员数据为空）。", props.player.username)}</p>
                            <p style="margin-top:8px">
                                {"请让该玩家在 Hypixel 游戏内依次打开 "}
                                <strong>{"Settings → API Settings → SkyBlock API"}</strong>
                                {" 并开启 API 访问，稍候片刻后重试。"}
                            </p>
                        </div>
                    </div>
                </div>
            </div>
        };
    }

    let list = match profiles.as_ref() {
        Some(list) => list,
        None => return common::empty_state("暂无 SkyBlock 档案", "请稍后重试。"),
    };

    let profile = list
        .iter()
        .find(|p| p.profile_id == *selected_profile_id)
        .or_else(|| list.iter().find(|p| p.selected))
        .or_else(|| list.first());

    let (member_key, member) = match profile.and_then(|p| find_member(p, &props.player)) {
        Some(pair) => pair,
        None => {
            return common::alert(
                "warn",
                "未找到该玩家的 SkyBlock 档案",
                "该档案中不包含此玩家的成员数据，请切换其他档案或确认游戏内已开启 Settings → API Settings → SkyBlock API。",
            )
        }
    };

    let profile = match profile {
        Some(p) => p,
        None => return common::empty_state("暂无 SkyBlock 档案", "该玩家尚未创建 SkyBlock 档案。"),
    };
    let cute_name = profile
        .cute_name
        .clone()
        .unwrap_or_else(|| "未命名档案".to_string());
    let bazaar_ref = bazaar.as_ref();
    let skills_ref = skills.as_ref();
    let summary = summarize(member, profile, skills_ref, bazaar_ref);
    let last_updated = bazaar_ref.and_then(|b| b.last_updated).and_then(fmt_timestamp);

    let other_members: Vec<&String> = profile
        .members
        .keys()
        .filter(|u| !is_self_uuid(u, &props.player))
        .collect();
    let other_member_nodes: Vec<Html> = other_members
        .iter()
        .map(|uuid| {
            html! {
                <span class="pill mono" title={(*uuid).clone()}>{short_uuid(uuid)}</span>
            }
        })
        .collect();

    let share_username = props.player.username.clone();
    let share_cute = cute_name.clone();
    let on_copy = {
        let copy_state = copy_state.clone();
        Callback::from(move |_| {
            let hash = format!("#/skyblock/{}/{}", share_username, share_cute);
            let url = web_sys::window()
                .map(|w| w.location())
                .and_then(|l| {
                    let origin = l.origin().ok()?;
                    let path = l.pathname().ok()?;
                    Some(format!("{}{}{}", origin, path, hash))
                })
                .unwrap_or(hash);
            copy_state.set(Some(state::copy_to_clipboard(&url)));
        })
    };

    let copy_label = match *copy_state {
        Some(true) => "已复制分享链接",
        Some(false) => "复制失败",
        None => "复制分享链接",
    };

    let magical_power_kpi = member
        .accessory_bag_storage
        .as_ref()
        .and_then(|bag| bag.highest_magical_power)
        .map(|mp| {
            common::kpi(
                "Magical Power",
                common::format_num(mp),
                "魔力之能".to_string(),
            )
        });

    let profile_chips = list.iter().map(|p| {
        let id = p.profile_id.clone();
        let cute = p
            .cute_name
            .clone()
            .unwrap_or_else(|| "未命名档案".to_string());
        let name_for_hash = cute.clone();

        let is_active = p.profile_id == *selected_profile_id;
        let cls = if is_active {
            "profile-chip active"
        } else {
            "profile-chip"
        };
        let mode = p.game_mode.as_deref();
        let bank_balance = p.banking.as_ref().map(|b| b.balance).unwrap_or(0.0);
        let username = props.player.username.clone();
        let set_id = selected_profile_id.clone();
        let set_tab = active_tab.clone();
        let set_copy = copy_state.clone();

        html! {
            <button
                class={cls}
                onclick={Callback::from(move |_| {
                    set_id.set(id.clone());
                    set_tab.set(SkyblockTab::Overview);
                    set_copy.set(None);
                    state::set_location_hash(&format!("#/skyblock/{}/{}", username, name_for_hash));
                })}
            >
                <span>{cute}</span>
                if p.selected {
                    <span class="badge">{"当前"}</span>
                }
                {game_mode_badge(mode)}
                <span class="muted">{format!("银行 {}", common::format_num(bank_balance))}</span>
            </button>
        }
    });

    html! {
        <div>
            // Profile 数据概览条
            <div class="card">
                <div class="card-header">
                    <div class="card-title">{"Profile 数据概览"}</div>
                    <div class="btn-row">
                        <span class="pill">{format!("Coop 成员 {}", profile.members.len())}</span>
                        <button class="btn btn-sm btn-ghost" onclick={on_copy}>{copy_label}</button>
                    </div>
                </div>
                <div class="card-body">
                    <div class="btn-row">
                        <span class="muted">{"档案："}</span>
                        <strong>{cute_name.clone()}</strong>
                        <span class="muted mono">{format!("ID {}", short_profile_id(&profile.profile_id))}</span>
                        <span class="muted mono">{format!("成员 UUID {}", short_uuid(member_key))}</span>
                        if let Some(ts) = last_updated {
                            <span class="muted">{format!("最后更新：{}", ts)}</span>
                        }
                    </div>
                    <div class="spacer-sm"></div>
                    <div class="btn-row">
                        <span class="muted">{"合作成员："}</span>
                        if other_members.is_empty() {
                            <span class="muted">{"仅自己"}</span>
                        } else {
                            { for other_member_nodes }
                        }
                    </div>
                </div>
            </div>

            // Profile 切换器
            <div class="profile-switcher">
                {for profile_chips}
            </div>

            // 总览 KPI 条
            <div class="kpi-grid">
                {common::kpi(
                    "SkyBlock 等级",
                    skyblock_level_label(summary.skyblock_level, summary.skyblock_level_progress),
                    "整数等级 · 100 XP/级".to_string(),
                )}
                {common::kpi("平均技能等级", common::format_num(summary.skill_average), "10 项技能整数等级均值（对齐 SkyCrypt）".to_string())}
                {common::kpi("金币", common::format_num(summary.purse), "口袋金币".to_string())}
                {common::kpi("银行余额", common::format_num(summary.bank), "档案银行".to_string())}
                {common::kpi(
                    "估算净值",
                    common::format_num(summary.networth),
                    format!(
                        "非装饰净值 {} · 基于 Bazaar 行情的估算值，与 SkyCrypt/Elite 口径可能不同",
                        common::format_num(summary.non_cosmetic_networth)
                    ),
                )}
                {common::kpi("Fairy Souls", common::format_num(summary.fairy_souls as f64), "童话灵魂".to_string())}
                {common::kpi("Slayer 总经验", common::format_num(summary.total_slayer_xp), "赏金猎人".to_string())}
                {common::kpi("Catacombs 等级", common::format_num(summary.catacombs_level), "地牢".to_string())}
                {for magical_power_kpi}
            </div>

            // 子标签页
            <div class="tab-bar">
                {for SkyblockTab::all().iter().map(|tab| {
                    let is_active = *tab == *active_tab;
                    let cls = if is_active { "tab-btn active" } else { "tab-btn" };
                    let set_tab = active_tab.clone();
                    let clicked = tab.clone();
                    html! {
                        <button
                            class={cls}
                            onclick={Callback::from(move |_| set_tab.set(clicked.clone()))}
                        >
                            {tab.label()}
                        </button>
                    }
                })}
            </div>

            <div class="card">
                <div class="card-body">
                    {skyblock_tabs::render_tab(
                        (*active_tab).clone(),
                        member,
                        profile,
                        bazaar_ref,
                        skills_ref,
                    )}
                </div>
            </div>
        </div>
    }
}
