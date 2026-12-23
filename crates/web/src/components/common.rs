//! 通用界面构件：指标卡、卡片、提示条、进度条、稀有度、纯 Rust SVG 图表等。

use yew::prelude::*;

/// 关键指标卡
pub fn kpi(label: &str, value: impl Into<Html>, sub: impl Into<Html>) -> Html {
    html! {
        <div class="kpi-card">
            <div class="kpi-label">{ label }</div>
            <div class="kpi-value">{ value.into() }</div>
            <div class="kpi-sub">{ sub.into() }</div>
        </div>
    }
}

/// 带标题的卡片容器
pub fn card(title: &str, children: Vec<Html>) -> Html {
    html! {
        <section class="card">
            <div class="card-header">
                <div class="card-title">{ title }</div>
            </div>
            <div class="card-body">
                { for children }
            </div>
        </section>
    }
}

/// 提示条：kind 支持 info | warn | error | success
pub fn alert(kind: &str, title: &str, body: &str) -> Html {
    let (cls, icon) = match kind {
        "warn" => ("alert alert-warn", "⚠"),
        "error" => ("alert alert-error", "✕"),
        "success" => ("alert alert-success", "✓"),
        _ => ("alert alert-info", "ℹ"),
    };
    html! {
        <div class={cls} role="alert">
            <span>{ icon }</span>
            <div>
                <strong>{ title }</strong>
                { if body.is_empty() { html! {} } else { html! { <div class="muted">{ body }</div> } } }
            </div>
        </div>
    }
}

/// 横向条形行（带数值标签）
pub fn bar(label: &str, value: f64, max: f64, display: &str) -> Html {
    let pct = if max > 0.0 {
        (value / max).clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    html! {
        <div class="bar-row">
            <span title={label.to_string()}>{ label }</span>
            <div class="progress">
                <div class="progress-fill" style={format!("width: {:.1}%", pct)}></div>
            </div>
            <span>{ display }</span>
        </div>
    }
}

/// 进度行，ratio 为 0..1
pub fn progress_row(label: &str, ratio: f64, right_label: &str) -> Html {
    let pct = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    html! {
        <div class="progress-row">
            <span class="progress-label" title={label.to_string()}>{ label }</span>
            <div class="progress">
                <div class="progress-fill" style={format!("width: {:.1}%", pct)}></div>
            </div>
            <span class="progress-value">{ right_label }</span>
        </div>
    }
}

/// 区块标题
pub fn section_title(title: &str, subtitle: &str) -> Html {
    html! {
        <div class="section-title">
            <span>{ title }</span>
            { if subtitle.is_empty() {
                html! {}
            } else {
                html! {
                    <small style="font-size: 12px; font-weight: 500; letter-spacing: 0; text-transform: none; color: var(--text-muted);">
                        { subtitle }
                    </small>
                }
            } }
        </div>
    }
}

/// 加载中占位
pub fn loading(text: &str) -> Html {
    html! {
        <div class="loading-center">
            <div class="spinner"></div>
            <div>{ text }</div>
        </div>
    }
}

/// 空状态占位
pub fn empty_state(title: &str, body: &str) -> Html {
    html! {
        <div class="loading-center">
            <div style="font-size: 28px; color: var(--accent); opacity: 0.7;">{ "◈" }</div>
            <div style="font-weight: 700; color: var(--text);">{ title }</div>
            <div class="muted">{ body }</div>
        </div>
    }
}

/// 圆角小标签
pub fn pill(text: &str, cls: &str) -> Html {
    let class = if cls.is_empty() {
        "pill".to_string()
    } else {
        format!("pill {}", cls)
    };
    html! { <span class={class}>{ text }</span> }
}

/// Hypixel 等级徽章（内联配色）
pub fn rank_badge(rank: Option<&str>) -> Html {
    let (label, color) = match rank.map(|r| r.trim().to_ascii_uppercase()).as_deref() {
        Some("VIP") => ("VIP", "#55ff55"),
        Some("VIP+") | Some("VIP_PLUS") => ("VIP+", "#55ffff"),
        Some("MVP") => ("MVP", "#55aaff"),
        Some("MVP+") | Some("MVP_PLUS") => ("MVP+", "#55ffff"),
        Some("MVP++") | Some("MVP_PLUS_PLUS") => ("MVP++", "#ffaa00"),
        Some("YOUTUBER") => ("YOUTUBER", "#ff5555"),
        Some("ADMIN") => ("ADMIN", "#ff5555"),
        Some("GAME_MASTER") => ("GAME MASTER", "#00aaaa"),
        Some("MOD") => ("MOD", "#00aaaa"),
        Some("HELPER") => ("HELPER", "#00aaaa"),
        _ => return html! {},
    };
    html! {
        <span
            class="rank-badge"
            style={format!("color: {}; border-color: {};", color, color)}
        >
            { label }
        </span>
    }
}

/// 将稀有度转换为 style.css 中存在的合法类名
pub fn rarity_class(rarity: &str) -> String {
    let normalized: String = rarity
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<String>()
        .to_ascii_uppercase();
    const KNOWN: [&str; 10] = [
        "COMMON",
        "UNCOMMON",
        "RARE",
        "EPIC",
        "LEGENDARY",
        "MYTHIC",
        "SUPERB",
        "DIVINE",
        "SPECIAL",
        "VERY_SPECIAL",
    ];
    if KNOWN.contains(&normalized.as_str()) {
        format!("rarity-{}", normalized)
    } else {
        String::new()
    }
}

/// 紧凑数字格式
pub fn format_num(n: f64) -> String {
    hypixel_core::format::compact(n)
}

/// 时间 / 时长格式
pub fn format_time(ts: i64) -> String {
    hypixel_core::format::duration_ms(ts)
}

/// 去除 Minecraft 颜色代码
pub fn clean(text: &str) -> String {
    hypixel_core::format::clean_minecraft(text)
}

/// 标题化
pub fn title_case(s: &str) -> String {
    hypixel_core::format::title_case(s)
}

/// 常见 Hypixel gameType 的友好名称
pub fn game_name(code: &str) -> String {
    let name = match code.trim().to_ascii_uppercase().as_str() {
        "SKYBLOCK" => "SkyBlock".to_string(),
        "SKYWARS" => "空岛战争 (SkyWars)".to_string(),
        "BEDWARS" => "起床战争 (BedWars)".to_string(),
        "DUELS" => "决斗 (Duels)".to_string(),
        "MURDER_MYSTERY" => "密室杀人 (Murder Mystery)".to_string(),
        "ARCADE" => "街机游戏 (Arcade)".to_string(),
        "PIT" => "天坑 (The Pit)".to_string(),
        "BUILD_BATTLE" => "建筑大战 (Build Battle)".to_string(),
        "MEGA_WALLS" => "巨型城墙 (Mega Walls)".to_string(),
        "WALLS" => "城墙 (Walls)".to_string(),
        "BLITZ" => "闪电战 (BlitzSG)".to_string(),
        "VAMPIREZ" => "吸血鬼 (VampireZ)".to_string(),
        "PAINTBALL" => "彩弹大战 (Paintball)".to_string(),
        "QUAKECRAFT" => "雷克世界 (Quake)".to_string(),
        "TNTGAMES" => "TNT 游戏".to_string(),
        "UHC" => "极限生存 (UHC)".to_string(),
        "SPEED_UHC" => "极速极限生存 (Speed UHC)".to_string(),
        "WARLORDS" => "战争领主 (Warlords)".to_string(),
        "SMASH_HEROES" => "英雄乱斗 (Smash Heroes)".to_string(),
        "COPS_AND_CRIMS" => "警匪大战 (Cops and Crims)".to_string(),
        "CRAZY_WALLS" => "疯狂城墙 (Crazy Walls)".to_string(),
        "MINI_WALLS" => "迷你城墙 (Mini Walls)".to_string(),
        "TURBO_KART_RACERS" => "疯狂卡丁车 (Turbo Kart Racers)".to_string(),
        "GINGERBREAD" => "姜饼人 (Gingerbread)".to_string(),
        "HOUSING" => "住房 (Housing)".to_string(),
        "PROTOTYPE" => "原型模式 (Prototype)".to_string(),
        "HYPIXEL" => "大厅 (Lobby)".to_string(),
        _ => {
            if code.trim().is_empty() {
                "未知模式".to_string()
            } else {
                title_case(code)
            }
        }
    };
    name
}

/// 纯 Rust 生成的折线趋势图（SVG）
pub fn sparkline_svg(values: &[f64], width: f64, height: f64) -> Html {
    let w = width.max(1.0);
    let h = height.max(1.0);
    let view_box = format!("0 0 {} {}", w, h);
    let vals: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if vals.is_empty() {
        return html! {
            <svg class="chart-svg" viewBox={view_box}></svg>
        };
    }

    let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
    let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).abs().max(1e-6);
    let pad = 2.0;
    let inner_h = (h - 2.0 * pad).max(1.0);
    let step = if vals.len() > 1 {
        w / (vals.len() - 1) as f64
    } else {
        0.0
    };

    let mut points: Vec<(f64, f64)> = Vec::with_capacity(vals.len());
    for (i, v) in vals.iter().enumerate() {
        let x = if vals.len() == 1 {
            w / 2.0
        } else {
            i as f64 * step
        };
        let y = pad + inner_h - ((v - min) / span) * inner_h;
        points.push((x, y));
    }

    let line = points
        .iter()
        .enumerate()
        .map(|(i, (x, y))| format!("{}{:.2} {:.2}", if i == 0 { "M" } else { "L" }, x, y))
        .collect::<Vec<String>>()
        .join(" ");
    let area = format!("{} L {:.2} {:.2} L 0.00 {:.2} Z", line, w, h, h);

    let mut nodes: Vec<Html> = Vec::new();
    nodes.push(html! {
        <path
            d={area}
            fill="rgba(56, 217, 245, 0.12)"
            stroke="none"
        />
    });
    nodes.push(html! {
        <path
            d={line}
            fill="none"
            stroke="var(--accent)"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
        />
    });
    if let Some(&(x, y)) = points.last() {
        nodes.push(html! {
            <circle
                cx={format!("{:.2}", x)}
                cy={format!("{:.2}", y)}
                r="2.6"
                fill="var(--accent)"
            />
        });
    }

    html! {
        <svg class="chart-svg" viewBox={view_box}>
            { for nodes }
        </svg>
    }
}

/// 纯 Rust 生成的横向条形图（SVG）
pub fn bar_chart_svg(items: &[(String, f64)], width: f64, height: f64) -> Html {
    let w = width.max(1.0);
    let h = height.max(1.0);
    let view_box = format!("0 0 {} {}", w, h);
    if items.is_empty() {
        return html! {
            <svg class="chart-svg" viewBox={view_box}></svg>
        };
    }

    let max = items
        .iter()
        .map(|(_, v)| (*v).max(0.0))
        .fold(0.0_f64, f64::max)
        .max(1e-6);
    let label_w = 96.0;
    let value_w = 52.0;
    let bar_area = (w - label_w - value_w).max(10.0);
    let row_h = h / items.len() as f64;
    let bar_h = (row_h * 0.5).clamp(2.0, 18.0);

    let mut nodes: Vec<Html> = Vec::new();
    for (i, (label, value)) in items.iter().enumerate() {
        let top = i as f64 * row_h + (row_h - bar_h) / 2.0;
        let center = top + bar_h / 2.0 + 3.5;
        let bw = ((*value).max(0.0) / max * bar_area).max(1.0);
        let short: String = label.chars().take(14).collect();
        nodes.push(html! {
            <text
                x="0"
                y={format!("{:.2}", center)}
                fill="var(--text-muted)"
                font-size="10"
            >
                { short }
            </text>
        });
        nodes.push(html! {
            <rect
                x={format!("{:.2}", label_w)}
                y={format!("{:.2}", top)}
                width={format!("{:.2}", bw)}
                height={format!("{:.2}", bar_h)}
                rx="2"
                fill="var(--accent)"
            />
        });
        nodes.push(html! {
            <text
                x={format!("{:.2}", w)}
                y={format!("{:.2}", center)}
                text-anchor="end"
                fill="var(--text)"
                font-size="10"
            >
                { format_num(*value) }
            </text>
        });
    }

    html! {
        <svg class="chart-svg" viewBox={view_box}>
            { for nodes }
        </svg>
    }
}

/// 物品格（按稀有度着色）
pub fn item_slot(name: &str, rarity: &str, lore: &str, count: u8) -> Html {
    let cls = rarity_class(rarity);
    let class = if cls.is_empty() {
        "item-slot".to_string()
    } else {
        format!("item-slot {}", cls)
    };
    let tooltip = if lore.is_empty() {
        clean(name)
    } else {
        format!("{}\n{}", clean(name), clean(lore))
    };
    html! {
        <div class={class} title={tooltip}>
            <span class="item-name">{ clean(name) }</span>
            { if !lore.is_empty() {
                html! { <span class="item-lore">{ clean(lore) }</span> }
            } else {
                html! {}
            } }
            { if count > 1 {
                html! { <span class="item-tier">{ format!("×{}", count) }</span> }
            } else {
                html! {}
            } }
        </div>
    }
}
