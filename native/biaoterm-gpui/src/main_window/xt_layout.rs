//! 标题栏 / 底部命令栏 / 主机页上补的 XTerminal 风格入口，全部加在旁边：
//!
//! - 标题栏右侧多两个分屏按钮（左右分屏、上下分屏），和快捷键、右键菜单走同一个 `split_active`；
//! - 标题栏右侧多一个「布局」菜单：保存 / 恢复布局，范围「全局共用」或「每个连接独立」；
//! - 底部快捷命令栏多一个「悬浮」按钮：命令栏改成浮在终端右下角的小卡片，不占终端高度；
//!   悬浮卡片上有「回到底部」按钮。原来的底部命令栏不变；
//! - 主机页多一个「批量选择」按钮：勾选多台主机后一次复制或删除（删除前确认）。

use crate::typography::UiTextXs as _;
use std::collections::{BTreeMap, HashSet};

use ::gpui::{SharedString, Window, px};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};

use super::MainWindow;
use super::modal::{Confirm, ConfirmAction, Modal};
use super::nav::MainView;
use crate::app_theme::Tokens;
use crate::i18n::{Msg, t};
use crate::icons::Ico;
use crate::split_tree::Axis;
use crate::typography::{Role, Typo as _};

#[derive(Clone, Copy, Debug)]
enum XtMsg {
    SplitRight,
    SplitDown,
    Layout,
    SaveLayout,
    RestoreLayout,
    ScopeGlobal,
    ScopePerHost,
    LayoutSaved,
    LayoutRestored,
    NoSavedLayout,
    FloatQuick,
    DockQuick,
    Batch,
    BatchExit,
    SelectedPrefix,
    SelectedSuffix,
    SelectAll,
    DuplicateSelected,
    DeleteSelected,
    DuplicatedPrefix,
    DuplicatedSuffix,
    DeleteSelectedTitlePrefix,
    DeleteSelectedTitleSuffix,
    DeleteSelectedBody,
    MaskData,
    ShowData,
}

impl Msg for XtMsg {
    fn zh(&self) -> &'static str {
        match self {
            Self::SplitRight => "左右分屏（Ctrl+Shift+D）",
            Self::SplitDown => "上下分屏（Ctrl+Shift+E）",
            Self::Layout => "布局",
            Self::SaveLayout => "保存布局",
            Self::RestoreLayout => "恢复布局",
            Self::ScopeGlobal => "全局共用",
            Self::ScopePerHost => "每个连接独立",
            Self::LayoutSaved => "已保存布局",
            Self::LayoutRestored => "已恢复布局",
            Self::NoSavedLayout => "还没有保存过布局",
            Self::FloatQuick => "悬浮显示快捷命令（不占终端高度）",
            Self::DockQuick => "回到底部命令栏",
            Self::Batch => "批量选择",
            Self::BatchExit => "退出批量选择",
            Self::SelectedPrefix => "已选 ",
            Self::SelectedSuffix => " 台",
            Self::SelectAll => "全选",
            Self::DuplicateSelected => "复制所选",
            Self::DeleteSelected => "删除所选",
            Self::DuplicatedPrefix => "已复制 ",
            Self::DuplicatedSuffix => " 台主机",
            Self::DeleteSelectedTitlePrefix => "删除选中的 ",
            Self::DeleteSelectedTitleSuffix => " 台主机？",
            Self::DeleteSelectedBody => "删除后不能恢复；它们保存的密码按单台删除的同样规则处理。",
            Self::MaskData => "去敏",
            Self::ShowData => "恢复数据显示",
        }
    }

    fn en(&self) -> &'static str {
        match self {
            Self::SplitRight => "Split left/right (Ctrl+Shift+D)",
            Self::SplitDown => "Split top/bottom (Ctrl+Shift+E)",
            Self::Layout => "Layout",
            Self::SaveLayout => "Save layout",
            Self::RestoreLayout => "Restore layout",
            Self::ScopeGlobal => "Shared by all",
            Self::ScopePerHost => "Per connection",
            Self::LayoutSaved => "Layout saved",
            Self::LayoutRestored => "Layout restored",
            Self::NoSavedLayout => "No saved layout yet",
            Self::FloatQuick => "Float quick commands (does not take terminal height)",
            Self::DockQuick => "Back to the bottom bar",
            Self::Batch => "Batch select",
            Self::BatchExit => "Exit batch select",
            Self::SelectedPrefix => "",
            Self::SelectedSuffix => " selected",
            Self::SelectAll => "Select all",
            Self::DuplicateSelected => "Duplicate selected",
            Self::DeleteSelected => "Delete selected",
            Self::DuplicatedPrefix => "Duplicated ",
            Self::DuplicatedSuffix => " hosts",
            Self::DeleteSelectedTitlePrefix => "Delete ",
            Self::DeleteSelectedTitleSuffix => " selected hosts?",
            Self::DeleteSelectedBody => {
                "This cannot be undone; saved passwords follow the same rules as deleting one host."
            }
            Self::MaskData => "Mask",
            Self::ShowData => "Show data",
        }
    }
}

/// 保存下来的分屏形状：只记方向、比例和嵌套，不记窗格编号。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum SplitShape {
    Pane,
    Split {
        /// `true` = 上下分屏（`Axis::Y`），`false` = 左右分屏。
        down: bool,
        ratio: f32,
        first: Box<SplitShape>,
        second: Box<SplitShape>,
    },
}

impl SplitShape {
    pub(crate) fn of_tree(node: &crate::split_tree::Node) -> Self {
        use crate::split_tree::Node;
        match node {
            Node::Pane(_) => SplitShape::Pane,
            Node::Split(split) => SplitShape::Split {
                down: split.axis == Axis::Y,
                ratio: split.ratio,
                first: Box::new(SplitShape::of_tree(&split.first)),
                second: Box::new(SplitShape::of_tree(&split.second)),
            },
        }
    }
}

const LAYOUT_KEY: &str = "layout.xt_saved_layouts";
const QUICK_FLOAT_KEY: &str = "layout.quick_bar_floating";

/// 一份保存下来的布局：只记现有停靠面板的开关和宽度，不改停靠本身。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct LayoutSnapshot {
    pub ai_open: bool,
    pub files_open: bool,
    pub overview_open: bool,
    pub tree_collapsed: bool,
    pub quick_open: bool,
    pub compose_open: bool,
    pub quick_floating: bool,
    pub ai_width: f32,
    pub sftp_width: f32,
    pub overview_width: f32,
    pub tree_width: f32,
    /// 活动标签的分屏形状。旧的保存没有这一项：恢复时不动分屏。
    #[serde(default)]
    pub split: Option<SplitShape>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct SavedLayouts {
    /// `true` = 每个连接独立，`false` = 全局共用。
    #[serde(default)]
    per_host: bool,
    #[serde(default)]
    global: Option<LayoutSnapshot>,
    #[serde(default)]
    hosts: BTreeMap<String, LayoutSnapshot>,
}

#[derive(Default)]
pub(crate) struct XtState {
    /// 快捷命令栏悬浮显示。
    pub quick_floating: bool,
    settings_loaded: bool,
    /// 主机页批量选择模式。
    pub batch_mode: bool,
    pub batch_selected: HashSet<i64>,
    /// 标题栏「布局」菜单是否展开。
    layout_menu_open: bool,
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
        tracing::warn!(%err, "保存设置失败");
    }
}

fn load_layouts() -> SavedLayouts {
    read_setting(LAYOUT_KEY)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn store_layouts(saved: &SavedLayouts) {
    if let Ok(text) = serde_json::to_string(saved) {
        write_setting(LAYOUT_KEY, &text);
    }
}

impl MainWindow {
    fn xt_load_settings(&mut self) {
        if !self.xt.settings_loaded {
            self.xt.settings_loaded = true;
            self.xt.quick_floating = read_setting(QUICK_FLOAT_KEY).as_deref() == Some("true");
        }
    }

    pub(super) fn xt_quick_floating(&mut self) -> bool {
        self.xt_load_settings();
        self.xt.quick_floating
    }

    pub(super) fn xt_set_quick_floating(&mut self, floating: bool, cx: &mut Context<Self>) {
        self.xt_load_settings();
        self.xt.quick_floating = floating;
        write_setting(QUICK_FLOAT_KEY, if floating { "true" } else { "false" });
        cx.notify();
    }

    // ---- 布局保存 / 恢复 ----

    fn xt_capture_layout(&self, cx: &App) -> LayoutSnapshot {
        let tab = self.workspace.read(cx).active_tab_id();
        let bars = self.bar_settings();
        LayoutSnapshot {
            ai_open: self.docks.ai_open,
            files_open: self.docks.sftp_open_for(tab),
            overview_open: self.docks.overview_open_for(tab),
            tree_collapsed: self.tree.collapsed,
            quick_open: bars.quick_open,
            compose_open: bars.compose_open,
            quick_floating: self.xt.quick_floating,
            ai_width: bars.ai_width,
            sftp_width: bars.sftp_width,
            overview_width: bars.overview_width,
            tree_width: self.tree.width,
            split: self
                .workspace
                .read(cx)
                .active_split_tree()
                .map(|tree| SplitShape::of_tree(&tree)),
        }
    }

    fn xt_active_host(&self, cx: &App) -> Option<i64> {
        self.workspace.read(cx).active_host_id()
    }

    pub(super) fn xt_save_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.xt_load_settings();
        let snapshot = self.xt_capture_layout(cx);
        let mut saved = load_layouts();
        if saved.per_host {
            let Some(host) = self.xt_active_host(cx) else {
                self.notice(t(XtMsg::NoSavedLayout), window, cx);
                return;
            };
            saved.hosts.insert(host.to_string(), snapshot);
        } else {
            saved.global = Some(snapshot);
        }
        store_layouts(&saved);
        self.notice(t(XtMsg::LayoutSaved), window, cx);
    }

    pub(super) fn xt_restore_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = load_layouts();
        let snapshot = if saved.per_host {
            self.xt_active_host(cx)
                .and_then(|host| saved.hosts.get(&host.to_string()).cloned())
                .or(saved.global.clone())
        } else {
            saved.global.clone()
        };
        let Some(snapshot) = snapshot else {
            self.notice(t(XtMsg::NoSavedLayout), window, cx);
            return;
        };
        self.docks.ai_open = snapshot.ai_open;
        if let Some(tab) = self.workspace.read(cx).active_tab_id() {
            self.docks.set_sftp_open_for(tab, snapshot.files_open);
            self.docks
                .set_overview_open_for(tab, snapshot.overview_open);
        }
        if self.tree.collapsed != snapshot.tree_collapsed {
            self.tree.collapsed = snapshot.tree_collapsed;
            self.save_layout();
        }
        self.tree.width = snapshot.tree_width;
        self.save_layout();
        let _ = self.store.write_bar_setting(|db| {
            super::bar_settings::write_bool(
                db,
                super::bar_settings::QUICK_BAR,
                snapshot.quick_open,
            )?;
            super::bar_settings::write_bool(
                db,
                super::bar_settings::COMPOSE_BAR,
                snapshot.compose_open,
            )?;
            super::bar_settings::write_number(
                db,
                super::panel_width::PanelKind::Ai.setting_key(),
                snapshot.ai_width,
            )?;
            super::bar_settings::write_number(
                db,
                super::panel_width::PanelKind::Sftp.setting_key(),
                snapshot.sftp_width,
            )?;
            super::bar_settings::write_number(
                db,
                super::panel_width::PanelKind::Overview.setting_key(),
                snapshot.overview_width,
            )
        });
        self.xt_set_quick_floating(snapshot.quick_floating, cx);
        if let Some(split) = snapshot.split.clone() {
            self.workspace
                .update(cx, |ws, cx| ws.restore_active_split(&split, cx));
        }
        self.notice(t(XtMsg::LayoutRestored), window, cx);
        cx.notify();
    }

    fn xt_set_layout_scope(&mut self, per_host: bool, cx: &mut Context<Self>) {
        let mut saved = load_layouts();
        saved.per_host = per_host;
        store_layouts(&saved);
        cx.notify();
    }

    // ---- 标题栏按钮 ----

    /// 标题栏右侧补的分屏按钮和布局菜单（只在终端页显示）。
    pub(super) fn xt_titlebar_tools(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.nav.view != MainView::Terminal {
            return Vec::new();
        }
        let entity = cx.entity();
        let hover = tokens.hover;
        let text = tokens.text;
        let muted = tokens.text_muted;
        let button = |id: &'static str, icon: Ico, tip: &'static str| {
            div()
                .id(id)
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .size(px(26.0))
                .rounded_full()
                .cursor_pointer()
                .text_color(muted)
                .hover(move |style| style.bg(hover).text_color(text))
                .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                .child(Icon::new(icon).size_4())
        };
        let split_right = {
            let entity = entity.clone();
            button("xt-split-right", Ico::Columns2, t(XtMsg::SplitRight)).on_click(
                move |_, _, cx| {
                    entity.update(cx, |this, cx| {
                        this.workspace
                            .update(cx, |ws, cx| ws.split_active(Axis::X, cx));
                        cx.notify();
                    });
                },
            )
        };
        let split_down = {
            let entity = entity.clone();
            button("xt-split-down", Ico::Rows2, t(XtMsg::SplitDown)).on_click(move |_, _, cx| {
                entity.update(cx, |this, cx| {
                    this.workspace
                        .update(cx, |ws, cx| ws.split_active(Axis::Y, cx));
                    cx.notify();
                });
            })
        };
        let layout = button("xt-layout-menu", Ico::LayoutDashboard, t(XtMsg::Layout))
            .when(self.xt.layout_menu_open, |d| {
                d.bg(tokens.accent_soft).text_color(tokens.accent)
            })
            .on_click(move |_, _, cx| {
                entity.update(cx, |this, cx| {
                    this.xt.layout_menu_open = !this.xt.layout_menu_open;
                    cx.notify();
                });
            });
        vec![
            split_right.into_any_element(),
            split_down.into_any_element(),
            layout.into_any_element(),
        ]
    }

    /// 标题栏「布局」按钮展开的小菜单：保存 / 恢复布局，以及全局共用 / 每个连接独立。
    pub(super) fn xt_layout_menu_overlay(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.xt.layout_menu_open || self.nav.view != MainView::Terminal {
            return None;
        }
        let per_host = load_layouts().per_host;
        let hover = tokens.hover;
        let row = |id: &'static str, icon: Ico, label: &'static str, checked: Option<bool>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .rounded(px(crate::app_theme::CARD_RADIUS))
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .child(
                    div()
                        .w(px(14.0))
                        .flex_none()
                        .when(checked == Some(true), |d| {
                            d.child(Icon::new(Ico::Check).size_3p5().text_color(tokens.accent))
                        }),
                )
                .child(Icon::new(icon).size_3p5().text_color(tokens.text_muted))
                .child(label)
        };
        let item = |id: &'static str,
                    icon: Ico,
                    label: &'static str,
                    checked: Option<bool>,
                    action: u8| {
            let entity = cx.entity();
            row(id, icon, label, checked).on_click(move |_, window, cx| {
                entity.update(cx, |this, cx| {
                    this.xt.layout_menu_open = false;
                    match action {
                        0 => this.xt_save_layout(window, cx),
                        1 => this.xt_restore_layout(window, cx),
                        2 => this.xt_set_layout_scope(false, cx),
                        _ => this.xt_set_layout_scope(true, cx),
                    }
                    cx.notify();
                });
            })
        };
        let close = cx.entity();
        Some(
            div()
                .id("xt-layout-menu-layer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    close.update(cx, |this, cx| {
                        this.xt.layout_menu_open = false;
                        cx.notify();
                    });
                })
                .child(
                    v_flex()
                        .id("xt-layout-menu-panel")
                        .occlude()
                        .absolute()
                        .top(px(6.0))
                        .right(px(150.0))
                        .min_w(px(190.0))
                        .p_1()
                        .gap_0p5()
                        .rounded(px(crate::app_theme::CARD_RADIUS))
                        .border_1()
                        .border_color(tokens.border)
                        .bg(tokens.surface)
                        .shadow_lg()
                        .text_sm()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(item(
                            "xt-layout-save",
                            Ico::Save,
                            t(XtMsg::SaveLayout),
                            None,
                            0,
                        ))
                        .child(item(
                            "xt-layout-restore",
                            Ico::RotateCcw,
                            t(XtMsg::RestoreLayout),
                            None,
                            1,
                        ))
                        .child(div().h(px(1.0)).mx_1().my_0p5().bg(tokens.divider))
                        .child(item(
                            "xt-layout-global",
                            Ico::Globe,
                            t(XtMsg::ScopeGlobal),
                            Some(!per_host),
                            2,
                        ))
                        .child(item(
                            "xt-layout-per-host",
                            Ico::Server,
                            t(XtMsg::ScopePerHost),
                            Some(per_host),
                            3,
                        )),
                )
                .into_any_element(),
        )
    }

    // ---- 快捷命令悬浮 ----

    /// 命令栏上的「悬浮」按钮。
    pub(super) fn xt_quick_float_button(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entity = cx.entity();
        let hover = tokens.hover;
        div()
            .id("xt-quick-float")
            .occlude()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded_full()
            .cursor_pointer()
            .text_color(tokens.text_muted)
            .hover(move |style| style.bg(hover).text_color(tokens.text))
            .tooltip(|window, cx| Tooltip::new(t(XtMsg::FloatQuick)).build(window, cx))
            .child(Icon::new(Ico::PictureInPicture2).size_4())
            .on_click(move |_, _, cx| {
                entity.update(cx, |this, cx| this.xt_set_quick_floating(true, cx));
            })
            .into_any_element()
    }

    /// 悬浮的快捷命令卡片：浮在终端区域右下角，不占高度。命令栏关着时不画。
    pub(super) fn xt_quick_float_overlay(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.xt_quick_floating() || !self.quick_bar_open() {
            return None;
        }
        let entity = cx.entity();
        let settings = self.bar_settings().clone();
        let shown: Vec<super::quick_commands::QuickCommand> =
            super::quick_commands::commands_in_group(&settings.commands, &settings.group)
                .into_iter()
                .cloned()
                .collect();
        let managing = self.panels.visible() == Some(super::side_panel::QUICK_COMMANDS);
        let broadcast = self.workspace.read(cx).broadcast_on();
        // 概览停在终端右边：卡片右边缘让出概览宽度，不压在监控上。
        let overview_inset = if self.overview_open(cx) {
            self.overview_width_now(cx)
        } else {
            0.0
        };
        let pane_count = self.workspace.read(cx).pane_count();
        let buttons = shown
            .iter()
            .enumerate()
            .map(|(index, command)| self.render_quick_button(index, command, tokens, cx))
            .collect::<Vec<_>>();
        let dock_back = {
            let entity = entity.clone();
            let hover = tokens.hover;
            div()
                .id("xt-quick-dock")
                .occlude()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .rounded_full()
                .cursor_pointer()
                .text_color(tokens.text_muted)
                .hover(move |style| style.bg(hover).text_color(tokens.text))
                .tooltip(|window, cx| Tooltip::new(t(XtMsg::DockQuick)).build(window, cx))
                .child(Icon::new(Ico::PanelBottom).size_4())
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| this.xt_set_quick_floating(false, cx));
                })
        };
        Some(
            v_flex()
                .id("xt-quick-float-card")
                .occlude()
                .absolute()
                .right(px(12.0 + overview_inset))
                .bottom(px(12.0))
                .max_w(px(420.0))
                .max_h(px(220.0))
                .gap_1()
                .p_1p5()
                .rounded(::gpui::px(crate::app_theme::CARD_RADIUS))
                .border_1()
                .border_color(tokens.border)
                .bg(tokens.surface)
                .shadow_lg()
                .text_xs_ui()
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(Self::quick_manage_button(&entity, managing, tokens))
                        .child(Self::quick_create_button(&entity, tokens))
                        .child(div().flex_1())
                        .child(Self::quick_broadcast_button(
                            &entity, false, broadcast, pane_count, tokens,
                        ))
                        .child(dock_back),
                )
                .child(
                    div()
                        .id("xt-quick-float-list")
                        .flex()
                        .flex_wrap()
                        .gap_0p5()
                        .overflow_y_scroll()
                        .children(buttons)
                        .when(shown.is_empty(), |d| {
                            d.child(
                                div()
                                    .px_2()
                                    .text_color(tokens.text_muted)
                                    .child(t(super::bars::BarsMsg::EmptyHint)),
                            )
                        }),
                )
                .into_any_element(),
        )
    }

    // ---- 主机页批量选择 ----

    pub(super) fn xt_toggle_batch(&mut self, cx: &mut Context<Self>) {
        self.xt.batch_mode = !self.xt.batch_mode;
        self.xt.batch_selected.clear();
        cx.notify();
    }

    pub(super) fn xt_batch_toggle_host(&mut self, id: i64, cx: &mut Context<Self>) {
        if !self.xt.batch_selected.remove(&id) {
            self.xt.batch_selected.insert(id);
        }
        cx.notify();
    }

    fn xt_batch_duplicate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<i64> = self
            .store
            .hosts()
            .iter()
            .map(|h| h.id)
            .filter(|id| self.xt.batch_selected.contains(id))
            .collect();
        let mut done = 0usize;
        for id in ids {
            let Some(host) = self.store.host(id).cloned() else {
                continue;
            };
            let note = self.store.note_of(id).map(str::to_owned);
            let mut draft = super::host_store::draft_of_host(&host);
            draft.id = None;
            draft.protocol = Some(host.protocol.clone());
            draft.name = format!("{} 副本", host.name);
            match self.store.save_host(&draft) {
                Ok(saved) => {
                    if let Some(note) = note.as_deref() {
                        let _ = self.store.set_host_note(saved.id, note);
                    }
                    done += 1;
                }
                Err(err) => self.notice_error(&err, window, cx),
            }
        }
        self.xt.batch_selected.clear();
        self.notice(
            &format!(
                "{}{done}{}",
                t(XtMsg::DuplicatedPrefix),
                t(XtMsg::DuplicatedSuffix)
            ),
            window,
            cx,
        );
        cx.notify();
    }

    fn xt_batch_ask_delete(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<i64> = self
            .store
            .hosts()
            .iter()
            .map(|h| h.id)
            .filter(|id| self.xt.batch_selected.contains(id))
            .collect();
        if ids.is_empty() {
            return;
        }
        let names = ids
            .iter()
            .filter_map(|id| self.store.host(*id).map(|h| h.name.clone()))
            .collect::<Vec<_>>()
            .join(crate::i18n::list_sep());
        self.modal = Some(Modal::Confirm(Confirm {
            title: format!(
                "{}{}{}",
                t(XtMsg::DeleteSelectedTitlePrefix),
                ids.len(),
                t(XtMsg::DeleteSelectedTitleSuffix)
            ),
            message: format!("{names}\n{}", t(XtMsg::DeleteSelectedBody)),
            confirm_label: Some(t(XtMsg::DeleteSelected).to_owned()),
            destructive: true,
            action: ConfirmAction::XtDeleteHosts(ids),
        }));
        cx.notify();
    }

    pub(crate) fn xt_do_delete_hosts(
        &mut self,
        ids: &[i64],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for id in ids {
            if self.store.host(*id).is_some() {
                self.do_delete_host(*id, window, cx);
            }
        }
        self.xt.batch_selected.clear();
        cx.notify();
    }

    /// 批量模式下卡片 / 行前面的勾选框。
    pub(super) fn xt_batch_checkbox(
        &self,
        id: i64,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.xt.batch_mode {
            return None;
        }
        let checked = self.xt.batch_selected.contains(&id);
        let entity = cx.entity();
        Some(
            div()
                .id(("xt-batch-check", id as usize))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(20.0))
                .cursor_pointer()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(15.0))
                        .rounded_full()
                        .border_1()
                        .border_color(if checked {
                            tokens.accent
                        } else {
                            tokens.text_muted
                        })
                        .when(checked, |d| d.bg(tokens.accent))
                        .when(checked, |d| {
                            d.child(Icon::new(Ico::Check).size_3().text_color(tokens.on_accent))
                        }),
                )
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    entity.update(cx, |this, cx| this.xt_batch_toggle_host(id, cx));
                })
                .into_any_element(),
        )
    }

    /// 主机页工具栏上的「批量选择」按钮。
    pub(super) fn xt_batch_button(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity();
        let on = self.xt.batch_mode;
        let hover = tokens.hover;
        div()
            .id("xt-vault-batch")
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded_full()
            .cursor_pointer()
            .text_color(if on { tokens.accent } else { tokens.text_muted })
            .when(on, |d| d.bg(tokens.accent_soft))
            .hover(move |style| style.bg(hover))
            .tooltip(move |window, cx| {
                Tooltip::new(if on {
                    t(XtMsg::BatchExit)
                } else {
                    t(XtMsg::Batch)
                })
                .build(window, cx)
            })
            .child(Icon::new(Ico::ListChecks).size_4())
            .on_click(move |_, _, cx| {
                entity.update(cx, |this, cx| this.xt_toggle_batch(cx));
            })
            .into_any_element()
    }

    /// 批量模式下主机页顶部的操作条。`shown` 是当前显示的主机 id。
    pub(super) fn xt_batch_bar(
        &self,
        shown: &[i64],
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.xt.batch_mode {
            return None;
        }
        let entity = cx.entity();
        let count = self.xt.batch_selected.len();
        let hover = tokens.hover;
        let action = |id: &'static str, icon: Ico, label: &'static str, danger: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .py_0p5()
                .rounded_full()
                .cursor_pointer()
                .border_1()
                .border_color(tokens.border)
                .text_color(if danger { tokens.danger } else { tokens.text })
                .when(count == 0, |d| d.opacity(0.5))
                .hover(move |style| style.bg(hover))
                .child(Icon::new(icon).size_3p5())
                .child(label)
        };
        let all = shown.to_vec();
        let select_all = {
            let entity = entity.clone();
            div()
                .id("xt-batch-all")
                .px_2()
                .py_0p5()
                .rounded_full()
                .cursor_pointer()
                .text_color(tokens.accent)
                .hover(move |style| style.bg(hover))
                .child(t(XtMsg::SelectAll))
                .on_click(move |_, _, cx| {
                    let all = all.clone();
                    entity.update(cx, |this, cx| {
                        this.xt.batch_selected.extend(all);
                        cx.notify();
                    });
                })
        };
        let duplicate = {
            let entity = entity.clone();
            action(
                "xt-batch-duplicate",
                Ico::Files,
                t(XtMsg::DuplicateSelected),
                false,
            )
            .on_click(move |_, window, cx| {
                entity.update(cx, |this, cx| this.xt_batch_duplicate(window, cx));
            })
        };
        let delete = {
            let entity = entity.clone();
            action(
                "xt-batch-delete",
                Ico::Trash,
                t(XtMsg::DeleteSelected),
                true,
            )
            .on_click(move |_, _, cx| {
                entity.update(cx, |this, cx| this.xt_batch_ask_delete(cx));
            })
        };
        let exit = {
            let entity = entity.clone();
            div()
                .id("xt-batch-exit")
                .px_2()
                .py_0p5()
                .rounded_full()
                .cursor_pointer()
                .text_color(tokens.text_muted)
                .hover(move |style| style.bg(hover))
                .child(t(XtMsg::BatchExit))
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| this.xt_toggle_batch(cx));
                })
        };
        Some(
            h_flex()
                .id("xt-batch-bar")
                .flex_none()
                .gap_2()
                .items_center()
                .mx_4()
                .mb_2()
                .px_3()
                .py_1p5()
                .rounded_full()
                .bg(tokens.accent_soft)
                .typo(Role::Caption, tokens)
                .child(SharedString::from(format!(
                    "{}{}{}",
                    t(XtMsg::SelectedPrefix),
                    count,
                    t(XtMsg::SelectedSuffix)
                )))
                .child(select_all)
                .child(duplicate)
                .child(delete)
                .child(div().flex_1())
                .child(exit)
                .into_any_element(),
        )
    }

    /// 去敏按钮上显示的文字。
    pub(super) fn xt_mask_label(mask_on: bool) -> &'static str {
        if mask_on {
            t(XtMsg::ShowData)
        } else {
            t(XtMsg::MaskData)
        }
    }
}
