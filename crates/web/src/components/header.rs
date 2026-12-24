//! 顶栏、搜索框、API Key 管理条与分区导航。

use web_sys::{HtmlInputElement, HtmlSelectElement};
use yew::events::{Event, InputEvent, KeyboardEvent};
use yew::prelude::*;

use crate::api::RateLimit;
use crate::state::{DataSource, Section};

// RateLimit 定义于 crate::api，此处补充 PartialEq 以便 HeaderProps 可派生 PartialEq。
impl PartialEq for RateLimit {
    fn eq(&self, other: &Self) -> bool {
        self.limit == other.limit && self.remaining == other.remaining && self.reset == other.reset
    }
}

const SECTIONS: [Section; 6] = [
    Section::Player,
    Section::SkyBlock,
    Section::Guild,
    Section::Market,
    Section::Server,
    Section::Compare,
];

#[derive(Properties, PartialEq)]
pub struct HeaderProps {
    pub section: crate::state::Section,
    pub api_key: String,
    pub rate_limit: crate::api::RateLimit,
    pub search_value: String,
    pub on_navigate: Callback<crate::state::Section>,
    pub data_source: crate::state::DataSource,
    pub on_data_source_change: Callback<crate::state::DataSource>,
    pub on_api_key_change: Callback<String>,
    pub on_clear_key: Callback<()>,
    pub on_toggle_remember: Callback<bool>,
    pub on_toggle_theme: Callback<()>,
    pub on_search_submit: Callback<String>,
    pub on_refresh: Callback<()>,
}

#[function_component]
pub fn Header(props: &HeaderProps) -> Html {
    let search_text = use_state(|| props.search_value.clone());
    {
        let search_text = search_text.clone();
        let incoming = props.search_value.clone();
        use_effect_with(incoming, move |value: &String| {
            search_text.set(value.clone());
            || ()
        });
    }
    let show_key = use_state(|| false);
    let remember = use_state(|| false);
    let select_ref = use_node_ref();
    {
        let select_ref = select_ref.clone();
        let ds = props.data_source;
        use_effect_with(ds, move |_| {
            if let Some(el) = select_ref.cast::<HtmlSelectElement>() {
                el.set_value(ds.as_str());
            }
            || ()
        });
    }

    let on_search_input = {
        let search_text = search_text.clone();
        Callback::from(move |e: InputEvent| {
            let value = e.target_unchecked_into::<HtmlInputElement>().value();
            search_text.set(value);
        })
    };
    let on_search_keydown = {
        let search_text = search_text.clone();
        let submit = props.on_search_submit.clone();
        Callback::from(move |e: KeyboardEvent| {
            if e.key() == "Enter" {
                submit.emit((*search_text).trim().to_string());
            }
        })
    };
    let on_search_click = {
        let search_text = search_text.clone();
        let submit = props.on_search_submit.clone();
        Callback::from(move |_| submit.emit((*search_text).trim().to_string()))
    };

    let on_key_input = {
        let on_api_key_change = props.on_api_key_change.clone();
        Callback::from(move |e: InputEvent| {
            let value = e.target_unchecked_into::<HtmlInputElement>().value();
            on_api_key_change.emit(value);
        })
    };
    let on_toggle_show_key = {
        let show_key = show_key.clone();
        Callback::from(move |_| show_key.set(!*show_key))
    };
    let on_remember_change = {
        let remember = remember.clone();
        let on_toggle_remember = props.on_toggle_remember.clone();
        Callback::from(move |e: Event| {
            let checked = e.target_unchecked_into::<HtmlInputElement>().checked();
            remember.set(checked);
            on_toggle_remember.emit(checked);
        })
    };
    let on_clear_key = {
        let cb = props.on_clear_key.clone();
        Callback::from(move |_| cb.emit(()))
    };
    let on_toggle_theme = {
        let cb = props.on_toggle_theme.clone();
        Callback::from(move |_| cb.emit(()))
    };
    let on_refresh = {
        let cb = props.on_refresh.clone();
        Callback::from(move |_| cb.emit(()))
    };
    let on_brand_click = {
        let cb = props.on_navigate.clone();
        Callback::from(move |_| cb.emit(Section::Player))
    };
    let on_data_source_select = {
        let cb = props.on_data_source_change.clone();
        Callback::from(move |e: Event| {
            let value = e.target_unchecked_into::<HtmlSelectElement>().value();
            cb.emit(DataSource::from_str(&value));
        })
    };
    let on_back_to_official = {
        let cb = props.on_data_source_change.clone();
        Callback::from(move |_| cb.emit(DataSource::Official))
    };

    let is_third_party = props.data_source == DataSource::ThirdParty;
    let has_key = !props.api_key.trim().is_empty();
    let status_cls = if is_third_party || has_key {
        "apikey-status status-ok"
    } else {
        "apikey-status status-warn"
    };
    let status_text = if is_third_party {
        "第三方模式"
    } else if has_key {
        "已配置"
    } else {
        "未配置"
    };

    let rate_text = if is_third_party {
        "第三方数据".to_string()
    } else {
        match (props.rate_limit.remaining, props.rate_limit.limit) {
            (Some(rem), Some(lim)) => format!("配额 {}/{}", rem, lim),
            (Some(rem), None) => format!("剩余配额 {}", rem),
            _ => "配额 —".to_string(),
        }
    };
    let rate_cls = if is_third_party {
        "apikey-status"
    } else {
        match props.rate_limit.remaining {
            Some(rem) if rem <= 10 => "apikey-status status-err",
            Some(rem) if rem <= 30 => "apikey-status status-warn",
            _ => "apikey-status",
        }
    };

    let nav_items: Vec<Html> = SECTIONS
        .iter()
        .map(|&sec| {
            let on_navigate = props.on_navigate.clone();
            let cls = if props.section == sec {
                "nav-tab active"
            } else {
                "nav-tab"
            };
            html! {
                <button
                    type="button"
                    class={cls}
                    onclick={Callback::from(move |_| on_navigate.emit(sec))}
                >
                    { format!("{} {}", sec.icon(), sec.label()) }
                </button>
            }
        })
        .collect();

    html! {
        <>
            <header class="topbar">
                <div class="container">
                    <button
                        type="button"
                        class="brand"
                        style="border: 0; background: transparent; padding: 0; cursor: pointer;"
                        onclick={on_brand_click}
                    >
                        <span class="brand-mark"></span>
                        <span class="brand-text">
                            <span>{ "Hypixel 数据终端" }</span>
                            <small>{ "SkyBlock 观测站" }</small>
                        </span>
                    </button>

                    <div class="search-box">
                        <span class="muted">{ "⌕" }</span>
                        <input
                            class="search-input"
                            type="text"
                            value={(*search_text).clone()}
                            placeholder="输入玩家名或 UUID，例如 Technoblade"
                            oninput={on_search_input}
                            onkeydown={on_search_keydown}
                        />
                        <button
                            type="button"
                            class="btn btn-primary btn-sm"
                            onclick={on_search_click}
                        >
                            { "查询" }
                        </button>
                    </div>

                    <div class="btn-row">
                        <button
                            type="button"
                            class="btn btn-ghost"
                            title="切换明暗主题"
                            onclick={on_toggle_theme}
                        >
                            { "◐ 主题" }
                        </button>
                        <button
                            type="button"
                            class="btn btn-ghost"
                            title="刷新当前数据"
                            onclick={on_refresh}
                        >
                            { "↻ 刷新" }
                        </button>
                    </div>
                </div>
            </header>

            <div class="container">
                <div class="apikey-bar" style="margin-top: 14px;">
                    <span class={status_cls}>
                        <span class="status-dot"></span>
                        { status_text }
                    </span>
                    <select
                        ref={select_ref}
                        class="datasource-select"
                        value={props.data_source.as_str()}
                        onchange={on_data_source_select}
                    >
                        <option value="official" selected={props.data_source == DataSource::Official}>{ "官方 Hypixel API（api.hypixel.net，需自己的 Key）" }</option>
                        <option value="third_party" selected={props.data_source == DataSource::ThirdParty}>{ "第三方 API（Coflnet，免 Key）" }</option>
                    </select>
                    { if is_third_party {
                        html! {
                            <span class="apikey-status status-ok">
                                <span class="status-dot"></span>
                                { "第三方模式无需 Hypixel API Key" }
                            </span>
                        }
                    } else {
                        html! {
                            <>
                                <input
                                    class="apikey-input"
                                    type={if *show_key { "text" } else { "password" }}
                                    value={props.api_key.clone()}
                                    placeholder="输入 Hypixel API Key（在 hypixel.net/settings 生成）"
                                    oninput={on_key_input}
                                />
                                <button
                                    type="button"
                                    class="key-toggle"
                                    onclick={on_toggle_show_key}
                                >
                                    { if *show_key { "隐藏" } else { "显示" } }
                                </button>
                                <label class="apikey-status" style="cursor: pointer;">
                                    <input
                                        type="checkbox"
                                        checked={*remember}
                                        onchange={on_remember_change}
                                    />
                                    { "记住我" }
                                </label>
                                <button
                                    type="button"
                                    class="btn btn-danger btn-sm"
                                    onclick={on_clear_key}
                                >
                                    { "清空密钥" }
                                </button>
                            </>
                        }
                    } }
                    <span class={rate_cls}>{ rate_text }</span>
                    { if !is_third_party {
                        html! {
                            <div class="apikey-hint">
                                { "密钥仅保存在你的浏览器，直连 api.hypixel.net，不会上传到任何服务器。默认仅保存在本次会话（sessionStorage），勾选「记住我」后才会长期保存在本地。" }
                            </div>
                        }
                    } else {
                        html! {}
                    } }
                </div>

                { if is_third_party {
                    html! {
                        <div class="datasource-warn" role="alert">
                            <span aria-hidden="true">{ "⚠" }</span>
                            <div class="datasource-warn-body">
                                <strong>{ "此数据来自于其它网站，请自行甄别可靠性" }</strong>
                                <div>{ "第三方提供方为 Coflnet（sky.coflnet.com）与 api.mcsrvstat.us；数据可能存在延迟、缺失或与官方不一致，本站不保证准确性。" }</div>
                                <div>{ "完整 SkyBlock 档案、玩家战绩、公会与净值对比仍需切换回官方 Hypixel API 并填写你自己的 Key。" }</div>
                                <div class="datasource-note">
                                    { "查看第三方来源：" }
                                    <a href="https://sky.coflnet.com" target="_blank" rel="noopener noreferrer">{ "sky.coflnet.com" }</a>
                                    { " · " }
                                    <a href="https://api.mcsrvstat.us" target="_blank" rel="noopener noreferrer">{ "api.mcsrvstat.us" }</a>
                                </div>
                            </div>
                            <button
                                type="button"
                                class="btn btn-sm"
                                onclick={on_back_to_official}
                            >
                                { "切换回官方 API" }
                            </button>
                        </div>
                    }
                } else {
                    html! {}
                } }

                <nav class="nav-tabs">
                    { for nav_items }
                </nav>
            </div>
        </>
    }
}
