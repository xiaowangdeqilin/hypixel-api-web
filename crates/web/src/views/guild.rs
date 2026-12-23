//! 公会查询视图：按玩家或公会名查询公会资料、经验趋势与成员列表。

use crate::api;
use crate::components::common::{
    alert, card, clean, empty_state, format_num, format_time, kpi, loading as loading_view, pill,
    section_title, sparkline_svg, title_case,
};
use crate::state::{set_location_hash, PlayerUuid};
use hypixel_core::models::{Guild, GuildMember};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlInputElement;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct GuildProps {
    pub player: PlayerUuid,
    pub api_key: String,
}

#[derive(Clone, PartialEq)]
enum GuildQuery {
    ByPlayer(String),
    ByName(String),
}

const PAGE_SIZE: usize = 25;

fn input_value(e: &InputEvent) -> Option<String> {
    e.target()
        .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
}

/// 将毫秒时间戳格式化为本地日期；无效或缺失时返回「未知」。
fn date_text(ts: Option<i64>) -> String {
    let ms = match ts {
        Some(v) if v > 0 => v as f64,
        _ => return "未知".to_string(),
    };
    let d = js_sys::Date::new(&JsValue::from_f64(ms));
    format!(
        "{}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    )
}

/// 距今时长（供 format_time 使用，避免把绝对时间戳当作时长）。
fn ago_text(ts: Option<i64>) -> String {
    match ts {
        Some(v) if v > 0 => {
            let now = js_sys::Date::now() as i64;
            let elapsed = now.saturating_sub(v);
            if elapsed > 0 {
                format!("{}前", format_time(elapsed))
            } else {
                "刚刚".to_string()
            }
        }
        _ => "未知".to_string(),
    }
}

fn member_weekly_exp(m: &GuildMember) -> f64 {
    m.exp_history.values().copied().sum()
}

/// 汇总全体成员的 exp_history，按日期取最近 7 天。
fn weekly_exp_trend(guild: &Guild) -> Vec<f64> {
    let mut by_date: BTreeMap<String, f64> = BTreeMap::new();
    for member in &guild.members {
        for (date, exp) in &member.exp_history {
            *by_date.entry(date.clone()).or_insert(0.0) += *exp;
        }
    }
    let mut dates: Vec<String> = by_date.keys().cloned().collect();
    dates.sort();
    dates
        .iter()
        .rev()
        .take(7)
        .filter_map(|d| by_date.get(d).copied())
        .collect::<Vec<f64>>()
        .into_iter()
        .rev()
        .collect()
}

#[function_component]
pub fn GuildView(props: &GuildProps) -> Html {
    let player_id = props.player.id.clone();
    let api_key = props.api_key.clone();

    let query = use_state(|| GuildQuery::ByPlayer(player_id.clone()));
    let guild = use_state(|| Option::<Guild>::None);
    let loading = use_state(|| true);
    let error = use_state(|| Option::<String>::None);
    let name_input = use_state(|| String::new());
    let filter = use_state(|| String::new());
    let page = use_state(|| 0usize);

    // 玩家切换时恢复「按当前玩家查询」
    {
        let query = query.clone();
        let page = page.clone();
        use_effect_with((player_id.clone(),), move |(id,)| {
            query.set(GuildQuery::ByPlayer(id.clone()));
            page.set(0);
            || ()
        });
    }

    // 根据查询模式发起异步请求
    {
        let page = page.clone();
        let guild = guild.clone();
        let loading = loading.clone();
        let error = error.clone();
        use_effect_with(((*query).clone(), api_key.clone()), move |(q, key)| {
            let page = page.clone();
            let guild = guild.clone();
            let loading = loading.clone();
            let error = error.clone();
            let q = q.clone();
            let key = key.clone();

            page.set(0);
            guild.set(None);
            error.set(None);
            if key.trim().is_empty() {
                loading.set(false);
            } else {
                loading.set(true);

                wasm_bindgen_futures::spawn_local(async move {
                    let result = match q {
                        GuildQuery::ByPlayer(ref id) => api::fetch_guild_by_player(id, &key).await,
                        GuildQuery::ByName(ref name) => api::fetch_guild_by_name(name, &key).await,
                    };
                    match result {
                        Ok(resp) => {
                            if resp.guild.is_none() {
                                error.set(Some("未找到对应公会，或该玩家尚未加入公会".to_string()));
                            }
                            guild.set(resp.guild);
                        }
                        Err(e) => error.set(Some(e.to_string())),
                    }
                    loading.set(false);
                });
            }
            || ()
        });
    }

    let do_search = {
        let query = query.clone();
        let name_input = name_input.clone();
        Callback::from(move |_| {
            let name = (*name_input).trim().to_string();
            if !name.is_empty() {
                query.set(GuildQuery::ByName(name));
            }
        })
    };

    let on_name_input = {
        let name_input = name_input.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(v) = input_value(&e) {
                name_input.set(v);
            }
        })
    };

    let on_name_keydown = {
        let do_search = do_search.clone();
        Callback::from(move |e: KeyboardEvent| {
            if e.key() == "Enter" {
                do_search.emit(());
            }
        })
    };

    let on_search_click = {
        let do_search = do_search.clone();
        Callback::from(move |_e: MouseEvent| do_search.emit(()))
    };

    let on_filter_input = {
        let filter = filter.clone();
        let page = page.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(v) = input_value(&e) {
                filter.set(v);
                page.set(0);
            }
        })
    };

    let on_back_to_player = {
        let query = query.clone();
        Callback::from(move |_| query.set(GuildQuery::ByPlayer(player_id.clone())))
    };

    let has_key = !api_key.trim().is_empty();
    let mode_hint = match &*query {
        GuildQuery::ByName(n) => format!("当前按公会名「{}」查询", n),
        GuildQuery::ByPlayer(_) => "当前按玩家 UUID 查询".to_string(),
    };

    // 成员排序、过滤与分页
    let members_view = guild.as_ref().map(|g| {
        let keyword = filter.trim().to_lowercase();
        let mut members: Vec<&GuildMember> = g.members.iter().collect();
        members.sort_by(|a, b| {
            member_weekly_exp(b)
                .partial_cmp(&member_weekly_exp(a))
                .unwrap_or(Ordering::Equal)
        });
        let filtered: Vec<&GuildMember> = members
            .into_iter()
            .filter(|m| {
                if keyword.is_empty() {
                    return true;
                }
                m.uuid.to_lowercase().contains(&keyword)
                    || m.rank.to_lowercase().contains(&keyword)
                    || title_case(&m.rank).to_lowercase().contains(&keyword)
            })
            .collect();
        let total_pages = (filtered.len() + PAGE_SIZE - 1) / PAGE_SIZE;
        let cur_page = (*page).min(total_pages.saturating_sub(1));
        let start = cur_page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(filtered.len());
        let visible: Vec<&GuildMember> = if start < end {
            filtered[start..end].to_vec()
        } else {
            Vec::new()
        };
        (filtered.len(), total_pages, cur_page, visible)
    });

    let on_prev = {
        let page = page.clone();
        let cur = members_view.as_ref().map(|v| v.2).unwrap_or(0);
        Callback::from(move |_| page.set(cur.saturating_sub(1)))
    };
    let on_next = {
        let page = page.clone();
        let cur = members_view.as_ref().map(|v| v.2).unwrap_or(0);
        let total = members_view.as_ref().map(|v| v.1).unwrap_or(0);
        Callback::from(move |_| page.set((cur + 1).min(total.saturating_sub(1))))
    };

    html! {
        <div>
            { card("公会搜索", vec![
                html! {
                    <div class="btn-row" style="justify-content:space-between">
                        <div class="btn-row">
                            <div class="search-box" style="max-width:400px">
                                <input
                                    class="search-input"
                                    type="text"
                                    placeholder="输入公会名称，例如：Hypixel"
                                    value={(*name_input).clone()}
                                    oninput={on_name_input}
                                    onkeydown={on_name_keydown}
                                />
                            </div>
                            <button type="button" class="btn btn-primary" onclick={on_search_click}>
                                { "按公会名查询" }
                            </button>
                            <button type="button" class="btn btn-ghost" onclick={on_back_to_player}>
                                { "查询当前玩家公会" }
                            </button>
                        </div>
                        <span class="muted" style="font-size:12px">{ mode_hint }</span>
                    </div>
                },
            ]) }

            if !has_key {
                { alert("warn", "缺少 API Key", "公会接口需要 API Key，请在顶部填写后再查询。") }
            }

            if *loading {
                { loading_view("正在加载公会数据…") }
            } else if let Some(err) = &*error {
                { alert("error", "查询失败", err) }
            } else if let Some(g) = guild.as_ref() {
                <div class="spacer" />
                <div class="hero">
                    <div class="hero-banner"></div>
                    <div class="hero-info">
                        <div class="hero-title">
                            { clean(&g.name) }
                            if let Some(tag) = g.tag.as_deref().filter(|t| !t.is_empty()) {
                                <span class="rank-badge">{ format!("[{}]", clean(tag)) }</span>
                            }
                        </div>
                        <div class="hero-meta">
                            <span>{ format!("创建于 {}（{}）", date_text(g.created), ago_text(g.created)) }</span>
                            <span>{ format!("成员：{} 人", g.members.len()) }</span>
                        </div>
                        if let Some(desc) = g.description.as_deref().filter(|d| !d.trim().is_empty()) {
                            <p class="muted" style="margin-top:10px;white-space:pre-wrap">{ clean(desc) }</p>
                        }
                    </div>
                </div>

                <div class="kpi-grid">
                    { kpi("总经验", format_num(g.exp.unwrap_or(0.0)), "公会累计经验") }
                    { kpi("公会金币", format_num(g.coins.unwrap_or(0.0)), "当前金库余额") }
                    { kpi("周经验", format_num(g.total_weekly_exp()), "成员周经验合计") }
                    { kpi("成员数", format_num(g.members.len() as f64), "公会当前人数") }
                </div>

                { card(
                    "近 7 日经验趋势",
                    vec![
                        html! {
                            <div class="chart">
                                { sparkline_svg(&weekly_exp_trend(g), 900.0, 120.0) }
                            </div>
                        },
                        html! {
                            <div class="chart-legend">
                                <span class="chart-legend-item">{ "按所有成员 exp_history 按日期汇总" }</span>
                            </div>
                        },
                    ],
                ) }

                { section_title("公会成员", "按周经验降序排列") }
                <div class="card">
                    <div class="card-header">
                        <div class="card-title">{ "成员列表" }</div>
                        <div class="search-box" style="max-width:280px">
                            <input
                                class="search-input"
                                type="text"
                                placeholder="过滤 UUID / 职位"
                                value={(*filter).clone()}
                                oninput={on_filter_input}
                            />
                        </div>
                    </div>
                    {
                        if let Some((total, total_pages, cur_page, visible)) = members_view.as_ref() {
                            html! {
                                <>
                                    <table class="table table-compact">
                                        <thead>
                                            <tr>
                                                <th>{ "职位" }</th>
                                                <th>{ "UUID 短码" }</th>
                                                <th>{ "周经验" }</th>
                                                <th>{ "加入时间" }</th>
                                                <th>{ "Quest 参与数" }</th>
                                                <th>{ "操作" }</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            if visible.is_empty() {
                                                <tr>
                                                    <td class="muted" style="text-align:center;padding:24px">
                                                        { "没有匹配的公会成员" }
                                                    </td>
                                                </tr>
                                            } else {
                                                { for visible.iter().copied().map(|m| {
                                                    let uuid = m.uuid.clone();
                                                    html! {
                                                        <tr>
                                                            <td>{ pill(&title_case(&m.rank), "") }</td>
                                                            <td class="mono">{ m.uuid.chars().take(8).collect::<String>() }</td>
                                                            <td class="num">{ format_num(member_weekly_exp(m)) }</td>
                                                            <td class="muted">{ format!("{}（{}）", date_text(m.joined), ago_text(m.joined)) }</td>
                                                            <td class="num">{ format_num(m.quest_participation.unwrap_or(0) as f64) }</td>
                                                            <td>
                                                                <button
                                                                    type="button"
                                                                    class="btn btn-sm btn-ghost"
                                                                    onclick={Callback::from(move |_| {
                                                                        set_location_hash(&format!("#/player/{}", uuid));
                                                                    })}
                                                                >{ "查询该玩家" }</button>
                                                            </td>
                                                        </tr>
                                                    }
                                                }) }
                                            }
                                        </tbody>
                                    </table>
                                    <div class="card-footer btn-row" style="justify-content:space-between">
                                        <span class="muted">
                                            { format!("共 {} 名成员 · 第 {} / {} 页", total, cur_page + 1, (*total_pages).max(1)) }
                                        </span>
                                        <div class="btn-row">
                                            <button type="button" class="btn btn-sm" disabled={*cur_page == 0} onclick={on_prev.clone()}>
                                                { "上一页" }
                                            </button>
                                            <button type="button" class="btn btn-sm" disabled={*cur_page + 1 >= *total_pages} onclick={on_next.clone()}>
                                                { "下一页" }
                                            </button>
                                        </div>
                                    </div>
                                </>
                            }
                        } else {
                            { empty_state("暂无公会数据", "尝试按公会名搜索，或确认该玩家已加入公会。") }
                        }
                    }
                </div>
            } else if has_key {
                { empty_state("暂无公会数据", "请点击「查询当前玩家公会」或按公会名搜索。") }
            }
        </div>
    }
}
