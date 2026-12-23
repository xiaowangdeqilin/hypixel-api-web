//! 市场行情视图：Bazaar 交易行与拍卖行（均免 API Key）。

use crate::api;
use crate::components::common::{
    alert, clean, empty_state, format_num, format_time, kpi, loading, pill, rarity_class,
    section_title,
};
use hypixel_core::models::{Auction, AuctionsResponse, BazaarProduct, BazaarResponse};
use serde_json::Value;
use std::cmp::Ordering;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlInputElement, HtmlSelectElement};
use yew::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum MarketTab {
    Bazaar,
    Auctions,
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

#[function_component]
pub fn MarketView() -> Html {
    let tab = use_state(|| MarketTab::Bazaar);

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

    // 载入 Bazaar（免 key，仅挂载时请求一次）
    {
        let bazaar = bazaar.clone();
        let bz_loading = bz_loading.clone();
        let bz_error = bz_error.clone();
        use_effect_with((0u8,), move |_| {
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
        use_effect_with(((*tab).clone(), (*auc_page).clone()), move |(t, p)| {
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
        });
    }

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

    let on_tab_bazaar = {
        let tab = tab.clone();
        Callback::from(move |_| tab.set(MarketTab::Bazaar))
    };
    let on_tab_auctions = {
        let tab = tab.clone();
        Callback::from(move |_| tab.set(MarketTab::Auctions))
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
            { section_title("市场行情", "Bazaar 交易行与拍卖行 · 免 API Key") }
            <div class="tab-bar">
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
            </div>

            if *tab == MarketTab::Bazaar {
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
