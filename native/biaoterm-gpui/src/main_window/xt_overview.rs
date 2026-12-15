//! 右侧监控（服务器概览）补的 XTerminal 风格卡片，全部加在原有内容旁边、原有各节都保留：
//!
//! - 顶部「系统信息」卡：地址、主机名、系统版本、时区、运行时间（固定保留，不能关闭）；
//! - 「内存明细」卡：已用 / 缓存 / 空闲；
//! - 「CPU 走势」卡：最近一段时间的总 CPU 使用率曲线；
//! - 网络一节补一行开机以来累计上传 / 下载；
//! - 「存储」改成每个分区一张小卡：类型、用量、读/s、写/s；
//! - 卡片配置：显示 / 隐藏卡片、拖动排序，存在本机 `layout.overview_cards`。

use std::collections::VecDeque;

use ::gpui::{PathBuilder, SharedString, canvas, point, px};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};

use super::MainWindow;
use super::overview::OverviewMsg;
use crate::app_theme::Tokens;
use crate::i18n::{Msg, t};
use crate::icons::Ico;
use crate::status::{StatusSummary, mib_gb_label, uptime_label};
use crate::typography::UiTextXs as _;
use crate::typography::{Role, Typo as _};

#[derive(Clone, Copy, Debug)]
enum XtOvMsg {
    SystemInfo,
    Address,
    Hostname,
    Os,
    Timezone,
    Uptime,
    MemoryDetail,
    Used,
    Cached,
    Free,
    CpuTrend,
    TotalTraffic,
    Upload,
    Download,
    Read,
    Write,
    ConfigureTip,
    Reset,
    Cards,
    Rings,
    Network,
    Cores,
    Processes,
    Storage,
    Nics,
    SystemSection,
    Locked,
    DragTip,
}

impl Msg for XtOvMsg {
    fn zh(&self) -> &'static str {
        match self {
            Self::SystemInfo => "系统信息",
            Self::Address => "地址",
            Self::Hostname => "主机名",
            Self::Os => "系统",
            Self::Timezone => "时区",
            Self::Uptime => "运行时间",
            Self::MemoryDetail => "内存明细",
            Self::Used => "已用",
            Self::Cached => "缓存",
            Self::Free => "空闲",
            Self::CpuTrend => "CPU 走势",
            Self::TotalTraffic => "累计流量",
            Self::Upload => "上传",
            Self::Download => "下载",
            Self::Read => "读/s",
            Self::Write => "写/s",
            Self::ConfigureTip => "显示 / 隐藏卡片，拖动调整顺序",
            Self::Reset => "恢复默认",
            Self::Cards => "监控卡片",
            Self::Rings => "用量圆环",
            Self::Network => "网络",
            Self::Cores => "核心",
            Self::Processes => "进程",
            Self::Storage => "存储（分区卡片）",
            Self::Nics => "网卡",
            Self::SystemSection => "系统（详细）",
            Self::Locked => "固定显示",
            Self::DragTip => "拖动排序",
        }
    }

    fn en(&self) -> &'static str {
        match self {
            Self::SystemInfo => "System Info",
            Self::Address => "Address",
            Self::Hostname => "Hostname",
            Self::Os => "System",
            Self::Timezone => "Timezone",
            Self::Uptime => "Uptime",
            Self::MemoryDetail => "Memory Details",
            Self::Used => "Used",
            Self::Cached => "Cached",
            Self::Free => "Free",
            Self::CpuTrend => "CPU Trend",
            Self::TotalTraffic => "Total traffic",
            Self::Upload => "Upload",
            Self::Download => "Download",
            Self::Read => "Read/s",
            Self::Write => "Write/s",
            Self::ConfigureTip => "Show or hide cards, drag to reorder",
            Self::Reset => "Reset",
            Self::Cards => "Monitor cards",
            Self::Rings => "Usage rings",
            Self::Network => "Network",
            Self::Cores => "Cores",
            Self::Processes => "Processes",
            Self::Storage => "Storage (partition cards)",
            Self::Nics => "Interfaces",
            Self::SystemSection => "System (details)",
            Self::Locked => "Always shown",
            Self::DragTip => "Drag to reorder",
        }
    }
}

const CARDS_KEY: &str = "layout.overview_cards";

/// 可以配置的卡片（系统信息卡不在里面：固定在最上面）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Card {
    Rings,
    CpuTrend,
    Memory,
    Network,
    Cores,
    Processes,
    System,
    Storage,
    Nics,
}

impl Card {
    pub(crate) const DEFAULT_ORDER: [Card; 9] = [
        Card::Rings,
        Card::CpuTrend,
        Card::Memory,
        Card::Network,
        Card::Cores,
        Card::Processes,
        Card::System,
        Card::Storage,
        Card::Nics,
    ];

    fn label(self) -> &'static str {
        t(match self {
            Card::Rings => XtOvMsg::Rings,
            Card::CpuTrend => XtOvMsg::CpuTrend,
            Card::Memory => XtOvMsg::MemoryDetail,
            Card::Network => XtOvMsg::Network,
            Card::Cores => XtOvMsg::Cores,
            Card::Processes => XtOvMsg::Processes,
            Card::System => XtOvMsg::SystemSection,
            Card::Storage => XtOvMsg::Storage,
            Card::Nics => XtOvMsg::Nics,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
struct SavedCards {
    #[serde(default)]
    order: Vec<Card>,
    #[serde(default)]
    hidden: Vec<Card>,
}

/// 监控卡片的顺序和隐藏。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CardConfig {
    pub(crate) order: Vec<Card>,
    pub(crate) hidden: Vec<Card>,
    pub(crate) panel_open: bool,
    loaded: bool,
}

impl Default for CardConfig {
    fn default() -> Self {
        Self {
            order: Card::DEFAULT_ORDER.to_vec(),
            hidden: Vec::new(),
            panel_open: false,
            loaded: false,
        }
    }
}

/// 把存下来的顺序补全：去掉重复和不认识的，缺的按默认顺序接在后面。
pub(crate) fn normalize_order(saved: &[Card]) -> Vec<Card> {
    let mut out: Vec<Card> = Vec::new();
    for card in saved {
        if !out.contains(card) {
            out.push(*card);
        }
    }
    for card in Card::DEFAULT_ORDER {
        if !out.contains(&card) {
            out.push(card);
        }
    }
    out
}

/// 把 `dragged` 移到 `target` 的位置（拖到目标上就插到目标前面 / 后面，取决于原来的先后）。
pub(crate) fn move_card(order: &mut Vec<Card>, dragged: Card, target: Card) {
    if dragged == target {
        return;
    }
    let Some(from) = order.iter().position(|c| *c == dragged) else {
        return;
    };
    order.remove(from);
    let Some(to) = order.iter().position(|c| *c == target) else {
        order.insert(from.min(order.len()), dragged);
        return;
    };
    let index = if from < to + 1 && from > to {
        to
    } else if from <= to {
        to + 1
    } else {
        to
    };
    order.insert(index.min(order.len()), dragged);
}

/// 拖动中的卡片。
#[derive(Clone, Debug)]
pub(crate) struct DragCard(pub(crate) Card);

impl ::gpui::Render for DragCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::current(cx);
        div()
            .px_2()
            .py_1()
            .rounded(::gpui::px(crate::app_theme::CARD_RADIUS))
            .bg(tokens.surface)
            .border_1()
            .border_color(tokens.accent)
            .text_xs_ui()
            .child(self.0.label())
    }
}

fn read_setting(key: &str) -> Option<String> {
    let db = crate::host_db::open_database().ok()?;
    let raw = db.setting_get(key).ok().flatten()?;
    super::page_logic::setting_text(Some(&raw))
}

fn write_setting(key: &str, value: &str) {
    if let Ok(db) = crate::host_db::open_database()
        && let Err(err) = db.setting_set(key, &super::page_logic::setting_json(value))
    {
        tracing::warn!(%err, "保存监控卡片配置失败");
    }
}

impl CardConfig {
    fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(saved) =
            read_setting(CARDS_KEY).and_then(|s| serde_json::from_str::<SavedCards>(&s).ok())
        {
            self.order = normalize_order(&saved.order);
            self.hidden = saved.hidden;
        }
    }

    fn save(&self) {
        let saved = SavedCards {
            order: self.order.clone(),
            hidden: self.hidden.clone(),
        };
        if let Ok(text) = serde_json::to_string(&saved) {
            write_setting(CARDS_KEY, &text);
        }
    }

    pub(crate) fn visible(&self, card: Card) -> bool {
        !self.hidden.contains(&card)
    }
}

fn card_shell(tokens: &Tokens) -> Div {
    v_flex()
        .mx_3()
        .my_1p5()
        .px_3()
        .py_2()
        .gap_1p5()
        .rounded(::gpui::px(crate::app_theme::CARD_RADIUS))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.background)
}

fn card_title(icon: Ico, title: &'static str, extra: Option<String>, tokens: &Tokens) -> Div {
    h_flex()
        .gap_1p5()
        .items_center()
        .child(Icon::new(icon).size_3p5().text_color(tokens.accent))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .typo(Role::Caption, tokens)
                .font_weight(FontWeight::MEDIUM)
                .child(title),
        )
        .children(extra.map(|text| {
            div()
                .flex_none()
                .typo(Role::Caption, tokens)
                .text_color(tokens.text_muted)
                .child(SharedString::from(text))
        }))
}

fn kv(label: &'static str, value: String, tokens: &Tokens, index: usize) -> Div {
    let tip = value.clone();
    h_flex()
        .gap_2()
        .items_center()
        .justify_between()
        .text_xs_ui()
        .child(div().flex_none().text_color(tokens.text_muted).child(label))
        .child(
            div()
                .id(("xt-ov-kv", index))
                .min_w_0()
                .truncate()
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .child(SharedString::from(value)),
        )
}

fn dash(text: &str) -> String {
    if text.trim().is_empty() {
        "--".to_owned()
    } else {
        text.to_owned()
    }
}

/// 顶部系统信息卡。
pub(crate) fn system_card(address: &str, s: &StatusSummary, tokens: &Tokens) -> AnyElement {
    let stats = &s.stats;
    let host = dash(&stats.hostname);
    card_shell(tokens)
        .child(card_title(
            Ico::Server,
            t(XtOvMsg::SystemInfo),
            None,
            tokens,
        ))
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap_x_3()
                .gap_y_1()
                .child(kv(t(XtOvMsg::Address), dash(address), tokens, 0))
                .child(kv(t(XtOvMsg::Hostname), host, tokens, 1))
                .child(kv(t(XtOvMsg::Os), dash(&stats.os_name), tokens, 2))
                .child(kv(t(XtOvMsg::Timezone), dash(&stats.timezone), tokens, 3))
                .child(kv(
                    t(XtOvMsg::Uptime),
                    stats
                        .uptime_secs
                        .map_or_else(|| "--".to_owned(), uptime_label),
                    tokens,
                    4,
                )),
        )
        .into_any_element()
}

/// 内存明细：已用 / 缓存 / 空闲。
pub(crate) fn memory_card(s: &StatusSummary, tokens: &Tokens) -> AnyElement {
    let stats = &s.stats;
    let mib = |v: Option<u64>| mib_gb_label(v.map(|v| v as f64), 1);
    let total = stats.mem_total_mib.unwrap_or(0).max(1) as f32;
    let frac = |v: Option<u64>| v.map_or(0.0, |v| (v as f32 / total).clamp(0.0, 1.0));
    let used_color = tokens.accent;
    let cached_color = tokens.dot_connecting;
    let free_color = tokens.dot_connected;
    let item = |color: Hsla, label: &'static str, value: String| {
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_0p5()
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .text_xs_ui()
                    .text_color(tokens.text_muted)
                    .child(div().size(px(7.0)).rounded_full().bg(color))
                    .child(label),
            )
            .child(div().truncate().text_sm().child(SharedString::from(value)))
    };
    card_shell(tokens)
        .child(card_title(
            Ico::Database,
            t(XtOvMsg::MemoryDetail),
            Some(mib(stats.mem_total_mib)),
            tokens,
        ))
        .child(
            h_flex()
                .h(px(6.0))
                .w_full()
                .rounded_full()
                .overflow_hidden()
                .bg(tokens.subtle)
                .child(
                    div()
                        .h_full()
                        .w(::gpui::relative(frac(stats.mem_used_mib)))
                        .bg(used_color),
                )
                .child(
                    div()
                        .h_full()
                        .w(::gpui::relative(frac(stats.mem_cached_mib)))
                        .bg(cached_color),
                )
                .child(
                    div()
                        .h_full()
                        .w(::gpui::relative(frac(stats.mem_free_mib)))
                        .bg(free_color),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .child(item(used_color, t(XtOvMsg::Used), mib(stats.mem_used_mib)))
                .child(item(
                    cached_color,
                    t(XtOvMsg::Cached),
                    mib(stats.mem_cached_mib),
                ))
                .child(item(free_color, t(XtOvMsg::Free), mib(stats.mem_free_mib))),
        )
        .into_any_element()
}

/// CPU 走势：最近的总 CPU 使用率，纵轴固定 0–100%。
pub(crate) fn cpu_trend_card(
    s: &StatusSummary,
    history: &VecDeque<u8>,
    tokens: &Tokens,
) -> AnyElement {
    let current = s
        .stats
        .cpu_percent
        .map_or_else(|| "--".to_owned(), |p| format!("{p}%"));
    let body: AnyElement = if history.len() < 2 {
        div()
            .h(px(48.0))
            .flex()
            .items_center()
            .typo(Role::Caption, tokens)
            .text_color(tokens.text_muted)
            .child(t(OverviewMsg::Accumulating))
            .into_any_element()
    } else {
        let points: Vec<f32> = history.iter().map(|p| f32::from((*p).min(100))).collect();
        let line = tokens.accent;
        let fill = tokens.accent_soft;
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let width = f32::from(bounds.size.width);
                let height = f32::from(bounds.size.height);
                let slots = points.len().max(30);
                let step = width / (slots as f32 - 1.0);
                let offset = width - step * (points.len() as f32 - 1.0);
                let at = |i: usize, v: f32| {
                    point(
                        bounds.origin.x + px(offset + i as f32 * step),
                        bounds.origin.y + px(height - 2.0 - v / 100.0 * (height - 4.0)),
                    )
                };
                let mut area = PathBuilder::fill();
                area.move_to(point(at(0, 0.0).x, bounds.origin.y + px(height)));
                for (i, v) in points.iter().enumerate() {
                    area.line_to(at(i, *v));
                }
                area.line_to(point(
                    at(points.len() - 1, 0.0).x,
                    bounds.origin.y + px(height),
                ));
                if let Ok(area) = area.build() {
                    window.paint_path(area, fill);
                }
                let mut path = PathBuilder::stroke(px(1.5));
                for (i, v) in points.iter().enumerate() {
                    if i == 0 {
                        path.move_to(at(i, *v));
                    } else {
                        path.line_to(at(i, *v));
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, line);
                }
            },
        )
        .h(px(48.0))
        .w_full()
        .into_any_element()
    };
    card_shell(tokens)
        .child(card_title(
            Ico::CircleGauge,
            t(XtOvMsg::CpuTrend),
            Some(current),
            tokens,
        ))
        .child(body)
        .into_any_element()
}

/// 网络一节里补的累计流量（所有物理网卡开机以来合计）。
pub(crate) fn network_totals(s: &StatusSummary, tokens: &Tokens) -> AnyElement {
    let stats = &s.stats;
    let rate = s.net_rate;
    let row = |label: &'static str, speed: Option<f64>, total: u64, color: Hsla| {
        h_flex()
            .gap_2()
            .items_center()
            .text_xs_ui()
            .child(div().w(px(36.0)).flex_none().text_color(color).child(label))
            .child(
                div()
                    .flex_1()
                    .child(speed.map_or_else(|| "—".to_owned(), crate::format::speed)),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(tokens.text_muted)
                    .child(crate::format::traffic(total)),
            )
    };
    v_flex()
        .gap_0p5()
        .pb_1()
        .child(
            h_flex()
                .gap_2()
                .text_size(crate::typography::ui_text_px(10.0))
                .text_color(tokens.text_muted)
                .child(div().w(px(36.0)).flex_none())
                .child(div().flex_1())
                .child(div().flex_none().child(t(XtOvMsg::TotalTraffic))),
        )
        .child(row(
            t(XtOvMsg::Upload),
            rate.map(|(_, tx)| tx),
            stats.net_tx_total,
            tokens.accent,
        ))
        .child(row(
            t(XtOvMsg::Download),
            rate.map(|(rx, _)| rx),
            stats.net_rx_total,
            tokens.dot_connected,
        ))
        .into_any_element()
}

fn io_label(rate: Option<f64>) -> String {
    rate.map_or_else(|| "—".to_owned(), crate::format::speed)
}

/// 每个分区一张小卡：挂载点、类型、用量条、读/s、写/s。
pub(crate) fn partition_cards(s: &StatusSummary, tokens: &Tokens) -> AnyElement {
    v_flex()
        .gap_1p5()
        .children(s.stats.mounts.iter().enumerate().map(|(index, mount)| {
            let name = mount.mount.clone();
            let fs = if mount.fs_type.is_empty() {
                "-".to_owned()
            } else {
                mount.fs_type.clone()
            };
            v_flex()
                .gap_1()
                .px_2()
                .py_1p5()
                .rounded(::gpui::px(crate::app_theme::CARD_RADIUS))
                .border_1()
                .border_color(tokens.border)
                .bg(tokens.surface)
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .justify_between()
                        .text_xs_ui()
                        .child(
                            div()
                                .id(("xt-part-name", index))
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .tooltip(move |window, cx| {
                                    Tooltip::new(name.clone()).build(window, cx)
                                })
                                .child(SharedString::from(mount.mount.clone())),
                        )
                        .child(
                            div()
                                .flex_none()
                                .px_1p5()
                                .rounded_full()
                                .bg(tokens.subtle)
                                .text_color(tokens.text_muted)
                                .text_size(crate::typography::ui_text_px(10.0))
                                .child(SharedString::from(fs)),
                        ),
                )
                .child(super::overview::xt_bar(mount.percent, tokens))
                .child(
                    h_flex()
                        .justify_between()
                        .gap_2()
                        .text_size(crate::typography::ui_text_px(10.0))
                        .text_color(tokens.text_muted)
                        .child(format!("{}%", mount.percent))
                        .child(format!(
                            "{} / {}",
                            mib_gb_label(Some(mount.used_mib), 1),
                            mib_gb_label(Some(mount.total_mib), 1)
                        )),
                )
                .child(
                    h_flex()
                        .gap_3()
                        .text_size(crate::typography::ui_text_px(10.0))
                        .child(
                            h_flex()
                                .gap_1()
                                .child(div().text_color(tokens.text_muted).child(t(XtOvMsg::Read)))
                                .child(io_label(mount.read_bps)),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .child(div().text_color(tokens.text_muted).child(t(XtOvMsg::Write)))
                                .child(io_label(mount.write_bps)),
                        ),
                )
        }))
        .into_any_element()
}

impl MainWindow {
    pub(super) fn xt_cards(&mut self) -> CardConfig {
        self.xt_overview.ensure_loaded();
        self.xt_overview.clone()
    }

    fn xt_toggle_cards_panel(&mut self, cx: &mut Context<Self>) {
        self.xt_overview.ensure_loaded();
        self.xt_overview.panel_open = !self.xt_overview.panel_open;
        cx.notify();
    }

    fn xt_toggle_card(&mut self, card: Card, cx: &mut Context<Self>) {
        self.xt_overview.ensure_loaded();
        if self.xt_overview.hidden.contains(&card) {
            self.xt_overview.hidden.retain(|c| *c != card);
        } else {
            self.xt_overview.hidden.push(card);
        }
        self.xt_overview.save();
        cx.notify();
    }

    pub(super) fn xt_drop_card(&mut self, dragged: Card, target: Card, cx: &mut Context<Self>) {
        self.xt_overview.ensure_loaded();
        move_card(&mut self.xt_overview.order, dragged, target);
        self.xt_overview.save();
        cx.notify();
    }

    fn xt_reset_cards(&mut self, cx: &mut Context<Self>) {
        self.xt_overview.order = Card::DEFAULT_ORDER.to_vec();
        self.xt_overview.hidden.clear();
        self.xt_overview.save();
        cx.notify();
    }

    /// 监控标题栏上的「配置卡片」按钮。
    pub(super) fn xt_cards_button(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity();
        let open = self.xt_overview.panel_open;
        let hover = tokens.hover;
        div()
            .id("xt-overview-cards")
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded_full()
            .cursor_pointer()
            .text_color(if open {
                tokens.accent
            } else {
                tokens.text_muted
            })
            .when(open, |d| d.bg(tokens.accent_soft))
            .hover(move |style| style.bg(hover))
            .tooltip(|window, cx| Tooltip::new(t(XtOvMsg::ConfigureTip)).build(window, cx))
            .child(Icon::new(Ico::SlidersHorizontal).size_4())
            .on_click(move |_, _, cx| {
                entity.update(cx, |this, cx| this.xt_toggle_cards_panel(cx));
            })
            .into_any_element()
    }

    /// 卡片配置面板：系统信息固定；其余可勾选显示、拖动排序。
    pub(super) fn xt_cards_panel(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.xt_overview.panel_open {
            return None;
        }
        self.xt_overview.ensure_loaded();
        let entity = cx.entity();
        let hover = tokens.hover;
        let order = self.xt_overview.order.clone();
        let hidden = self.xt_overview.hidden.clone();
        let rows = order.into_iter().enumerate().map(|(index, card)| {
            let shown = !hidden.contains(&card);
            let toggle_entity = entity.clone();
            let drop_entity = entity.clone();
            let accent = tokens.accent;
            h_flex()
                .id(("xt-card-row", index))
                .gap_2()
                .items_center()
                .px_2()
                .py_0p5()
                .rounded(::gpui::px(crate::app_theme::CARD_RADIUS))
                .drag_over::<DragCard>(move |style, _, _, _| style.bg(accent.opacity(0.15)))
                .on_drop::<DragCard>(move |dragged: &DragCard, _, cx| {
                    let dragged = dragged.0;
                    drop_entity.update(cx, |this, cx| this.xt_drop_card(dragged, card, cx));
                })
                .child(
                    div()
                        .id(("xt-card-grip", index))
                        .cursor_grab()
                        .text_color(tokens.text_muted)
                        .tooltip(|window, cx| Tooltip::new(t(XtOvMsg::DragTip)).build(window, cx))
                        .child(Icon::new(Ico::GripVertical).size_3p5())
                        .on_drag(DragCard(card), |drag, _, _, cx| {
                            cx.stop_propagation();
                            cx.new(|_| drag.clone())
                        }),
                )
                .child(
                    div()
                        .id(("xt-card-toggle", index))
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1p5()
                        .items_center()
                        .cursor_pointer()
                        .text_xs_ui()
                        .rounded_full()
                        .hover(move |style| style.bg(hover))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(14.0))
                                .rounded_full()
                                .border_1()
                                .border_color(if shown {
                                    tokens.accent
                                } else {
                                    tokens.text_muted
                                })
                                .when(shown, |d| d.bg(tokens.accent))
                                .when(shown, |d| {
                                    d.child(
                                        Icon::new(Ico::Check).size_3().text_color(tokens.on_accent),
                                    )
                                }),
                        )
                        .child(card.label())
                        .on_click(move |_, _, cx| {
                            toggle_entity.update(cx, |this, cx| this.xt_toggle_card(card, cx));
                        }),
                )
        });
        let reset_entity = entity.clone();
        Some(
            v_flex()
                .id("xt-overview-cards-panel")
                .flex_none()
                .py_1()
                .border_b_1()
                .border_color(tokens.border)
                .child(
                    h_flex()
                        .px_3()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .typo(Role::Caption, tokens)
                                .text_color(tokens.text_muted)
                                .child(t(XtOvMsg::Cards)),
                        )
                        .child(
                            div()
                                .id("xt-cards-reset")
                                .px_1p5()
                                .rounded_full()
                                .cursor_pointer()
                                .text_xs_ui()
                                .text_color(tokens.accent)
                                .hover(move |style| style.bg(hover))
                                .child(t(XtOvMsg::Reset))
                                .on_click(move |_, _, cx| {
                                    reset_entity.update(cx, |this, cx| this.xt_reset_cards(cx));
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .px_2()
                        .py_0p5()
                        .text_xs_ui()
                        .child(Icon::new(Ico::Pin).size_3p5().text_color(tokens.text_muted))
                        .child(div().flex_1().child(t(XtOvMsg::SystemInfo)))
                        .child(
                            div()
                                .text_color(tokens.text_muted)
                                .text_size(crate::typography::ui_text_px(10.0))
                                .child(t(XtOvMsg::Locked)),
                        ),
                )
                .children(rows)
                .into_any_element(),
        )
    }
}

/// CPU 历史最多记这么多个点（和网速曲线一样，3 秒一次 ≈ 6 分钟）。
pub(crate) const CPU_HISTORY_MAX: usize = super::overview::NET_HISTORY_MAX;

pub(crate) fn push_cpu_point(history: &mut VecDeque<u8>, point: u8) {
    if history.len() >= CPU_HISTORY_MAX {
        history.pop_front();
    }
    history.push_back(point);
}

#[cfg(test)]
mod tests {
    use super::{Card, move_card, normalize_order};

    #[test]
    fn a_saved_order_is_completed_and_deduplicated() {
        let order = normalize_order(&[Card::Nics, Card::Nics, Card::Rings]);
        assert_eq!(order.len(), Card::DEFAULT_ORDER.len());
        assert_eq!(order[0], Card::Nics);
        assert_eq!(order[1], Card::Rings);
    }

    #[test]
    fn dropping_a_card_moves_it_next_to_the_target() {
        let mut order = Card::DEFAULT_ORDER.to_vec();
        move_card(&mut order, Card::Nics, Card::Rings);
        assert_eq!(order[0], Card::Nics);
        assert_eq!(order[1], Card::Rings);
        move_card(&mut order, Card::Nics, Card::Storage);
        let nics = order.iter().position(|c| *c == Card::Nics).unwrap();
        let storage = order.iter().position(|c| *c == Card::Storage).unwrap();
        assert_eq!(nics, storage + 1);
    }
}
