//! Root Yew application: routing, settings, search and section composition.

use crate::api::{self, RateLimit};
use crate::components::header::Header;
use crate::state::{self, parse_route, DataSource, Route, Section, Settings, Theme};
use crate::views::compare::CompareView;
use crate::views::guild::GuildView;
use crate::views::market::MarketView;
use crate::views::player::PlayerView;
use crate::views::server::ServerView;
use crate::views::skyblock::SkyblockView;
use hypixel_core::models::PlayerUuid;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use yew::prelude::*;

const SUGGESTED_PLAYERS: &[(&str, &str)] = &[
    ("Technoblade", "PIG§b+++ / 传奇玩家"),
    ("Refraction", "SkyBlock 内容创作者"),
    ("YangtzeDelta", "SkyBlock 高阶档案示例"),
    ("hypixel", "Hypixel 官方账号"),
];

#[function_component]
pub fn App() -> Html {
    let settings = use_state(Settings::load);
    let route = use_state(parse_route);
    let search_value = use_state(String::new);
    let current_player = use_state(|| None::<PlayerUuid>);
    let resolve_error = use_state(|| None::<String>);
    let rate_limit = use_state(RateLimit::default);
    let refresh_tick = use_state(|| 0u32);
    let hash_listener = use_mut_ref(|| None::<Closure<dyn FnMut()>>);

    // Apply theme once on startup
    {
        let theme = settings.theme;
        use_effect_with((), move |_| {
            state::apply_theme(theme);
            || ()
        });
    }

    // Navigate when URL hash changes (back/forward or external link)
    {
        let route_setter = route.setter();
        let player_setter = current_player.setter();
        let search_setter = search_value.setter();
        use_effect_with((), move |_| {
            let handler = Closure::<dyn FnMut()>::wrap(Box::new(move || {
                let next = parse_route();
                if let Some(name) = next.player.clone() {
                    search_setter.set(name.clone());
                    let setter = player_setter.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        match api::resolve_player(&name).await {
                            Ok(p) => setter.set(Some(p)),
                            Err(e) => state::console_log(&format!("resolve_player: {}", e)),
                        }
                    });
                }
                route_setter.set(next);
            }));
            if let Some(window) = web_sys::window() {
                let _ = window
                    .add_event_listener_with_callback("hashchange", handler.as_ref().unchecked_ref());
            }
            *hash_listener.borrow_mut() = Some(handler);
            || ()
        });
    }

    // Resolve initial player from URL hash
    {
        let initial_route = (*route).clone();
        let setter = current_player.setter();
        let search_setter = search_value.setter();
        use_effect_with((), move |_| {
            if let Some(name) = initial_route.player.clone() {
                search_setter.set(name.clone());
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(p) = api::resolve_player(&name).await {
                        setter.set(Some(p));
                    }
                });
            }
            || ()
        });
    }

    let navigate = {
        let route = route.clone();
        let settings = settings.clone();
        Callback::from(move |section: Section| {
            let mut next = (*route).clone();
            next.section = section;
            let hash = next.hash();
            state::set_location_hash(&hash);
            route.set(next);
            let _ = &settings;
        })
    };

    let on_search_submit = {
        let current_player = current_player.clone();
        let resolve_error = resolve_error.clone();
        let search_value = search_value.clone();
        let route = route.clone();
        let settings = settings.clone();
        Callback::from(move |query: String| {
            let query = query.trim().to_string();
            if query.is_empty() {
                return;
            }
            resolve_error.set(None);
            search_value.set(query.clone());
            let p_setter = current_player.setter();
            let r_setter = route.setter();
            let err_setter = resolve_error.setter();
            let section = route.section;
            wasm_bindgen_futures::spawn_local(async move {
                match api::resolve_player(&query).await {
                    Ok(player) => {
                        let display = if player.username.is_empty() {
                            player.dashed_uuid()
                        } else {
                            player.username.clone()
                        };
                        p_setter.set(Some(player));
                        let next = Route {
                            section,
                            player: Some(display),
                            profile: None,
                        };
                        state::set_location_hash(&next.hash());
                        r_setter.set(next);
                    }
                    Err(err) => err_setter.set(Some(err.message)),
                }
            });
            let _ = &settings;
        })
    };

    let on_api_key_change = {
        let settings = settings.clone();
        Callback::from(move |key: String| {
            let mut next = (*settings).clone();
            next.api_key = key;
            next.save();
            settings.set(next);
        })
    };

    let on_clear_key = {
        let settings = settings.clone();
        Callback::from(move |_| {
            let mut next = (*settings).clone();
            next.clear_key();
            next.api_key.clear();
            next.save();
            settings.set(next);
        })
    };

    let on_toggle_remember = {
        let settings = settings.clone();
        Callback::from(move |remember: bool| {
            let mut next = (*settings).clone();
            next.remember_key = remember;
            next.save();
            settings.set(next);
        })
    };

    let on_toggle_theme = {
        let settings = settings.clone();
        Callback::from(move |_| {
            let mut next = (*settings).clone();
            next.theme = match next.theme {
                Theme::Dark => Theme::Light,
                Theme::Light => Theme::Dark,
            };
            next.save();
            settings.set(next);
        })
    };

    let on_data_source_change = {
        let settings = settings.clone();
        let refresh_tick = refresh_tick.clone();
        Callback::from(move |data_source: DataSource| {
            let mut next = (*settings).clone();
            next.data_source = data_source;
            next.save();
            api::clear_cache();
            refresh_tick.set(*refresh_tick + 1);
            settings.set(next);
        })
    };

    let on_refresh = {
        let refresh_tick = refresh_tick.clone();
        Callback::from(move |_| {
            api::clear_cache();
            refresh_tick.set(*refresh_tick + 1);
        })
    };

    let poll_rate = {
        let rate_limit = rate_limit.clone();
        Callback::from(move |_| {
            rate_limit.set(api::rate_limit());
        })
    };

    // Keep rate limit display fresh after async requests finish
    {
        let rate_limit = rate_limit.clone();
        let poll = poll_rate.clone();
        use_effect_with((*refresh_tick, (*route).clone(), (*current_player).clone()), move |_| {
            let setter = rate_limit.setter();
            let p = poll.clone();
            let handle = gloo_timers::callback::Interval::new(1500, move || {
                setter.set(api::rate_limit());
            });
            p.emit(());
            move || drop(handle)
        });
    }

    let header = html! {
        <Header
            section={route.section}
            api_key={settings.api_key.clone()}
            rate_limit={(*rate_limit).clone()}
            search_value={(*search_value).clone()}
            on_navigate={navigate.clone()}
            data_source={settings.data_source}
            on_data_source_change={on_data_source_change.clone()}
            on_api_key_change={on_api_key_change}
            on_clear_key={on_clear_key}
            on_toggle_remember={on_toggle_remember}
            on_toggle_theme={on_toggle_theme}
            on_search_submit={on_search_submit.clone()}
            on_refresh={on_refresh}
        />
    };

    let key = refresh_tick.to_string();
    let body = if route.section == Section::Market {
        html! { <MarketView key={key.clone()} /> }
    } else if route.section == Section::Server {
        html! { <ServerView key={key.clone()} /> }
    } else if settings.data_source == DataSource::ThirdParty
        && matches!(
            route.section,
            Section::Player | Section::SkyBlock | Section::Guild | Section::Compare
        )
    {
        third_party_limited_view(&on_data_source_change)
    } else if route.section == Section::Compare {
        html! { <CompareView key={key.clone()} api_key={settings.api_key.clone()} /> }
    } else if let Some(err) = (*resolve_error).as_ref() {
        html! {
            <div class="container">
                { crate::components::common::alert("error", "无法解析玩家", err) }
            </div>
        }
    } else if route.player.is_some() && current_player.is_none() {
        html! {
            <div class="container">
                { crate::components::common::loading("正在解析玩家 UUID...") }
            </div>
        }
    } else if let Some(player) = (*current_player).clone() {
        if route.section == Section::Player {
            html! {
                <PlayerView key={key.clone()} player={player} api_key={settings.api_key.clone()} />
            }
        } else if route.section == Section::SkyBlock {
            html! {
                <SkyblockView
                    key={key.clone()}
                    player={player}
                    api_key={settings.api_key.clone()}
                    profile_hint={route.profile.clone()}
                />
            }
        } else if route.section == Section::Guild {
            html! {
                <GuildView key={key} player={player} api_key={settings.api_key.clone()} />
            }
        } else {
            welcome_view(&navigate, &on_search_submit, &settings.api_key, settings.data_source)
        }
    } else if route.section == Section::SkyBlock || route.section == Section::Guild {
        player_prompt_view(&on_search_submit)
    } else {
        welcome_view(&navigate, &on_search_submit, &settings.api_key, settings.data_source)
    };

    html! {
        <div class="app-shell">
            { header }
            <main>
                { body }
            </main>
            <footer class="footer">
                <div class="container">
                    <span>{ "Hypixel 数据终端 · 纯 Rust / WebAssembly 构建 · 非官方项目，与 Hypixel Networks 无关联" }</span>
                    <span class="muted">
                        { if settings.data_source == DataSource::ThirdParty {
                            "第三方数据来源：sky.coflnet.com / api.mcsrvstat.us（非官方，请自行甄别可靠性）"
                        } else {
                            "数据来源：api.hypixel.net · 玩家密钥仅保存在本地浏览器"
                        } }
                    </span>
                </div>
            </footer>
        </div>
    }
}

fn third_party_limited_view(on_data_source_change: &Callback<DataSource>) -> Html {
    let back_to_official = {
        let cb = on_data_source_change.clone();
        Callback::from(move |_| cb.emit(DataSource::Official))
    };

    html! {
        <div class="container">
            { crate::components::common::alert("warn", "第三方数据源当前覆盖范围有限",
                "第三方数据源当前仅覆盖「玩家名检索、市场行情（Coflnet 拍卖/市长）与服务器在线人数（mcsrvstat）」，可前往顶部「◉ 市场行情」与「▤ 服务器」查看。") }
            <div class="card">
                <div class="card-body">
                    <p>{ "完整 SkyBlock 档案、玩家战绩、公会与净值对比仍需切换回官方 Hypixel API 并填写你自己的 Key。" }</p>
                    <p class="datasource-note" style="margin-top: 10px;">
                        { "此数据来自于其它网站，请自行甄别可靠性；数据可能存在延迟、缺失或与官方不一致，本站不保证准确性。第三方提供方为 " }
                        <a href="https://sky.coflnet.com" target="_blank" rel="noopener noreferrer">{ "sky.coflnet.com" }</a>
                        { " 与 " }
                        <a href="https://api.mcsrvstat.us" target="_blank" rel="noopener noreferrer">{ "api.mcsrvstat.us" }</a>
                        { "。" }
                    </p>
                    <div class="btn-row" style="margin-top: 14px;">
                        <button
                            type="button"
                            class="btn btn-primary"
                            onclick={back_to_official}
                        >
                            { "切换回官方 API" }
                        </button>
                    </div>
                </div>
            </div>
        </div>
    }
}

fn player_prompt_view(on_search: &Callback<String>) -> Html {
    let suggestions = SUGGESTED_PLAYERS
        .iter()
        .map(|(name, desc)| {
            let name_owned = (*name).to_string();
            let n = name_owned.clone();
            let cb = on_search.clone();
            html! {
                <button class="profile-chip" onclick={Callback::from(move |_| cb.emit(n.clone()))}>
                    <strong>{ name_owned }</strong>
                    <span class="muted">{ " · " } { *desc }</span>
                </button>
            }
        })
        .collect::<Vec<Html>>();

    html! {
        <div class="container">
            { crate::components::common::alert("info", "请先搜索玩家", "在顶部搜索框输入玩家名或 UUID，即可查看该玩家的 SkyBlock 档案、装备、技能与公会数据。也可以点击下方快捷玩家。") }
            <div class="profile-switcher">
                { for suggestions }
            </div>
        </div>
    }
}

fn welcome_view(
    navigate: &Callback<Section>,
    on_search: &Callback<String>,
    api_key: &str,
    data_source: DataSource,
) -> Html {
    let cards = vec![
        ("◈", "玩家总览", "Network 等级、成就、游戏时长、在线状态与各小游戏战绩"),
        ("✦", "SkyBlock 分区", "档案切换、技能 / Slayer / 地牢 / 装备背包 NBT / 宠物 / 收藏 / 估算净值"),
        ("⚑", "公会档案", "公会经验趋势、成员贡献排行与周活跃度"),
        ("◉", "市场行情", "Bazaar 实时买卖价差与全服拍卖行检索"),
        ("▤", "服务器状态", "在线人数分布、Watchdog 封禁统计与 SkyBlock 更新公告"),
        ("⇄", "双玩家对比", "并排对比净值、技能、地牢与 Slayer 等核心指标"),
    ]
    .into_iter()
    .map(|(icon, title, desc)| {
        html! {
            <div class="card">
                <div class="card-header">
                    <span class="card-title">{ icon } { " " } { title }</span>
                </div>
                <div class="card-body">
                    <p class="muted">{ desc }</p>
                </div>
            </div>
        }
    })
    .collect::<Vec<Html>>();

    let suggestions = SUGGESTED_PLAYERS
        .iter()
        .map(|(name, desc)| {
            let name_owned = (*name).to_string();
            let n = name_owned.clone();
            let cb = on_search.clone();
            html! {
                <button class="profile-chip" onclick={Callback::from(move |_| cb.emit(n.clone()))}>
                    <strong>{ name_owned }</strong>
                    <span class="muted">{ " · " } { *desc }</span>
                </button>
            }
        })
        .collect::<Vec<Html>>();

    let key_hint = if data_source == DataSource::ThirdParty {
        html! {
            <>
                { crate::components::common::alert("warn", "当前使用第三方数据源",
                    "第三方模式仅覆盖玩家名检索、市场行情（Coflnet 拍卖/市长）与服务器在线人数（mcsrvstat），无需 Hypixel API Key。完整 SkyBlock 档案、玩家战绩、公会与净值对比仍需切换回官方 Hypixel API 并填写你自己的 Key。") }
                <div class="datasource-note" style="margin: -4px 0 12px;">
                    { "此数据来自于其它网站，请自行甄别可靠性；数据可能存在延迟、缺失或与官方不一致，本站不保证准确性。第三方提供方为 " }
                    <a href="https://sky.coflnet.com" target="_blank" rel="noopener noreferrer">{ "sky.coflnet.com" }</a>
                    { " 与 " }
                    <a href="https://api.mcsrvstat.us" target="_blank" rel="noopener noreferrer">{ "api.mcsrvstat.us" }</a>
                    { "。" }
                </div>
            </>
        }
    } else if api_key.trim().is_empty() {
        html! {
            { crate::components::common::alert("warn", "请先填写你的 Hypixel API Key",
                "在顶部输入框粘贴从 hypixel.net/settings → API Settings 创建的密钥。密钥仅保存在你的浏览器本地，查询时直接发送给 api.hypixel.net，不会经过任何第三方服务器。") }
        }
    } else {
        html! {}
    };

    let goto_skyblock = {
        let c = navigate.clone();
        Callback::from(move |_| c.emit(Section::SkyBlock))
    };
    let goto_market = {
        let c = navigate.clone();
        Callback::from(move |_| c.emit(Section::Market))
    };

    html! {
        <div class="container">
            <section class="hero">
                <div class="hero-avatar brand-mark">{ "H" }</div>
                <div class="hero-info">
                    <div class="hero-title">{ "Hypixel 数据终端" }</div>
                    <div class="hero-meta">
                        { "基于 api.hypixel.net 的玩家与 SkyBlock 数据分析平台 · 100% Rust → WebAssembly" }
                    </div>
                    <div class="btn-row">
                        <button class="btn btn-primary" onclick={goto_skyblock}>{ "✦ 进入 SkyBlock 分区" }</button>
                        <button class="btn btn-ghost" onclick={goto_market}>
                            { if data_source == DataSource::ThirdParty {
                                "◉ 查看第三方市场行情"
                            } else {
                                "◉ 查看市场行情（免 Key）"
                            } }
                        </button>
                    </div>
                </div>
            </section>

            { key_hint }

            { crate::components::common::section_title("试试这些玩家", "输入玩家名或 UUID，也可以点击快捷入口") }
            <div class="profile-switcher">
                { for suggestions }
            </div>

            { crate::components::common::section_title("功能模块", "对标 SkyCrypt / EliteAPI 的完整数据视图") }
            <div class="grid grid-3">
                { for cards }
            </div>
        </div>
    }
}

pub fn mount() {
    yew::Renderer::<App>::new().render();
}

// Keep Rc import used for future shared context without warnings
#[allow(dead_code)]
type _Shared = Rc<()>;
