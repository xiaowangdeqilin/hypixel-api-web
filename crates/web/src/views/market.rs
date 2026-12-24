//! 市场行情视图：Coflnet 第三方拍卖/市长，以及 Bazaar 交易行与拍卖行（官方免 API Key）。

use crate::api;
use crate::components::common::{
    alert, clean, empty_state, format_num, format_time, kpi, loading, pill, rarity_class,
    section_title,
};
use crate::state::{DataSource, Settings};
use hypixel_core::models::{
    Auction, AuctionsResponse, BazaarProduct, BazaarResponse, CoflnetActiveAuction,
    CoflnetAuctionCount, CoflnetAuctionsPage, CoflnetMayorTerm,
};
use serde_json::Value;
use std::cmp::Ordering;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlInputElement, HtmlSelectElement};
use yew::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum MarketTab {
    CoflnetAuctions,
    CoflnetMayor,
    Bazaar,
    Auctions,
}

#[derive(Clone, Copy, PartialEq)]
enum CoflSort {
    Price,
    StartingBid,
    Ending,
    BinFirst,
}

impl CoflSort {
    fn from_str(s: &str) -> Self {
        match s {
            "startingBid" => Self::StartingBid,
            "ending" => Self::Ending,
            "bin" => Self::BinFirst,
            _ => Self::Price,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BzSort {
    SellPrice,
    BuyPrice,
    SellVolume,
    BuyVolume,
    Spread,
}

impl BzSort {
    fn from_str(s: &str) -> Self {
        match s {
            "buyPrice" => Self::BuyPrice,
            "sellVolume" => Self::SellVolume,
            "buyVolume" => Self::BuyVolume,
            "spread" => Self::Spread,
            _ => Self::SellPrice,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum AucSort {
    Price,
    Bids,
    Ending,
}

impl AucSort {
    fn from_str(s: &str) -> Self {
        match s {
            "bids" => Self::Bids,
            "ending" => Self::Ending,
            _ => Self::Price,
        }
    }
}

const BZ_PAGE_SIZE: usize = 30;
const COFL_PAGE_SIZE: usize = 60;
const COFLNET_WARN_TITLE: &str = "第三方数据源";
const COFLNET_WARN_BODY: &str = "此数据来自于其它网站（sky.coflnet.com），请自行甄别可靠性；可能存在延迟、缺失或与官方数据不一致。";

fn input_value(e: &InputEvent) -> Option<String> {
    e.target()
        .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
}

fn select_value(e: &Event) -> Option<String> {
    e.target()
        .and_then(|t| t.dyn_into::<HtmlSelectElement>().ok())
        .map(|s| s.value())
}

fn fmt_timestamp(ms: Option<i64>) -> String {
    match ms {
        Some(v) if v > 0 => js_sys::Date::new(&JsValue::from_f64(v as f64))
            .to_locale_string("zh-CN", &wasm_bindgen::JsValue::UNDEFINED)
            .as_string()
            .unwrap_or_else(|| "未知".to_string()),
        _ => "未知".to_string(),
    }
}

/// 截取第三方 ISO 时间字符串，避免过长撑破 KPI 卡片。
fn fmt_snapshot(s: Option<&str>) -> String {
    match s.map(|v| v.trim()).filter(|v| !v.is_empty()) {
        Some(v) => {
            let ms = js_sys::Date::parse(v);
            if !ms.is_nan() {
                let formatted = js_sys::Date::new(&JsValue::from_f64(ms))
                    .to_locale_string("zh-CN", &JsValue::UNDEFINED)
                    .as_string();
                if let Some(text) = formatted {
                    return text;
                }
            }
            let chars: Vec<char> = v.chars().collect();
            if chars.len() > 25 {
                format!("{}…", chars[..25].iter().collect::<String>())
            } else {
                v.to_string()
            }
        }
        None => "未知".to_string(),
    }
}

fn json_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(|x| x.as_str())
}

#[derive(Clone)]
struct BzRow {
    id: String,
    buy_price: f64,
    sell_price: f64,
    spread: f64,
    margin: f64,
    sell_volume: f64,
    buy_volume: f64,
    sell_orders: f64,
    buy_orders: f64,
}

fn bz_rows(resp: &BazaarResponse) -> Vec<BzRow> {
    resp.products
        .iter()
        .map(|(key, p): (&String, &BazaarProduct)| {
            let q = p.quick_status.as_ref();
            let buy_price = q.map(|x| x.buy_price).unwrap_or(0.0);
            let sell_price = q.map(|x| x.sell_price).unwrap_or(0.0);
            let spread = sell_price - buy_price;
            let margin = if buy_price > 0.0 {
                spread / buy_price * 100.0
            } else {
                0.0
            };
            BzRow {
                id: p.product_id.clone().unwrap_or_else(|| key.clone()),
                buy_price,
                sell_price,
                spread,
                margin,
                sell_volume: q.map(|x| x.sell_volume).unwrap_or(0.0),
                buy_volume: q.map(|x| x.buy_volume).unwrap_or(0.0),
                sell_orders: q.map(|x| x.sell_orders).unwrap_or(0.0),
                buy_orders: q.map(|x| x.buy_orders).unwrap_or(0.0),
            }
        })
        .collect()
}

fn auc_current_price(a: &Auction) -> f64 {
    a.current_price()
}

fn auc_bidder(a: &Auction) -> &str {
    a.bids
        .last()
        .and_then(|v| json_str(v, "bidder"))
        .filter(|s| !s.is_empty())
        .unwrap_or(a.auctioneer.as_str())
}

fn auc_rarity(a: &Auction) -> String {
    a.rarity
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or(a.tier.as_deref().filter(|s| !s.trim().is_empty()))
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| "COMMON".to_string())
}

fn cofl_current_price(a: &CoflnetActiveAuction) -> f64 {
    if a.highest_bid_amount > 0.0 {
        a.highest_bid_amount
    } else {
        a.starting_bid
    }
}

/// Coflnet 的 start/end 可能是毫秒时间戳字符串，也可能是 ISO 时间字符串。
fn cofl_end_ms(a: &CoflnetActiveAuction) -> i64 {
    a.end
        .as_deref()
        .and_then(|s| {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            if let Ok(ms) = trimmed.parse::<i64>() {
                return Some(ms);
            }
            let parsed = js_sys::Date::parse(trimmed);
            if parsed.is_finite() && parsed > 0.0 {
                Some(parsed as i64)
            } else {
                None
            }
        })
        .unwrap_or(0)
}

/// 结束时间升序排序键：未知时间排在最后。
fn cofl_end_key(a: &CoflnetActiveAuction) -> (bool, i64) {
    let end = cofl_end_ms(a);
    (end <= 0, end)
}

fn cofl_matches(a: &CoflnetActiveAuction, keyword: &str) -> bool {
    if keyword.is_empty() {
        return true;
    }
    clean(&a.item_name).to_lowercase().contains(keyword)
        || a.tag.to_lowercase().contains(keyword)
        || clean(&a.player_name).to_lowercase().contains(keyword)
        || a.auctioneer_id.to_lowercase().contains(keyword)
}

fn cofl_tier(tier: &str) -> String {
    if tier.trim().is_empty() {
        "COMMON".to_string()
    } else {
        tier.to_ascii_uppercase()
    }
}

#[function_component]
pub fn MarketView() -> Html {
    let data_source = Settings::load().data_source;
    let third_party = data_source == DataSource::ThirdParty;
    let tab = use_state(|| {
        if third_party {
            MarketTab::CoflnetAuctions
        } else {
            MarketTab::Bazaar
        }
    });

    // Coflnet 拍卖（第三方）状态
    let cofl_page = use_state(|| Option::<CoflnetAuctionsPage>::None);
    let cofl_count = use_state(|| Option::<CoflnetAuctionCount>::None);
    let cofl_loading = use_state(|| false);
    let cofl_error = use_state(|| Option::<String>::None);
    let cofl_page_idx = use_state(|| 0usize);
    let cofl_query = use_state(|| String::new());
    let cofl_sort = use_state(|| CoflSort::Price);

    // Coflnet 市长（第三方）状态
    let mayor_terms = use_state(|| Option::<Vec<CoflnetMayorTerm>>::None);
    let mayor_loading = use_state(|| false);
    let mayor_error = use_state(|| Option::<String>::None);

    // Bazaar 状态
    let bazaar = use_state(|| Option::<BazaarResponse>::None);
    let bz_loading = use_state(|| true);
    let bz_error = use_state(|| Option::<String>::None);
    let bz_query = use_state(|| String::new());
    let bz_sort = use_state(|| BzSort::SellPrice);
    let bz_page = use_state(|| 0usize);

    // 拍卖行状态
    let auctions = use_state(|| Option::<AuctionsResponse>::None);
    let auc_loading = use_state(|| false);
    let auc_error = use_state(|| Option::<String>::None);
    let auc_page = use_state(|| 0i64);
    let auc_query = use_state(|| String::new());
    let auc_sort = use_state(|| AucSort::Price);

    // Coflnet 活跃拍卖 + 全服数量并行请求（第三方模式）
    {
        let cofl_page = cofl_page.clone();
        let cofl_count = cofl_count.clone();
        let cofl_loading = cofl_loading.clone();
        let cofl_error = cofl_error.clone();
        let tab = tab.clone();
        use_effect_with(
            ((*tab).clone(), (*cofl_page_idx).clone(), data_source),
            move |(t, p, ds)| {
                let cofl_page = cofl_page.clone();
                let cofl_count = cofl_count.clone();
                let cofl_loading = cofl_loading.clone();
                let cofl_error = cofl_error.clone();
                if *ds == DataSource::ThirdParty && *t == MarketTab::CoflnetAuctions {
                    let page = *p;
                    cofl_loading.set(true);
                    cofl_error.set(None);
                    wasm_bindgen_futures::spawn_local(async move {
                        let (page_res, count_res) = futures::future::join(
                            api::fetch_coflnet_auctions(COFL_PAGE_SIZE, page),
                            api::fetch_coflnet_auction_count(),
                        )
                        .await;
                        let mut errors: Vec<String> = Vec::new();
                        match page_res {
                            Ok(resp) => cofl_page.set(Some(resp)),
                            Err(e) => errors.push(e.to_string()),
                        }
                        match count_res {
                            Ok(resp) => cofl_count.set(Some(resp)),
                            Err(e) => errors.push(e.to_string()),
                        }
                        if errors.is_empty() {
                            cofl_error.set(None);
                        } else {
                            cofl_error.set(Some(errors.join("；")));
                        }
                        cofl_loading.set(false);
                    });
                }
                || ()
            },
        );
    }

    // Coflnet 市长任期（第三方模式）
    {
        let mayor_terms = mayor_terms.clone();
        let mayor_loading = mayor_loading.clone();
        let mayor_error = mayor_error.clone();
        let tab = tab.clone();
        use_effect_with(((*tab).clone(), data_source), move |(t, ds)| {
            let mayor_terms = mayor_terms.clone();
            let mayor_loading = mayor_loading.clone();
            let mayor_error = mayor_error.clone();
            if *ds == DataSource::ThirdParty && *t == MarketTab::CoflnetMayor {
                mayor_loading.set(true);
                mayor_error.set(None);
                wasm_bindgen_futures::spawn_local(async move {
                    match api::fetch_coflnet_mayor().await {
                        Ok(resp) => mayor_terms.set(Some(resp)),
                        Err(e) => mayor_error.set(Some(e.to_string())),
                    }
                    mayor_loading.set(false);
                });
            }
            || ()
        });
    }

    // 载入 Bazaar（免 key，仅挂载时请求一次）
    {
        let bazaar = bazaar.clone();
        let bz_loading = bz_loading.clone();
        let bz_error = bz_error.clone();
        use_effect_with((0u8, data_source), move |_| {
            let bazaar = bazaar.clone();
            let bz_loading = bz_loading.clone();
            let bz_error = bz_error.clone();
            bz_loading.set(true);
            bz_error.set(None);
            wasm_bindgen_futures::spawn_local(async move {
                match api::fetch_bazaar().await {
                    Ok(resp) => bazaar.set(Some(resp)),
                    Err(e) => bz_error.set(Some(e.to_string())),
                }
                bz_loading.set(false);
            });
            || ()
        });
    }

    // 切到拍卖行或翻页时载入对应页（免 key）
    {
        let auctions = auctions.clone();
        let auc_loading = auc_loading.clone();
        let auc_error = auc_error.clone();
        let tab = tab.clone();
        use_effect_with(
            ((*tab).clone(), (*auc_page).clone(), data_source),
            move |(t, p, _)| {
                let auctions = auctions.clone();
                let auc_loading = auc_loading.clone();
                let auc_error = auc_error.clone();
                if *t == MarketTab::Auctions {
                    let page = *p;
                    auc_loading.set(true);
                    auc_error.set(None);
                    wasm_bindgen_futures::spawn_local(async move {
                        match api::fetch_auctions(page).await {
                            Ok(resp) => auctions.set(Some(resp)),
                            Err(e) => auc_error.set(Some(e.to_string())),
                        }
                        auc_loading.set(false);
                    });
                }
                || ()
            },
        );
    }

    let on_cofl_query = {
        let cofl_query = cofl_query.clone();
        let cofl_page_idx = cofl_page_idx.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(v) = input_value(&e) {
                cofl_query.set(v);
                cofl_page_idx.set(0);
            }
        })
    };
    let on_cofl_sort = {
        let cofl_sort = cofl_sort.clone();
        Callback::from(move |e: Event| {
            if let Some(v) = select_value(&e) {
                cofl_sort.set(CoflSort::from_str(&v));
            }
        })
    };
    let on_cofl_prev = {
        let cofl_page_idx = cofl_page_idx.clone();
        let cur = *cofl_page_idx;
        Callback::from(move |_| cofl_page_idx.set(cur.saturating_sub(1)))
    };
    let on_cofl_next = {
        let cofl_page_idx = cofl_page_idx.clone();
        let cur = *cofl_page_idx;
        Callback::from(move |_| cofl_page_idx.set(cur + 1))
    };

    let on_bz_query = {
        let bz_query = bz_query.clone();
        let bz_page = bz_page.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(v) = input_value(&e) {
                bz_query.set(v);
                bz_page.set(0);
            }
        })
    };
    let on_bz_sort = {
        let bz_sort = bz_sort.clone();
        Callback::from(move |e: Event| {
            if let Some(v) = select_value(&e) {
                bz_sort.set(BzSort::from_str(&v));
            }
        })
    };
    let on_auc_query = {
        let auc_query = auc_query.clone();
        Callback::from(move |e: InputEvent| {
            if let Some(v) = input_value(&e) {
                auc_query.set(v);
            }
        })
    };
    let on_auc_sort = {
        let auc_sort = auc_sort.clone();
        Callback::from(move |e: Event| {
            if let Some(v) = select_value(&e) {
                auc_sort.set(AucSort::from_str(&v));
            }
        })
    };

    let on_tab_cofl_auctions = {
        let tab = tab.clone();
        Callback::from(move |_| tab.set(MarketTab::CoflnetAuctions))
    };
    let on_tab_cofl_mayor = {
        let tab = tab.clone();
        Callback::from(move |_| tab.set(MarketTab::CoflnetMayor))
    };
    let on_tab_bazaar = {
        let tab = tab.clone();
        Callback::from(move |_| tab.set(MarketTab::Bazaar))
    };
    let on_tab_auctions = {
        let tab = tab.clone();
        Callback::from(move |_| tab.set(MarketTab::Auctions))
    };

    // Coflnet 拍卖派生视图
    let cofl_view = cofl_page.as_ref().map(|resp| {
        let keyword = cofl_query.trim().to_lowercase();
        let mut rows: Vec<&CoflnetActiveAuction> = resp
            .items
            .iter()
            .filter(|a| cofl_matches(a, &keyword))
            .collect();
        let sort = *cofl_sort;
        rows.sort_by(|a, b| {
            let ord = match sort {
                CoflSort::Price => cofl_current_price(b).partial_cmp(&cofl_current_price(a)),
                CoflSort::StartingBid => b.starting_bid.partial_cmp(&a.starting_bid),
                CoflSort::Ending => Some(cofl_end_key(a).cmp(&cofl_end_key(b))),
                CoflSort::BinFirst => Some(b.bin.cmp(&a.bin).then_with(|| {
                    cofl_current_price(b)
                        .partial_cmp(&cofl_current_price(a))
                        .unwrap_or(Ordering::Equal)
                })),
            };
            ord.unwrap_or(Ordering::Equal)
        });
        rows
    });
    let cofl_total_auctions = cofl_count
        .as_ref()
        .map(|c| c.count)
        .or_else(|| cofl_page.as_ref().and_then(|p| p.total))
        .unwrap_or(0)
        .max(0) as usize;
    let cofl_total_pages = if cofl_total_auctions > 0 {
        cofl_total_auctions.div_ceil(COFL_PAGE_SIZE)
    } else if cofl_page
        .as_ref()
        .map(|p| !p.items.is_empty())
        .unwrap_or(false)
    {
        (*cofl_page_idx) + 1
    } else {
        0
    };
    let cofl_rows_html: Vec<Html> = cofl_view
        .as_ref()
        .map(|rows| {
            let now = js_sys::Date::now() as i64;
            rows.iter()
                .map(|a| {
                    let tier = cofl_tier(&a.tier);
                    let end_ms = cofl_end_ms(a);
                    let end_text = if end_ms > 0 {
                        format_time((end_ms - now).max(0))
                    } else {
                        "未知".to_string()
                    };
                    let auctioneer = if !a.player_name.trim().is_empty() {
                        clean(&a.player_name)
                    } else {
                        a.auctioneer_id.chars().take(8).collect::<String>()
                    };
                    html! {
                        <tr>
                            <td>
                                <div>{ clean(&a.item_name) }</div>
                                if !a.tag.trim().is_empty() {
                                    <div class="mono muted" style="font-size:11px">
                                        { a.tag.clone() }
                                        if a.count.unwrap_or(1) > 1 {
                                            { format!(" · ×{}", a.count.unwrap_or(1)) }
                                        }
                                    </div>
                                }
                            </td>
                            <td>{ pill(&tier, &rarity_class(&tier)) }</td>
                            <td>
                                if a.bin {
                                    { pill("BIN", "badge-online") }
                                } else {
                                    { pill("拍卖", "") }
                                }
                            </td>
                            <td class="num">{ format_num(cofl_current_price(a)) }</td>
                            <td class="num muted">{ format_num(a.starting_bid) }</td>
                            <td class="mono" title={a.auctioneer_id.clone()}>{ auctioneer }</td>
                            <td class="muted" title={fmt_timestamp(Some(end_ms))}>{ end_text }</td>
                        </tr>
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    // Coflnet 市长派生视图：数据中任期顺序并非严格递增，按年份取最新一任
    let current_mayor = mayor_terms.as_ref().and_then(|terms| {
        terms
            .iter()
            .filter(|t| t.winner.is_some())
            .max_by(|a, b| {
                a.year
                    .cmp(&b.year)
                    .then_with(|| a.start.as_deref().cmp(&b.start.as_deref()))
            })
    });
    let mayor_perks_html: Vec<Html> = current_mayor
        .and_then(|term| term.winner.as_ref())
        .map(|winner| {
            winner
                .perks
                .iter()
                .map(|perk| {
                    html! {
                        <div class="card" style="box-shadow:none">
                            <div class="card-header">
                                <div class="card-title">{ clean(&perk.name) }</div>
                                if perk.minister == Some(true) {
                                    { pill("部长 perk", "badge-online") }
                                }
                            </div>
                            <div class="card-body">
                                <p class="muted" style="white-space:pre-wrap;word-break:break-word">
                                    { clean(perk.description.as_deref().unwrap_or("")) }
                                </p>
                            </div>
                        </div>
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let mayor_hero_html: Vec<Html> = current_mayor
        .map(|term| {
            let winner = term.winner.as_ref();
            let mayor_name = winner
                .map(|w| clean(&w.name))
                .unwrap_or_else(|| "未知".to_string());
            let term_start = fmt_snapshot(term.start.as_deref());
            let term_end = fmt_snapshot(term.end.as_deref());
            let year_perks = format!(
                "{} / {}",
                term.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into()),
                winner.map(|w| w.perks.len()).unwrap_or(0),
            );
            vec![
                section_title("当前 / 最近市长", "来源：sky.coflnet.com（第三方，非官方）"),
                html! {
                    <div class="kpi-grid">
                        { kpi("市长", mayor_name, "Coflnet Mayor API") }
                        { kpi("任期开始", term_start, "第三方时间戳") }
                        { kpi("任期结束", term_end, "第三方时间戳") }
                        { kpi("年份 / Perks", year_perks, "year / perks 数量") }
                    </div>
                },
                html! {
                    <div class="card">
                        <div class="card-header">
                            <div class="card-title">{ "市长 Perks" }</div>
                            <span class="datasource-note">{ "来源：sky.coflnet.com（第三方，非官方）" }</span>
                        </div>
                        <div class="card-body">
                            if mayor_perks_html.is_empty() {
                                { empty_state("暂无 Perks 数据", "该任期未返回 Perks 明细。") }
                            } else {
                                <div class="grid">
                                    { for mayor_perks_html }
                                </div>
                            }
                        </div>
                    </div>
                },
            ]
        })
        .unwrap_or_else(|| {
            vec![empty_state(
                "暂无市长数据",
                "第三方接口未返回任期记录，请稍后重试。",
            )]
        });
    let mayor_history_html: Vec<Html> = mayor_terms
        .as_ref()
        .map(|terms| {
            let mut sorted: Vec<&CoflnetMayorTerm> = terms.iter().collect();
            sorted.sort_by(|a, b| {
                b.year
                    .cmp(&a.year)
                    .then_with(|| b.start.as_deref().cmp(&a.start.as_deref()))
            });
            sorted
                .into_iter()
                .take(6)
                .map(|term| {
                    let winner_name = term
                        .winner
                        .as_ref()
                        .map(|w| clean(&w.name))
                        .unwrap_or_else(|| "未知".to_string());
                    let perk_count = term
                        .winner
                        .as_ref()
                        .map(|w| w.perks.len())
                        .unwrap_or(0);
                    html! {
                        <tr>
                            <td class="num">{ term.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into()) }</td>
                            <td>{ winner_name }</td>
                            <td class="muted">{ fmt_snapshot(term.start.as_deref()) }</td>
                            <td class="muted">{ fmt_snapshot(term.end.as_deref()) }</td>
                            <td class="num muted">{ perk_count }</td>
                        </tr>
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    // Bazaar 派生视图
    let bz_view = bazaar.as_ref().map(|resp| {
        let mut rows = bz_rows(resp);
        let total_volume: f64 = rows
            .iter()
            .map(|r| r.sell_price * r.sell_volume + r.buy_price * r.buy_volume)
            .sum();
        let max_spread = rows
            .iter()
            .max_by(|a, b| a.spread.partial_cmp(&b.spread).unwrap_or(Ordering::Equal))
            .map(|r| (r.id.clone(), r.spread));
        let keyword = bz_query.trim().to_lowercase();
        if !keyword.is_empty() {
            rows.retain(|r| r.id.to_lowercase().contains(&keyword));
        }
        let sort = *bz_sort;
        rows.sort_by(|a, b| {
            let ord = match sort {
                BzSort::SellPrice => b.sell_price.partial_cmp(&a.sell_price),
                BzSort::BuyPrice => b.buy_price.partial_cmp(&a.buy_price),
                BzSort::SellVolume => b.sell_volume.partial_cmp(&a.sell_volume),
                BzSort::BuyVolume => b.buy_volume.partial_cmp(&a.buy_volume),
                BzSort::Spread => b.spread.partial_cmp(&a.spread),
            };
            ord.unwrap_or(Ordering::Equal)
        });
        let total_pages = (rows.len() + BZ_PAGE_SIZE - 1) / BZ_PAGE_SIZE;
        let cur_page = (*bz_page).min(total_pages.saturating_sub(1));
        let start = cur_page * BZ_PAGE_SIZE;
        let end = (start + BZ_PAGE_SIZE).min(rows.len());
        let visible: Vec<BzRow> = if start < end {
            rows[start..end].to_vec()
        } else {
            Vec::new()
        };
        (
            rows.len(),
            total_pages,
            cur_page,
            visible,
            total_volume,
            max_spread,
        )
    });
    let on_bz_prev = {
        let bz_page = bz_page.clone();
        let cur = bz_view.as_ref().map(|v| v.2).unwrap_or(0);
        Callback::from(move |_| bz_page.set(cur.saturating_sub(1)))
    };
    let on_bz_next = {
        let bz_page = bz_page.clone();
        let cur = bz_view.as_ref().map(|v| v.2).unwrap_or(0);
        let total = bz_view.as_ref().map(|v| v.1).unwrap_or(0);
        Callback::from(move |_| bz_page.set((cur + 1).min(total.saturating_sub(1))))
    };

    // Auctions 派生视图
    let auc_view = auctions.as_ref().map(|resp| {
        let keyword = auc_query.trim().to_lowercase();
        let mut rows: Vec<&Auction> = resp
            .auctions
            .iter()
            .filter(|a| {
                if keyword.is_empty() {
                    return true;
                }
                clean(&a.item_name).to_lowercase().contains(&keyword)
                    || a.auctioneer.to_lowercase().contains(&keyword)
                    || auc_bidder(a).to_lowercase().contains(&keyword)
            })
            .collect();
        let sort = *auc_sort;
        rows.sort_by(|a, b| {
            let ord = match sort {
                AucSort::Price => auc_current_price(b).partial_cmp(&auc_current_price(a)),
                AucSort::Bids => Some(b.bids.len().cmp(&a.bids.len())),
                AucSort::Ending => Some(a.end.cmp(&b.end)),
            };
            ord.unwrap_or(Ordering::Equal)
        });
        rows
    });

    let on_auc_prev = {
        let auc_page = auc_page.clone();
        let cur = auctions.as_ref().map(|r| r.page).unwrap_or(0);
        Callback::from(move |_| auc_page.set((cur - 1).max(0)))
    };
    let on_auc_next = {
        let auc_page = auc_page.clone();
        let cur = auctions.as_ref().map(|r| r.page).unwrap_or(0);
        let total = auctions.as_ref().map(|r| r.total_pages).unwrap_or(0);
        Callback::from(move |_| auc_page.set((cur + 1).min(total.max(0))))
    };

    let (bz_total_volume, bz_max_spread) = bz_view
        .as_ref()
        .map(|v| (v.4, v.5.clone()))
        .unwrap_or((0.0, None));

    let bz_rows_html: Vec<Html> = bz_view
        .as_ref()
        .map(|(_, _, _, visible, _, _)| {
            visible
                .iter()
                .map(|r| {
                    let cls = if r.spread >= 0.0 { "price-up" } else { "price-down" };
                    html! {
                        <tr>
                            <td class="mono">{ r.id.clone() }</td>
                            <td class="num">{ format_num(r.buy_price) }</td>
                            <td class="num">{ format_num(r.sell_price) }</td>
                            <td class={cls}>
                                { format!("{} ({:+.1}%)", format_num(r.spread), r.margin) }
                            </td>
                            <td class="num">{ format_num(r.buy_volume) }</td>
                            <td class="num">{ format_num(r.sell_volume) }</td>
                            <td class="num muted">
                                { format!("{} / {}", format_num(r.buy_orders), format_num(r.sell_orders)) }
                            </td>
                        </tr>
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let auc_rows_html: Vec<Html> = auc_view
        .as_ref()
        .map(|rows| {
            rows.iter()
                .map(|a| {
                    let now = js_sys::Date::now() as i64;
                    html! {
                        <tr>
                            <td>{ clean(&a.item_name) }</td>
                            <td>{ pill(&auc_rarity(a), &rarity_class(&auc_rarity(a))) }</td>
                            <td>
                                if a.bin {
                                    { pill("BIN", "badge-online") }
                                } else {
                                    { pill("拍卖", "") }
                                }
                            </td>
                            <td class="num">{ format_num(auc_current_price(a)) }</td>
                            <td class="num muted">{ format_num(a.starting_bid) }</td>
                            <td class="num">{ format_num(a.bids.len() as f64) }</td>
                            <td class="mono">{ auc_bidder(a).chars().take(8).collect::<String>() }</td>
                            <td class="muted">{ format_time((a.end - now).max(0)) }</td>
                        </tr>
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    html! {
        <div>
            {
                section_title(
                    "市场行情",
                    if third_party {
                        "Coflnet 拍卖 / 市长（第三方） · Bazaar / 拍卖行（官方免 Key）"
                    } else {
                        "Bazaar 交易行与拍卖行 · 免 API Key"
                    },
                )
            }
            <div class="tab-bar">
                if third_party {
                    <button
                        type="button"
                        class={if *tab == MarketTab::CoflnetAuctions { "tab-btn active" } else { "tab-btn" }}
                        onclick={on_tab_cofl_auctions}
                    >{ "◉ Coflnet 拍卖（第三方）" }</button>
                    <button
                        type="button"
                        class={if *tab == MarketTab::CoflnetMayor { "tab-btn active" } else { "tab-btn" }}
                        onclick={on_tab_cofl_mayor}
                    >{ "⚑ Coflnet 市长（第三方）" }</button>
                    <button
                        type="button"
                        class={if *tab == MarketTab::Bazaar { "tab-btn active" } else { "tab-btn" }}
                        onclick={on_tab_bazaar}
                    >{ "Bazaar 交易行（官方免 Key）" }</button>
                    <button
                        type="button"
                        class={if *tab == MarketTab::Auctions { "tab-btn active" } else { "tab-btn" }}
                        onclick={on_tab_auctions}
                    >{ "拍卖行（官方免 Key）" }</button>
                } else {
                    <button
                        type="button"
                        class={if *tab == MarketTab::Bazaar { "tab-btn active" } else { "tab-btn" }}
                        onclick={on_tab_bazaar}
                    >{ "Bazaar 交易行" }</button>
                    <button
                        type="button"
                        class={if *tab == MarketTab::Auctions { "tab-btn active" } else { "tab-btn" }}
                        onclick={on_tab_auctions}
                    >{ "拍卖行" }</button>
                }
            </div>

            if *tab == MarketTab::CoflnetAuctions {
                { alert("warn", COFLNET_WARN_TITLE, COFLNET_WARN_BODY) }
                if let Some(err) = &*cofl_error {
                    { alert("error", "Coflnet 拍卖加载失败", err) }
                }
                if *cofl_loading && cofl_page.is_none() {
                    { loading("正在加载 Coflnet 活跃拍卖…") }
                } else if let Some(resp) = cofl_page.as_ref() {
                    <div class="kpi-grid">
                        {
                            kpi(
                                "全服活跃拍卖数",
                                format_num(cofl_count.as_ref().map(|c| c.count as f64).unwrap_or(0.0)),
                                "sky.coflnet.com 统计快照",
                            )
                        }
                        {
                            kpi(
                                "本页条数",
                                format_num(resp.items.len() as f64),
                                format!("第 {} 页 · 每页 {} 条", *cofl_page_idx + 1, COFL_PAGE_SIZE),
                            )
                        }
                        {
                            kpi(
                                "数据快照时间",
                                fmt_snapshot(cofl_count.as_ref().and_then(|c| c.snapshot_at.as_deref())),
                                cofl_count
                                    .as_ref()
                                    .and_then(|c| c.ready)
                                    .map(|r| if r { "快照已就绪" } else { "快照生成中" })
                                    .unwrap_or("snapshotAt 原始时间"),
                            )
                        }
                    </div>
                    <div class="card">
                        <div class="card-header">
                            <div class="card-title">{ "活跃拍卖列表" }</div>
                            <span class="datasource-note">{ "来源：sky.coflnet.com（第三方，非官方）" }</span>
                        </div>
                        <div class="card-header" style="background:none;border-bottom:1px solid var(--border)">
                            <div class="btn-row" style="flex:1">
                                <div class="search-box" style="max-width:320px">
                                    <input
                                        class="search-input"
                                        type="text"
                                        placeholder="过滤物品名 / Tag / 玩家名 / UUID"
                                        value={(*cofl_query).clone()}
                                        oninput={on_cofl_query}
                                    />
                                </div>
                                <select class="btn" onchange={on_cofl_sort}>
                                    <option value="price" selected={*cofl_sort == CoflSort::Price}>{ "按当前价" }</option>
                                    <option value="startingBid" selected={*cofl_sort == CoflSort::StartingBid}>{ "按起拍价" }</option>
                                    <option value="ending" selected={*cofl_sort == CoflSort::Ending}>{ "即将结束" }</option>
                                    <option value="bin" selected={*cofl_sort == CoflSort::BinFirst}>{ "BIN 优先" }</option>
                                </select>
                            </div>
                        </div>
                        {
                            if let Some(rows) = cofl_view.as_ref() {
                                html! {
                                    <table class="table table-compact">
                                        <thead>
                                            <tr>
                                                <th>{ "物品名" }</th>
                                                <th>{ "稀有度" }</th>
                                                <th>{ "BIN" }</th>
                                                <th>{ "当前价" }</th>
                                                <th>{ "起拍价" }</th>
                                                <th>{ "拍卖者" }</th>
                                                <th>{ "结束时间" }</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            if rows.is_empty() {
                                                <tr>
                                                    <td class="muted" style="text-align:center;padding:24px">
                                                        { "没有匹配的拍卖品" }
                                                    </td>
                                                </tr>
                                            } else {
                                                { for cofl_rows_html }
                                            }
                                        </tbody>
                                    </table>
                                }
                            } else {
                                { empty_state("暂无 Coflnet 拍卖数据", "请稍后重试。") }
                            }
                        }
                        <div class="card-footer btn-row" style="justify-content:space-between">
                            <span class="muted">
                                { format!("全服 {} 条活跃拍卖 · 第 {} / {} 页 · 来源 sky.coflnet.com",
                                    format_num(cofl_total_auctions as f64), *cofl_page_idx + 1, cofl_total_pages.max(1)) }
                            </span>
                            <div class="btn-row">
                                <button
                                    type="button"
                                    class="btn btn-sm"
                                    disabled={*cofl_page_idx == 0}
                                    onclick={on_cofl_prev}
                                >{ "上一页" }</button>
                                <button
                                    type="button"
                                    class="btn btn-sm"
                                    disabled={cofl_total_pages > 0 && *cofl_page_idx + 1 >= cofl_total_pages}
                                    onclick={on_cofl_next}
                                >{ "下一页" }</button>
                            </div>
                        </div>
                    </div>
                } else {
                    { empty_state("暂无 Coflnet 拍卖数据", "请稍后重试。") }
                }
            } else if *tab == MarketTab::CoflnetMayor {
                { alert("warn", COFLNET_WARN_TITLE, COFLNET_WARN_BODY) }
                if let Some(err) = &*mayor_error {
                    { alert("error", "Coflnet 市长数据加载失败", err) }
                }
                if *mayor_loading && mayor_terms.is_none() {
                    { loading("正在加载 Coflnet 市长任期…") }
                } else if mayor_terms.is_some() {
                    { for mayor_hero_html }

                    { section_title("最近 6 任市长", "按任期倒序 · 来源：sky.coflnet.com（第三方）") }
                    <div class="card">
                        <div class="card-header">
                            <div class="card-title">{ "历任市长简表" }</div>
                            <span class="datasource-note">{ "第三方数据，请自行甄别可靠性" }</span>
                        </div>
                        <table class="table table-compact">
                            <thead>
                                <tr>
                                    <th>{ "年份" }</th>
                                    <th>{ "市长" }</th>
                                    <th>{ "开始" }</th>
                                    <th>{ "结束" }</th>
                                    <th>{ "Perks 数" }</th>
                                </tr>
                            </thead>
                            <tbody>
                                if mayor_history_html.is_empty() {
                                    <tr>
                                        <td class="muted" style="text-align:center;padding:24px">
                                            { "暂无任期记录" }
                                        </td>
                                    </tr>
                                } else {
                                    { for mayor_history_html }
                                }
                            </tbody>
                        </table>
                    </div>
                } else {
                    { empty_state("暂无 Coflnet 市长数据", "请稍后重试。") }
                }
            } else if *tab == MarketTab::Bazaar {
                if let Some(err) = &*bz_error {
                    { alert("error", "Bazaar 加载失败", err) }
                }
                if *bz_loading {
                    { loading("正在加载 Bazaar 交易行数据…") }
                } else if let Some(resp) = bazaar.as_ref() {
                    <div class="kpi-grid">
                        { kpi("商品总数", format_num(resp.products.len() as f64), "Bazaar 在售品类") }
                        { kpi("总成交额", format_num(bz_total_volume), "买卖成交量合计估算") }
                        {
                            kpi(
                                "最大价差商品",
                                bz_max_spread.as_ref().map(|(id, _)| id.clone()).unwrap_or_else(|| "—".into()),
                                bz_max_spread.as_ref().map(|(_, s)| format!("价差 {}", format_num(*s))).unwrap_or_default(),
                            )
                        }
                    </div>
                    <div class="muted" style="font-size:12px;margin-bottom:10px">
                        { format!("最后更新：{}", fmt_timestamp(resp.last_updated)) }
                    </div>
                    <div class="card">
                        <div class="card-header">
                            <div class="card-title">{ "商品列表" }</div>
                            <div class="btn-row">
                                <div class="search-box" style="max-width:260px">
                                    <input
                                        class="search-input"
                                        type="text"
                                        placeholder="过滤产品 ID"
                                        value={(*bz_query).clone()}
                                        oninput={on_bz_query}
                                    />
                                </div>
                                <select class="btn" onchange={on_bz_sort}>
                                    <option value="sellPrice" selected={*bz_sort == BzSort::SellPrice}>{ "按卖价" }</option>
                                    <option value="buyPrice" selected={*bz_sort == BzSort::BuyPrice}>{ "按买价" }</option>
                                    <option value="sellVolume" selected={*bz_sort == BzSort::SellVolume}>{ "按卖成交量" }</option>
                                    <option value="buyVolume" selected={*bz_sort == BzSort::BuyVolume}>{ "按买成交量" }</option>
                                    <option value="spread" selected={*bz_sort == BzSort::Spread}>{ "按价差" }</option>
                                </select>
                            </div>
                        </div>
                        {
                            if let Some((total, total_pages, cur_page, visible, _, _)) = bz_view.as_ref() {
                                html! {
                                    <>
                                        <table class="table table-compact">
                                            <thead>
                                                <tr>
                                                    <th>{ "商品 ID" }</th>
                                                    <th>{ "买价" }</th>
                                                    <th>{ "卖价" }</th>
                                                    <th>{ "价差 / 利润率" }</th>
                                                    <th>{ "买成交量" }</th>
                                                    <th>{ "卖成交量" }</th>
                                                    <th>{ "订单数（买/卖）" }</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                if visible.is_empty() {
                                                    <tr>
                                                        <td class="muted" style="text-align:center;padding:24px">
                                                            { "没有匹配的商品" }
                                                        </td>
                                                    </tr>
                                                } else {
                                                    { for bz_rows_html }
                                                }
                                            </tbody>
                                        </table>
                                        <div class="card-footer btn-row" style="justify-content:space-between">
                                            <span class="muted">
                                                { format!("共 {} 件商品 · 第 {} / {} 页", total, cur_page + 1, (*total_pages).max(1)) }
                                            </span>
                                            <div class="btn-row">
                                                <button type="button" class="btn btn-sm" disabled={*cur_page == 0} onclick={on_bz_prev.clone()}>
                                                    { "上一页" }
                                                </button>
                                                <button type="button" class="btn btn-sm" disabled={*cur_page + 1 >= *total_pages} onclick={on_bz_next.clone()}>
                                                    { "下一页" }
                                                </button>
                                            </div>
                                        </div>
                                    </>
                                }
                            } else {
                                { empty_state("暂无 Bazaar 数据", "请稍后重试。") }
                            }
                        }
                    </div>
                }
            } else {
                if let Some(err) = &*auc_error {
                    { alert("error", "拍卖行加载失败", err) }
                }
                if *auc_loading && auctions.is_none() {
                    { loading("正在加载拍卖行数据…") }
                } else if let Some(resp) = auctions.as_ref() {
                    <div class="kpi-grid">
                        { kpi("拍卖总数", format_num(resp.total_auctions as f64), "全服在拍物品") }
                        { kpi("总页数", format_num(resp.total_pages as f64), format!("当前第 {} 页", resp.page + 1)) }
                    </div>
                    <div class="card">
                        <div class="card-header">
                            <div class="card-title">{ "拍卖列表" }</div>
                            <div class="btn-row">
                                <div class="search-box" style="max-width:260px">
                                    <input
                                        class="search-input"
                                        type="text"
                                        placeholder="过滤物品名 / 竞拍者"
                                        value={(*auc_query).clone()}
                                        oninput={on_auc_query}
                                    />
                                </div>
                                <select class="btn" onchange={on_auc_sort}>
                                    <option value="price" selected={*auc_sort == AucSort::Price}>{ "按当前价" }</option>
                                    <option value="bids" selected={*auc_sort == AucSort::Bids}>{ "按出价数" }</option>
                                    <option value="ending" selected={*auc_sort == AucSort::Ending}>{ "即将结束" }</option>
                                </select>
                            </div>
                        </div>
                        {
                            if let Some(rows) = auc_view.as_ref() {
                                html! {
                                    <table class="table table-compact">
                                        <thead>
                                            <tr>
                                                <th>{ "物品名" }</th>
                                                <th>{ "稀有度" }</th>
                                                <th>{ "BIN" }</th>
                                                <th>{ "当前价" }</th>
                                                <th>{ "起拍价" }</th>
                                                <th>{ "出价数" }</th>
                                                <th>{ "竞拍者" }</th>
                                                <th>{ "剩余时间" }</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            if rows.is_empty() {
                                                <tr>
                                                    <td class="muted" style="text-align:center;padding:24px">
                                                        { "没有匹配的拍卖品" }
                                                    </td>
                                                </tr>
                                            } else {
                                                { for auc_rows_html }
                                            }
                                        </tbody>
                                    </table>
                                }
                            } else {
                                { empty_state("暂无拍卖数据", "请稍后重试。") }
                            }
                        }
                        <div class="card-footer btn-row" style="justify-content:space-between">
                            <span class="muted">
                                { format!("共 {} 条拍卖 · 第 {} / {} 页", format_num(resp.total_auctions as f64), resp.page + 1, resp.total_pages.max(1)) }
                            </span>
                            <div class="btn-row">
                                <button
                                    type="button"
                                    class="btn btn-sm"
                                    disabled={resp.page <= 0}
                                    onclick={on_auc_prev}
                                >{ "上一页" }</button>
                                <button
                                    type="button"
                                    class="btn btn-sm"
                                    disabled={resp.page + 1 >= resp.total_pages}
                                    onclick={on_auc_next}
                                >{ "下一页" }</button>
                            </div>
                        </div>
                    </div>
                } else {
                    { empty_state("暂无拍卖数据", "请稍后重试。") }
                }
            }
        </div>
    }
}
