//! 玩家总览视图：玩家档案、在线状态、小游戏统计、最近游戏与成就亮点。

use crate::api;
use crate::components::common;
use crate::state::{self, PlayerUuid};
use hypixel_core::format::playtime_hours;
use hypixel_core::leveling::network_level;
use hypixel_core::models::{JsonMap, Player, RecentGamesResponse, StatusResponse};
use serde_json::Value;
use std::cmp::Ordering;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

#[derive(Properties, Clone)]
pub struct PlayerProps {
    pub player: PlayerUuid,
    pub api_key: String,
}

// PlayerUuid 未 derive PartialEq，手动比较决定视图重渲染的字段。
impl PartialEq for PlayerProps {
    fn eq(&self, other: &Self) -> bool {
        self.player.id == other.player.id
            && self.player.username == other.player.username
            && self.api_key == other.api_key
    }
}

struct GameStat {
    name: String,
    wins: f64,
    losses: f64,
    kills: f64,
    deaths: f64,
    games_played: f64,
    score: f64,
    xp: f64,
    primary_label: &'static str,
    primary_value: f64,
    ratio: Option<(String, String)>,
    chart_value: f64,
}

/// 从 serde_json::Value 中安全提取第一个存在的数值字段（兼容字符串数字）。
fn num(obj: &Value, keys: &[&str]) -> f64 {
    for key in keys {
        if let Some(v) = obj.get(*key) {
            if let Some(n) = v.as_f64() {
                return n;
            }
            if let Some(n) = v.as_str().and_then(|s| s.parse::<f64>().ok()) {
                return n;
            }
        }
    }
    0.0
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn days_since(ts_ms: i64, now: f64) -> i64 {
    if ts_ms <= 0 {
        return 0;
    }
    ((now - ts_ms as f64) / 86_400_000.0).max(0.0) as i64
}

/// 相对时间（距今），不依赖 core::format::duration_ms 在 wasm 下的 0 时钟。
fn relative_time(ts_ms: i64, now: f64) -> String {
    if ts_ms <= 0 {
        return "未知时间".to_string();
    }
    let secs = ((now - ts_ms as f64) / 1000.0).max(0.0);
    if secs < 60.0 {
        "刚刚".to_string()
    } else if secs < 3600.0 {
        format!("{} 分钟前", (secs / 60.0) as i64)
    } else if secs < 86_400.0 {
        format!("{} 小时前", (secs / 3600.0) as i64)
    } else if secs < 86_400.0 * 30.0 {
        format!("{} 天前", (secs / 86_400.0) as i64)
    } else {
        format!("{} 个月前", (secs / (86_400.0 * 30.0)) as i64)
    }
}

/// 将 epoch 毫秒格式化为本地 YYYY-MM-DD。
fn format_date(ts_ms: i64) -> String {
    if ts_ms <= 0 {
        return "未知".to_string();
    }
    let date = js_sys::Date::new_0();
    date.set_time(ts_ms as f64);
    format!(
        "{}-{:02}-{:02}",
        date.get_full_year(),
        date.get_month() + 1,
        date.get_date()
    )
}

fn parse_game_stats(stats: &JsonMap) -> Vec<GameStat> {
    let mut out = Vec::new();
    for (key, val) in stats {
        // SkyBlock 等键在 player.stats 中常为非对象值，直接过滤。
        if !val.is_object() || matches!(key.as_str(), "SkyBlock" | "PlayerStats") {
            continue;
        }
        let wins = num(
            val,
            &[
                "wins",
                "wins_bedwars",
                "wins_skywars",
                "totalWins",
                "gamesWon",
                "victories",
            ],
        );
        let losses = num(
            val,
            &[
                "losses",
                "losses_bedwars",
                "losses_skywars",
                "totalLosses",
                "gamesLost",
            ],
        );
        let kills = num(
            val,
            &["kills", "kills_bedwars", "kills_skywars", "totalKills"],
        );
        let deaths = num(
            val,
            &["deaths", "deaths_bedwars", "deaths_skywars", "totalDeaths"],
        );
        let games_played = num(val, &["games_played", "gamesPlayed", "games"]);
        let score = num(val, &["score", "totalScore", "highest_score"]);
        let xp = num(val, &["xp", "experience", "totalXp"]);

        if wins + losses + kills + deaths + games_played + score + xp <= 0.0 {
            continue;
        }

        let (primary_label, primary_value) = if wins > 0.0 || losses > 0.0 {
            ("胜场", wins)
        } else if kills > 0.0 || deaths > 0.0 {
            ("击杀", kills)
        } else if score > 0.0 {
            ("积分", score)
        } else if xp > 0.0 {
            ("经验", xp)
        } else {
            ("对局", games_played)
        };

        let ratio = if wins > 0.0 || losses > 0.0 {
            let total = wins + losses;
            if total > 0.0 {
                Some(("胜率".to_string(), format!("{:.1}%", wins / total * 100.0)))
            } else {
                None
            }
        } else if deaths > 0.0 {
            Some(("K/D".to_string(), format!("{:.2}", kills / deaths)))
        } else {
            None
        };

        out.push(GameStat {
            name: common::game_name(key),
            wins,
            losses,
            kills,
            deaths,
            games_played,
            score,
            xp,
            primary_label,
            primary_value,
            ratio,
            chart_value: wins.max(kills),
        });
    }

    out.sort_by(|a, b| {
        b.wins
            .partial_cmp(&a.wins)
            .unwrap_or(Ordering::Equal)
            .then_with(|| b.xp.partial_cmp(&a.xp).unwrap_or(Ordering::Equal))
            .then_with(|| b.kills.partial_cmp(&a.kills).unwrap_or(Ordering::Equal))
    });
    out
}

fn game_card(g: &GameStat) -> Html {
    let metrics: Vec<(String, f64)> = vec![
        ("胜场".to_string(), g.wins),
        ("败场".to_string(), g.losses),
        ("击杀".to_string(), g.kills),
        ("死亡".to_string(), g.deaths),
        ("对局".to_string(), g.games_played),
        ("积分".to_string(), g.score),
        ("经验".to_string(), g.xp),
    ]
    .into_iter()
    .filter(|(_, v)| *v > 0.0)
    .collect();
    let max = metrics
        .iter()
        .map(|(_, v)| *v)
        .fold(0.0_f64, f64::max)
        .max(1.0);

    let mut children = Vec::new();
    let mut badges: Vec<Html> = vec![common::pill(
        &format!(
            "{} {}",
            g.primary_label,
            common::format_num(g.primary_value)
        ),
        "",
    )];
    if let Some((label, value)) = &g.ratio {
        badges.push(common::pill(&format!("{} {}", label, value), ""));
    }
    children.push(html! { <div class="btn-row" style="margin-bottom:10px">{ for badges }</div> });
    for (label, value) in metrics.iter().take(5) {
        children.push(common::bar(label, *value, max, &common::format_num(*value)));
    }

    common::card(&g.name, children)
}

/// 提取社交平台外链；仅允许 http(s) 链接，Discord 等纯文本值以标签展示。
fn social_links(media: Option<&Value>) -> Vec<(String, String)> {
    const PLATFORMS: &[(&str, &str)] = &[
        ("YOUTUBE", "YouTube"),
        ("TWITTER", "Twitter"),
        ("INSTAGRAM", "Instagram"),
        ("TWITCH", "Twitch"),
        ("DISCORD", "Discord"),
        ("HYPIXEL_FORUMS", "Hypixel 论坛"),
        ("TIKTOK", "TikTok"),
    ];
    let mut out = Vec::new();
    let Some(media) = media else {
        return out;
    };
    let links = media.get("links").unwrap_or(media);
    for (key, label) in PLATFORMS {
        let Some(raw) = links
            .get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let href = if raw.starts_with("https://") || raw.starts_with("http://") {
            raw.to_string()
        } else if !raw.contains(char::is_whitespace) && raw.contains('.') {
            format!("https://{}", raw)
        } else {
            String::new()
        };
        out.push(((*label).to_string(), href));
    }
    out
}

/// 统计 skyblock_* / bedwars_* / skywars_* 等前缀总量，并取数值最高的 8 项亮点。
fn achievement_highlights(achievements: &JsonMap) -> (Vec<(String, i64)>, Vec<(String, i64)>) {
    const GROUPS: &[(&str, &str)] = &[
        ("skyblock_", "SkyBlock"),
        ("bedwars_", "起床战争"),
        ("skywars_", "空岛战争"),
    ];
    let mut group_totals: Vec<(String, i64)> = GROUPS
        .iter()
        .map(|(_, label)| ((*label).to_string(), 0_i64))
        .collect();
    let mut items: Vec<(String, i64)> = Vec::new();

    for (key, val) in achievements {
        let value = val
            .as_i64()
            .or_else(|| val.as_f64().map(|n| n as i64))
            .unwrap_or(0);
        if value <= 0 {
            continue;
        }
        for (i, (prefix, _)) in GROUPS.iter().enumerate() {
            if key.starts_with(prefix) {
                group_totals[i].1 += value;
            }
        }
        items.push((common::clean(&common::title_case(key)), value));
    }

    items.sort_by(|a, b| b.1.cmp(&a.1));
    items.truncate(8);
    (group_totals, items)
}

#[function_component]
pub fn PlayerView(props: &PlayerProps) -> Html {
    let player = use_state(|| None::<Player>);
    let player_error = use_state(|| None::<String>);
    let loading = use_state(|| true);
    let status = use_state(|| None::<StatusResponse>);
    let status_error = use_state(|| None::<String>);
    let recent = use_state(|| None::<RecentGamesResponse>);
    let recent_error = use_state(|| None::<String>);
    let show_all = use_state(|| false);
    let copied = use_state(|| false);

    // PlayerUuid 未 derive PartialEq，依赖使用基础字段三元组。
    let deps = (
        props.player.id.clone(),
        props.player.username.clone(),
        props.api_key.clone(),
    );
    {
        let player = player.clone();
        let player_error = player_error.clone();
        let loading = loading.clone();
        let status = status.clone();
        let status_error = status_error.clone();
        let recent = recent.clone();
        let recent_error = recent_error.clone();
        let copied = copied.clone();
        let uuid = props.player.undashed_uuid();
        let key = props.api_key.clone();

        use_effect_with(deps, move |_| {
            player.set(None);
            player_error.set(None);
            status.set(None);
            status_error.set(None);
            recent.set(None);
            recent_error.set(None);
            copied.set(false);
            if key.trim().is_empty() {
                loading.set(false);
            } else {
                loading.set(true);

                // 玩家主数据：失败时显示错误提示。
                {
                    let player = player.clone();
                    let player_error = player_error.clone();
                    let loading = loading.clone();
                    let uuid = uuid.clone();
                    let key = key.clone();
                    spawn_local(async move {
                        match api::fetch_player(&uuid, &key).await {
                            Ok(resp) => player.set(resp.player),
                            Err(e) => player_error.set(Some(e.to_string())),
                        }
                        loading.set(false);
                    });
                }

                // 在线状态：接口受限时不影响主页面。
                {
                    let status = status.clone();
                    let status_error = status_error.clone();
                    let uuid = uuid.clone();
                    let key = key.clone();
                    spawn_local(async move {
                        match api::fetch_status(&uuid, &key).await {
                            Ok(resp) => status.set(Some(resp)),
                            Err(e) => status_error.set(Some(e.to_string())),
                        }
                    });
                }

                // 最近游戏：接口受限时不影响主页面。
                {
                    let recent = recent.clone();
                    let recent_error = recent_error.clone();
                    spawn_local(async move {
                        match api::fetch_recent_games(&uuid, &key).await {
                            Ok(resp) => recent.set(Some(resp)),
                            Err(e) => recent_error.set(Some(e.to_string())),
                        }
                    });
                }
            }

            || ()
        });
    }

    let has_key = !props.api_key.trim().is_empty();
    let now = now_ms();
    let on_skyblock = {
        let target = if !props.player.username.is_empty() {
            props.player.username.clone()
        } else {
            props.player.id.clone()
        };
        Callback::from(move |_| {
            state::set_location_hash(&format!("#/skyblock/{}", target));
        })
    };
    let on_copy = {
        let copied = copied.clone();
        let uuid = props.player.undashed_uuid();
        Callback::from(move |_| {
            if state::copy_to_clipboard(&uuid) {
                copied.set(true);
            }
        })
    };
    let on_toggle_all = {
        let show_all = show_all.clone();
        Callback::from(move |_| show_all.set(!*show_all))
    };

    let mut nodes: Vec<Html> = Vec::new();

    if !has_key {
        nodes.push(common::alert(
            "warn",
            "尚未填写 API Key",
            "请在页面顶部输入你的 Hypixel API Key。密钥仅保存在本地浏览器，并直接发送给 Hypixel 官方。",
        ));
    }

    if let Some(err) = (*player_error).as_ref() {
        nodes.push(common::alert("error", "加载玩家数据失败", err));
    }

    if has_key && *loading {
        nodes.push(common::loading("正在加载玩家数据…"));
    }

    let Some(p) = (*player).as_ref() else {
        if !*loading {
            let body = if player_error.is_some() {
                "请查看上方错误信息，检查 API Key 或稍后重试。"
            } else if has_key {
                "请检查 API Key 是否有效，或稍后重试。"
            } else {
                "填写 API Key 后即可查询玩家档案与统计数据。"
            };
            nodes.push(common::empty_state("暂无玩家数据", body));
        }
        return html! { for nodes };
    };

    let display_name = if p.name().trim().is_empty() {
        if props.player.username.is_empty() {
            props.player.undashed_uuid()
        } else {
            props.player.username.clone()
        }
    } else {
        p.name().to_string()
    };
    let avatar_url = format!("https://crafthead.net/helm/{}", props.player.dashed_uuid());
    let session = status.as_ref().and_then(|s| s.session.as_ref());
    let online = session.map(|s| s.online).unwrap_or(false);
    let level = network_level(p.network_exp.unwrap_or(0.0));
    let first_login = p.first_login.unwrap_or(0);
    let last_login = p.last_login.unwrap_or(0);
    let days_first = days_since(first_login, now);

    // 英雄横幅
    let mut hero_meta: Vec<Html> = vec![
        html! { <span>{format!("Network Level {:.2}", level)}</span> },
        html! { <span>{format!("成就点数 {}", common::format_num(p.achievement_points.unwrap_or(0) as f64))}</span> },
        html! { <span>{format!("首次登录 {}", format_date(first_login))}</span> },
        html! { <span>{format!("最近登录 {}", format_date(last_login))}</span> },
        html! { <span>{format!("游戏时长 {}", playtime_hours(p.time_playing.unwrap_or(0.0)))}</span> },
        html! { <span class="mono">{props.player.undashed_uuid()}</span> },
    ];
    if online {
        if let Some(s) = session {
            let mut parts = Vec::new();
            if let Some(gt) = s.game_type.as_deref().filter(|v| !v.is_empty()) {
                parts.push(common::game_name(gt));
            }
            if let Some(mode) = s.mode.as_deref().filter(|v| !v.is_empty()) {
                parts.push(common::title_case(mode));
            }
            if let Some(map) = s.map.as_deref().filter(|v| !v.is_empty()) {
                parts.push(common::clean(map));
            }
            if !parts.is_empty() {
                hero_meta.push(html! {
                    <span style="color:var(--success)">{format!("当前：{}", parts.join(" · "))}</span>
                });
            }
        }
    }

    let social = social_links(p.social_media.as_ref());
    let social_row = if social.is_empty() {
        html! {}
    } else {
        let links: Vec<Html> = social
            .into_iter()
            .map(|(label, href)| {
                if href.is_empty() {
                    common::pill(&label, "")
                } else {
                    html! {
                        <a class="pill" href={href} target="_blank" rel="noopener noreferrer">
                            { label }
                        </a>
                    }
                }
            })
            .collect();
        html! { <div class="btn-row" style="margin-top:10px">{ for links }</div> }
    };

    nodes.push(html! {
        <div class="hero">
            <div class="hero-banner"></div>
            <img class="hero-avatar" src={avatar_url} alt={display_name.clone()} />
            <div class="hero-info">
                <div class="hero-title">
                    { display_name }
                    { common::rank_badge(p.effective_rank()) }
                    <span class={if online { "badge badge-online" } else { "badge badge-offline" }}>
                        { if online { "在线" } else { "离线" } }
                    </span>
                </div>
                <div class="hero-meta">{ for hero_meta }</div>
                { social_row }
            </div>
            <div class="hero-actions">
                <button class="btn btn-primary" onclick={on_skyblock}>{"查看 SkyBlock 数据"}</button>
                <button class="btn btn-ghost" onclick={on_copy}>
                    { if *copied { "已复制 UUID" } else { "复制玩家 UUID" } }
                </button>
            </div>
        </div>
    });

    // KPI 条
    let recent_count = recent.as_ref().map(|r| r.games.len()).unwrap_or(0);
    let kpis = vec![
        common::kpi(
            "Network Level",
            format!("{:.2}", level),
            format!("经验 {}", common::format_num(p.network_exp.unwrap_or(0.0))),
        ),
        common::kpi(
            "成就点数",
            common::format_num(p.achievement_points.unwrap_or(0) as f64),
            "Hypixel 成就总分".to_string(),
        ),
        common::kpi(
            "游戏时长",
            playtime_hours(p.time_playing.unwrap_or(0.0)),
            "累计在线时长".to_string(),
        ),
        common::kpi(
            "首次登录距今天数",
            common::format_num(days_first as f64),
            format_date(first_login),
        ),
        common::kpi(
            "最近游戏数",
            recent_count.to_string(),
            "来自 recentgames 接口".to_string(),
        ),
        common::kpi(
            "已解锁小游戏数",
            p.stats.len().to_string(),
            "player.stats 条目数".to_string(),
        ),
    ];
    nodes.push(html! { <div class="kpi-grid">{ for kpis }</div> });

    // 状态 / 最近游戏的受限提示（不影响主体显示）
    if let Some(err) = (*status_error).as_ref() {
        nodes.push(common::alert("warn", "在线状态暂不可用", err));
    }

    // 小游戏统计与胜场 / 击杀分布图
    let game_stats = parse_game_stats(&p.stats);
    nodes.push(common::section_title(
        "游戏统计",
        &format!("共 {} 个有记录的小游戏", game_stats.len()),
    ));

    if game_stats.is_empty() {
        nodes.push(common::card(
            "小游戏统计",
            vec![common::empty_state(
                "暂无小游戏数据",
                "该玩家尚未记录小游戏战绩。",
            )],
        ));
    } else {
        let chart_items: Vec<(String, f64)> = game_stats
            .iter()
            .take(8)
            .map(|g| (g.name.clone(), g.chart_value))
            .collect();
        nodes.push(common::card(
            "主要小游戏胜场 / 击杀分布（前 8）",
            vec![
                html! {
                    <div class="chart">
                        { common::bar_chart_svg(&chart_items, 680.0, 260.0) }
                    </div>
                },
                html! {
                    <div class="chart-legend">
                        <span class="chart-legend-item">{"按胜场优先、其次击杀排序"}</span>
                    </div>
                },
            ],
        ));

        let limit = if *show_all {
            game_stats.len()
        } else {
            12.min(game_stats.len())
        };
        let cards: Vec<Html> = game_stats.iter().take(limit).map(game_card).collect();
        nodes.push(html! {
            <div class="grid">{ for cards }</div>
        });
        if game_stats.len() > 12 {
            nodes.push(html! {
                <div class="btn-row" style="justify-content:center;margin-bottom:16px">
                    <button class="btn btn-ghost" onclick={on_toggle_all}>
                        { if *show_all { "收起" } else { "展开全部" } }
                    </button>
                </div>
            });
        }
    }

    // 最近游戏
    let mut recent_children: Vec<Html> = Vec::new();
    if let Some(err) = (*recent_error).as_ref() {
        recent_children.push(common::alert("warn", "最近游戏接口受限", err));
    }
    match recent.as_ref() {
        Some(resp) if !resp.games.is_empty() => {
            let rows: Vec<Html> = resp
                .games
                .iter()
                .take(12)
                .map(|g| {
                    let mut details = Vec::new();
                    if let Some(mode) = g.mode.as_deref().filter(|v| !v.is_empty()) {
                        details.push(format!("模式：{}", common::title_case(mode)));
                    }
                    if let Some(map) = g.map.as_deref().filter(|v| !v.is_empty()) {
                        details.push(format!("地图：{}", common::clean(map)));
                    }
                    html! {
                        <div class="bar-row" style="margin:10px 0">
                            <span title={common::game_name(&g.game_type)}>{ common::game_name(&g.game_type) }</span>
                            <span class="muted">{details.join(" · ")}</span>
                            <span class="num">{relative_time(g.date, now)}</span>
                        </div>
                    }
                })
                .collect();
            recent_children.push(html! { <div>{ for rows }</div> });
        }
        Some(_) => {
            recent_children.push(common::empty_state(
                "暂无最近游戏记录",
                "近期没有可显示的对局。",
            ));
        }
        None if recent_error.is_none() && has_key => {
            recent_children.push(common::loading("正在加载最近游戏…"));
        }
        None => {}
    }
    nodes.push(common::card("最近游戏", recent_children));

    // 成就亮点
    let (group_totals, highlights) = achievement_highlights(&p.achievements);
    let mut ach_children: Vec<Html> = Vec::new();
    let group_max = group_totals
        .iter()
        .map(|(_, v)| *v as f64)
        .fold(0.0_f64, f64::max)
        .max(1.0);
    for (label, total) in &group_totals {
        ach_children.push(common::bar(
            label,
            *total as f64,
            group_max,
            &common::format_num(*total as f64),
        ));
    }
    if !highlights.is_empty() {
        ach_children.push(html! { <hr class="divider" /> });
        let top_max = highlights
            .iter()
            .map(|(_, v)| *v as f64)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        for (label, value) in &highlights {
            ach_children.push(common::progress_row(
                label,
                *value as f64 / top_max,
                &common::format_num(*value as f64),
            ));
        }
    } else {
        ach_children.push(common::empty_state(
            "暂无成就数据",
            "该玩家尚未解锁可展示的成就。",
        ));
    }
    nodes.push(common::card("成就亮点（前 8 项）", ach_children));

    nodes.push(common::alert(
        "info",
        "免责与 API 提示",
        "本项目为非官方社区工具，与 Hypixel 无隶属关系；数据来自 Hypixel Public API，可能存在延迟或接口访问限制。",
    ));

    html! { for nodes }
}
