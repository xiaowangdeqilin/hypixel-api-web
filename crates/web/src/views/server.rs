//! 服务器状态视图：第三方 mcsrvstat 状态 / 官方在线人数分布、Watchdog 封禁统计与 SkyBlock 更新公告。

use crate::api;
use crate::components::common::{
    alert, bar_chart_svg, card, clean, empty_state, format_num, game_name, kpi, loading,
    progress_row, section_title,
};
use crate::state::{DataSource, Settings};
use hypixel_core::models::{
    CountsResponse, McsrvstatResponse, PunishmentStatsResponse, SkyblockNewsResponse,
};
use serde_json::Value;
use std::cmp::Ordering;
use yew::prelude::*;

/// 从 Value 中安全读取数字（兼容 JSON 数字与数字字符串）。
fn json_num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
    })
}

struct GameRow {
    code: String,
    name: String,
    players: f64,
    lobby: f64,
}

fn game_rows(resp: &CountsResponse) -> Vec<GameRow> {
    let mut rows: Vec<GameRow> = resp
        .games
        .iter()
        .map(|(code, v)| {
            let players = json_num(v, "players")
                .or_else(|| v.as_f64())
                .unwrap_or(0.0)
                .max(0.0);
            let lobby = json_num(v, "lobby")
                .or_else(|| v.get("lobby").and_then(|l| json_num(l, "players")))
                .unwrap_or(0.0)
                .max(0.0);
            GameRow {
                code: code.clone(),
                name: game_name(code),
                players,
                lobby,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.players
            .partial_cmp(&a.players)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.code.cmp(&b.code))
    });
    rows
}

#[function_component]
pub fn ServerView() -> Html {
    let settings = Settings::load();
    let api_key = settings.api_key;
    let data_source = settings.data_source;
    let third_party = data_source == DataSource::ThirdParty;

    let counts = use_state(|| Option::<CountsResponse>::None);
    let counts_loading = use_state(|| false);
    let counts_error = use_state(|| Option::<String>::None);

    let punish = use_state(|| Option::<PunishmentStatsResponse>::None);
    let punish_loading = use_state(|| false);
    let punish_error = use_state(|| Option::<String>::None);

    let status = use_state(|| Option::<McsrvstatResponse>::None);
    let status_loading = use_state(|| false);
    let status_error = use_state(|| Option::<String>::None);

    let news = use_state(|| Option::<SkyblockNewsResponse>::None);
    let news_loading = use_state(|| true);
    let news_error = use_state(|| Option::<String>::None);

    // 第三方模式仅请求 mcsrvstat + 官方免 Key 公告；官方模式保持 counts / punishmentstats / news
    {
        let counts = counts.clone();
        let counts_loading = counts_loading.clone();
        let counts_error = counts_error.clone();
        let punish = punish.clone();
        let punish_loading = punish_loading.clone();
        let punish_error = punish_error.clone();
        let status = status.clone();
        let status_loading = status_loading.clone();
        let status_error = status_error.clone();
        let news = news.clone();
        let news_loading = news_loading.clone();
        let news_error = news_error.clone();

        use_effect_with((api_key.clone(), data_source), move |(key, ds)| {
            let counts = counts.clone();
            let counts_loading = counts_loading.clone();
            let counts_error = counts_error.clone();
            let punish = punish.clone();
            let punish_loading = punish_loading.clone();
            let punish_error = punish_error.clone();
            let status = status.clone();
            let status_loading = status_loading.clone();
            let status_error = status_error.clone();
            let news = news.clone();
            let news_loading = news_loading.clone();
            let news_error = news_error.clone();
            let key = key.clone();

            counts.set(None);
            counts_error.set(None);
            punish.set(None);
            punish_error.set(None);
            status.set(None);
            status_error.set(None);
            news_error.set(None);

            if *ds == DataSource::ThirdParty {
                // 第三方模式不再请求官方需 Key 端点
                counts_loading.set(false);
                punish_loading.set(false);
                status_loading.set(true);
                wasm_bindgen_futures::spawn_local(async move {
                    match api::fetch_mcsrvstat().await {
                        Ok(resp) => status.set(Some(resp)),
                        Err(e) => status_error.set(Some(e.to_string())),
                    }
                    status_loading.set(false);
                });
            } else if key.trim().is_empty() {
                status_loading.set(false);
                counts_loading.set(false);
                punish_loading.set(false);
            } else {
                status_loading.set(false);
                counts_loading.set(true);
                let k = key.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    match api::fetch_counts(&k).await {
                        Ok(resp) => counts.set(Some(resp)),
                        Err(e) => counts_error.set(Some(e.to_string())),
                    }
                    counts_loading.set(false);
                });

                punish_loading.set(true);
                wasm_bindgen_futures::spawn_local(async move {
                    match api::fetch_punishment_stats(&key).await {
                        Ok(resp) => punish.set(Some(resp)),
                        Err(e) => punish_error.set(Some(e.to_string())),
                    }
                    punish_loading.set(false);
                });
            }

            news_loading.set(true);
            wasm_bindgen_futures::spawn_local(async move {
                match api::fetch_news().await {
                    Ok(resp) => news.set(Some(resp)),
                    Err(e) => news_error.set(Some(e.to_string())),
                }
                news_loading.set(false);
            });
            || ()
        });
    }

    let has_key = !api_key.trim().is_empty();
    let rows = counts.as_ref().map(game_rows).unwrap_or_default();
    let total_players: f64 = rows.iter().map(|r| r.players).sum();
    let chart_items: Vec<(String, f64)> = rows
        .iter()
        .take(12)
        .map(|r| (r.name.clone(), r.players))
        .collect();

    let game_rows_html: Vec<Html> = rows
        .iter()
        .map(|r| {
            html! {
                <tr>
                    <td>{ r.name.clone() }</td>
                    <td class="mono muted">{ r.code.clone() }</td>
                    <td class="num">{ format_num(r.players) }</td>
                    <td class="num muted">{ format_num(r.lobby) }</td>
                </tr>
            }
        })
        .collect();

    let players = status.as_ref().and_then(|s| s.players.as_ref());
    let online = players.map(|p| p.online).unwrap_or(0).max(0);
    let max = players.map(|p| p.max).unwrap_or(0).max(0);
    let online_rate = if max > 0 {
        format!(
            "{:.1}%",
            ((online as f64 / max as f64) * 100.0).clamp(0.0, 100.0)
        )
    } else {
        "—".to_string()
    };
    let motd_lines: Vec<Html> = status
        .as_ref()
        .and_then(|s| s.motd.as_ref())
        .map(|m| {
            m.clean
                .iter()
                .map(|line| {
                    html! {
                        <div class="mono" style="white-space:pre-wrap;word-break:break-word">
                            { clean(line) }
                        </div>
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let news_cards_html: Vec<Html> = news
        .as_ref()
        .map(|resp| {
            resp.items
                .iter()
                .map(|item| {
                    html! {
                        <div class="card">
                            <div class="card-header">
                                <div class="card-title">{ clean(&item.title) }</div>
                            </div>
                            <div class="card-body">
                                <p class="muted" style="white-space:pre-wrap;word-break:break-word">
                                    { clean(&item.text) }
                                </p>
                                if !item.link.trim().is_empty() {
                                    <div class="spacer-sm"></div>
                                    <a href={item.link.clone()} target="_blank" rel="noopener noreferrer">
                                        { "阅读原文 ↗" }
                                    </a>
                                }
                            </div>
                        </div>
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    html! {
        <div>
            { section_title("服务器状态", if third_party {
                "在线状态（mcsrvstat 第三方）与官方免 Key 公告"
            } else {
                "在线人数、Watchdog 封禁与官方公告"
            }) }

            if third_party {
                { alert("warn", "第三方数据源",
                    "此数据来自于其它网站（api.mcsrvstat.us），请自行甄别可靠性；Watchdog 封禁统计与各模式在线分布需切换回官方 API 并填写你自己的 Key 才能查看") }
                if let Some(err) = &*status_error {
                    { alert("error", "服务器状态加载失败", err) }
                }
                if let Some(err) = &*news_error {
                    { alert("error", "公告加载失败", err) }
                }
                if *status_loading {
                    { loading("正在加载服务器状态…") }
                } else if let Some(resp) = status.as_ref() {
                    <div class="kpi-grid">
                        { kpi("在线玩家数", format_num(online as f64), "来源：api.mcsrvstat.us（第三方）") }
                        { kpi("最大容量", format_num(max as f64), "mc.hypixel.net 承载上限") }
                        {
                            kpi(
                                "服务器版本",
                                resp.version.clone().unwrap_or_else(|| "—".into()),
                                "来源：api.mcsrvstat.us（第三方）",
                            )
                        }
                        { kpi("在线率", online_rate, "在线玩家数 / 最大容量") }
                    </div>
                    <div class="card">
                        <div class="card-header">
                            <div class="card-title">{ "服务器 MOTD" }</div>
                            <span class="datasource-note">{ "来源：api.mcsrvstat.us（第三方，非官方）" }</span>
                        </div>
                        <div class="card-body">
                            if motd_lines.is_empty() {
                                <div class="muted">{ "暂无 MOTD 数据" }</div>
                            } else {
                                { for motd_lines }
                            }
                        </div>
                    </div>
                } else {
                    { empty_state("暂无服务器状态数据", "请稍后重试。") }
                }

                { card("在线人数分布（前 12 个游戏）", vec![
                    empty_state("需切换回官方 API", "各模式在线分布需切换回官方 API 并填写你自己的 Key 才能查看。"),
                ]) }
                { section_title("游戏模式明细", "按在线玩家数降序") }
                { card("各模式在线人数", vec![
                    empty_state("需切换回官方 API", "各模式在线人数明细需切换回官方 API 并填写你自己的 Key 才能查看。"),
                ]) }
                { section_title("Watchdog 统计", "Hypixel 反作弊与人工封禁") }
                { card("Watchdog 与 Staff 封禁统计", vec![
                    empty_state("需切换回官方 API", "Watchdog 封禁统计需切换回官方 API 并填写你自己的 Key 才能查看。"),
                ]) }
            } else {
                if !has_key {
                    { alert("warn", "缺少 API Key", "在线人数（counts）与封禁统计（punishmentstats）需要 API Key；下方的 SkyBlock 更新公告免 Key，仍可正常查看。") }
                }

                <div class="kpi-grid">
                    { kpi("在线玩家总数", format_num(total_players), "全模式合计") }
                    { kpi("小游戏模式数", format_num(rows.len() as f64), "counts.games 条目") }
                    {
                        kpi(
                            "Watchdog 总封禁",
                            punish.as_ref().map(|p| format_num(p.watchdog_total as f64)).unwrap_or_else(|| "—".into()),
                            "自动封禁累计",
                        )
                    }
                    {
                        kpi(
                            "Watchdog 今日封禁",
                            punish.as_ref().map(|p| format_num(p.watchdog_rolling_daily as f64)).unwrap_or_else(|| "—".into()),
                            "滚动 24 小时",
                        )
                    }
                    {
                        kpi(
                            "Staff 总封禁",
                            punish.as_ref().map(|p| format_num(p.staff_total as f64)).unwrap_or_else(|| "—".into()),
                            "人工封禁累计",
                        )
                    }
                </div>

                if let Some(err) = &*counts_error {
                    { alert("error", "在线人数加载失败", err) }
                }
                if let Some(err) = &*punish_error {
                    { alert("error", "封禁统计加载失败", err) }
                }
                if let Some(err) = &*news_error {
                    { alert("error", "公告加载失败", err) }
                }

                if *counts_loading {
                    { loading("正在加载在线人数…") }
                } else if rows.is_empty() && has_key {
                    { empty_state("暂无在线人数数据", "请检查 API Key 是否有效或稍后重试。") }
                } else if !rows.is_empty() {
                    { card("在线人数分布（前 12 个游戏）", vec![
                        html! {
                            <div class="chart">
                                { bar_chart_svg(&chart_items, 900.0, 300.0) }
                            </div>
                        },
                    ]) }

                    { section_title("游戏模式明细", "按在线玩家数降序") }
                    <div class="card">
                        <div class="card-header">
                            <div class="card-title">{ "各模式在线人数" }</div>
                            <span class="muted" style="font-size:12px">
                                { format!("共 {} 个模式", rows.len()) }
                            </span>
                        </div>
                        <table class="table table-compact">
                            <thead>
                                <tr>
                                    <th>{ "游戏名" }</th>
                                    <th>{ "代号" }</th>
                                    <th>{ "玩家数" }</th>
                                    <th>{ "大厅人数" }</th>
                                </tr>
                            </thead>
                            <tbody>
                                { for game_rows_html }
                            </tbody>
                        </table>
                    </div>
                }

                if *punish_loading {
                    { loading("正在加载 Watchdog 封禁统计…") }
                } else if let Some(p) = punish.as_ref() {
                    { section_title("Watchdog 统计", "Hypixel 反作弊与人工封禁") }
                    { card("Watchdog 与 Staff 封禁统计", vec![
                        progress_row(
                            "Watchdog 总封禁",
                            if p.watchdog_total > 0 { 1.0 } else { 0.0 },
                            &format_num(p.watchdog_total as f64),
                        ),
                        progress_row(
                            "Watchdog 今日封禁",
                            if p.watchdog_total > 0 {
                                (p.watchdog_rolling_daily as f64 / p.watchdog_total as f64).clamp(0.0, 1.0)
                            } else { 0.0 },
                            &format_num(p.watchdog_rolling_daily as f64),
                        ),
                        progress_row(
                            "Watchdog 上一分钟",
                            if p.watchdog_rolling_daily > 0 {
                                (p.watchdog_last_minute as f64 / p.watchdog_rolling_daily as f64).clamp(0.0, 1.0)
                            } else { 0.0 },
                            &format_num(p.watchdog_last_minute as f64),
                        ),
                        progress_row(
                            "Staff 总封禁",
                            if p.staff_total > 0 { 1.0 } else { 0.0 },
                            &format_num(p.staff_total as f64),
                        ),
                        progress_row(
                            "Staff 今日封禁",
                            if p.staff_total > 0 {
                                (p.staff_rolling_daily as f64 / p.staff_total as f64).clamp(0.0, 1.0)
                            } else { 0.0 },
                            &format_num(p.staff_rolling_daily as f64),
                        ),
                    ]) }
                }
            }

            { section_title("SkyBlock 更新公告", if third_party {
                "来自官方 SkyBlock News · 官方免 Key 公告"
            } else {
                "来自官方 SkyBlock News · 免 API Key"
            }) }
            if *news_loading {
                { loading("正在加载 SkyBlock 更新公告…") }
            } else if let Some(resp) = news.as_ref() {
                if resp.items.is_empty() {
                    { empty_state("暂无公告", "官方暂未返回 SkyBlock 更新内容。") }
                } else {
                    <div class="grid">
                        { for news_cards_html }
                    </div>
                }
            } else {
                { empty_state("暂无公告", "请稍后重试。") }
            }
        </div>
    }
}
