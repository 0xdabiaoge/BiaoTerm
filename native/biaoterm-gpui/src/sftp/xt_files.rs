//! 文件面板（左侧边栏「文件」/ 停靠面板的远端栏）上补的 XTerminal 风格入口，全部是加在旁边的：
//!
//! - 远端栏工具栏下面多一行常驻按钮：新建（文件夹 / 文件）、上传、收藏（目录书签）、下载、更多，外加
//!   「列表 / 树形」切换。原来的右键菜单、拖放上传都照旧。
//! - 可选的树形视图：从 `/` 展开，文件夹前有展开箭头；默认仍是原来的平铺列表。
//! - 目录书签：记下远端目录、点一下跳过去；范围「仅当前服务器」或「全局共享」；可以改名、改范围、删除。
//!   存在本机设置表 `layout.sftp_dir_bookmarks`（JSON），不进同步。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use ::gpui::{MouseButton, SharedString, Window, px};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};

use super::engine::{DropKind, classify_dropped_path};
use super::menu::{MenuAction, Side};
use super::model::Entry;
use super::model::NavMode;
use super::{SftpDemo, SftpMsg};
use crate::app_theme::Tokens;
use crate::i18n::{Msg, t};
use crate::icons::Ico;
use crate::typography::{Role, Typo as _};

/// 本文件的界面文案。
#[derive(Clone, Copy, Debug)]
enum XtFilesMsg {
    New,
    NewFolder,
    NewFile,
    Upload,
    UploadPrompt,
    Bookmarks,
    Download,
    DownloadTip,
    More,
    TreeView,
    ListView,
    TreeShort,
    ListShort,
    BookmarkCurrent,
    NoBookmarks,
    ScopeServer,
    ScopeGlobal,
    Rename,
    Delete,
    Save,
    Cancel,
    BookmarkName,
    BookmarkAdded,
    BookmarkExists,
    BookmarkSaved,
    BookmarkDeleted,
    TreeRoot,
    TreeLoading,
    TreeEmpty,
    TreeFailedPrefix,
    RefreshTree,
    ShowHidden,
    HideHidden,
    Refresh,
    Properties,
}

impl Msg for XtFilesMsg {
    fn zh(&self) -> &'static str {
        match self {
            Self::New => "新建",
            Self::NewFolder => "新建文件夹",
            Self::NewFile => "新建文件",
            Self::Upload => "上传",
            Self::UploadPrompt => "选择要上传的文件或文件夹",
            Self::Bookmarks => "收藏",
            Self::Download => "下载",
            Self::DownloadTip => "下载选中的文件到本地栏目录",
            Self::More => "更多",
            Self::TreeView => "树形视图（从 / 展开）",
            Self::ListView => "列表视图",
            Self::TreeShort => "树形",
            Self::ListShort => "列表",
            Self::BookmarkCurrent => "收藏当前目录",
            Self::NoBookmarks => "还没有收藏的目录",
            Self::ScopeServer => "仅当前服务器",
            Self::ScopeGlobal => "全局共享",
            Self::Rename => "编辑",
            Self::Delete => "删除",
            Self::Save => "保存",
            Self::Cancel => "取消",
            Self::BookmarkName => "名称",
            Self::BookmarkAdded => "已收藏当前目录",
            Self::BookmarkExists => "当前目录已经收藏过了",
            Self::BookmarkSaved => "书签已保存",
            Self::BookmarkDeleted => "书签已删除",
            Self::TreeRoot => "/",
            Self::TreeLoading => "读取中…",
            Self::TreeEmpty => "（空）",
            Self::TreeFailedPrefix => "读取失败：",
            Self::RefreshTree => "刷新树",
            Self::ShowHidden => "显示隐藏文件",
            Self::HideHidden => "不显示隐藏文件",
            Self::Refresh => "刷新",
            Self::Properties => "属性",
        }
    }

    fn en(&self) -> &'static str {
        match self {
            Self::New => "New",
            Self::NewFolder => "New Folder",
            Self::NewFile => "New File",
            Self::Upload => "Upload",
            Self::UploadPrompt => "Choose files or folders to upload",
            Self::Bookmarks => "Bookmarks",
            Self::Download => "Download",
            Self::DownloadTip => "Download the selected items to the local pane's folder",
            Self::More => "More",
            Self::TreeView => "Tree view (expand from /)",
            Self::ListView => "List view",
            Self::TreeShort => "Tree",
            Self::ListShort => "List",
            Self::BookmarkCurrent => "Bookmark current folder",
            Self::NoBookmarks => "No bookmarked folders yet",
            Self::ScopeServer => "This server only",
            Self::ScopeGlobal => "All servers",
            Self::Rename => "Edit",
            Self::Delete => "Delete",
            Self::Save => "Save",
            Self::Cancel => "Cancel",
            Self::BookmarkName => "Name",
            Self::BookmarkAdded => "Current folder bookmarked",
            Self::BookmarkExists => "This folder is already bookmarked",
            Self::BookmarkSaved => "Bookmark saved",
            Self::BookmarkDeleted => "Bookmark deleted",
            Self::TreeRoot => "/",
            Self::TreeLoading => "Loading…",
            Self::TreeEmpty => "(empty)",
            Self::TreeFailedPrefix => "Failed to read: ",
            Self::RefreshTree => "Refresh tree",
            Self::ShowHidden => "Show hidden files",
            Self::HideHidden => "Hide hidden files",
            Self::Refresh => "Refresh",
            Self::Properties => "Properties",
        }
    }
}

const BOOKMARKS_KEY: &str = "layout.sftp_dir_bookmarks";
const TREE_VIEW_KEY: &str = "layout.sftp_tree_view";

/// 一条目录书签。`host_id` 为 `None` 是全局共享，否则只在那台服务器上显示。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct DirBookmark {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) path: String,
    #[serde(default)]
    pub(super) host_id: Option<i64>,
}

/// 树里一个目录的读取结果。
enum TreeEvent {
    Listed { path: String, entries: Vec<Entry> },
    Failed { path: String, message: String },
}

/// 树形视图的状态。
#[derive(Default)]
pub(super) struct TreeState {
    pub(super) on: bool,
    expanded: HashSet<String>,
    children: HashMap<String, Vec<Entry>>,
    errors: HashMap<String, String>,
    loading: HashSet<String>,
    rx: Option<Receiver<TreeEvent>>,
    tx: Option<Sender<TreeEvent>>,
}

/// 书签面板的状态。
#[derive(Default)]
pub(super) struct BookmarkState {
    pub(super) open: bool,
    list: Vec<DirBookmark>,
    loaded: bool,
    /// 正在编辑的书签 id。
    editing: Option<u64>,
    name_input: Option<Entity<InputState>>,
}

pub(super) struct XtFiles {
    pub(super) tree: TreeState,
    pub(super) bookmarks: BookmarkState,
}

impl Default for XtFiles {
    fn default() -> Self {
        Self {
            tree: TreeState {
                on: read_setting(TREE_VIEW_KEY).as_deref() == Some("true"),
                ..TreeState::default()
            },
            bookmarks: BookmarkState::default(),
        }
    }
}

fn read_setting(key: &str) -> Option<String> {
    let db = crate::host_db::open_database().ok()?;
    let raw = db.setting_get(key).ok().flatten()?;
    crate::main_window::page_logic::setting_text(Some(&raw))
}

fn write_setting(key: &str, value: &str) {
    match crate::host_db::open_database() {
        Ok(db) => {
            if let Err(err) =
                db.setting_set(key, &crate::main_window::page_logic::setting_json(value))
            {
                tracing::warn!(%err, "保存文件面板设置失败");
            }
        }
        Err(err) => tracing::warn!(%err, "打开设置库失败"),
    }
}

fn load_bookmarks() -> Vec<DirBookmark> {
    read_setting(BOOKMARKS_KEY)
        .and_then(|text| serde_json::from_str::<Vec<DirBookmark>>(&text).ok())
        .unwrap_or_default()
}

fn save_bookmarks(list: &[DirBookmark]) {
    if let Ok(text) = serde_json::to_string(list) {
        write_setting(BOOKMARKS_KEY, &text);
    }
}

/// 这条书签在这台主机上看不看得见。
pub(super) fn bookmark_visible(bookmark: &DirBookmark, host_id: i64) -> bool {
    bookmark.host_id.is_none_or(|id| id == host_id)
}

/// 目录的上一级（`/a/b` → `/a`，`/a` → `/`）。
fn parent_of(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(at) => trimmed[..at].to_owned(),
    }
}

/// 从 `/` 到 `path` 的每一级（含 `/` 和 `path`）。
pub(super) fn ancestors(path: &str) -> Vec<String> {
    let mut out = vec!["/".to_owned()];
    let mut current = String::new();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        current.push('/');
        current.push_str(part);
        out.push(current.clone());
    }
    out
}

/// 树里画出来的一行。
struct TreeRow {
    path: String,
    name: String,
    depth: usize,
    is_dir: bool,
    expanded: bool,
    note: Option<String>,
}

impl SftpDemo {
    // ---- 心跳：树的后台读取结果 ----

    /// 每个节拍收一次树目录的读取结果；有变化返回 `true`。
    pub(super) fn xt_poll_tree(&mut self) -> bool {
        let mut changed = false;
        let mut events = Vec::new();
        if let Some(rx) = &self.xt.tree.rx {
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            changed = true;
            match event {
                TreeEvent::Listed { path, entries } => {
                    self.xt.tree.loading.remove(&path);
                    self.xt.tree.errors.remove(&path);
                    self.xt.tree.children.insert(path, entries);
                }
                TreeEvent::Failed { path, message } => {
                    self.xt.tree.loading.remove(&path);
                    self.xt.tree.errors.insert(path, message);
                }
            }
        }
        changed
    }

    fn xt_tree_load(&mut self, path: &str, force: bool) {
        let path = path.to_owned();
        if self.xt.tree.loading.contains(&path) {
            return;
        }
        if !force && self.xt.tree.children.contains_key(&path) {
            return;
        }
        if self.fixture {
            let show_hidden = self.remote.filter.show_hidden;
            let mut entries: Vec<Entry> = super::fixture::entries(&path)
                .iter()
                .map(Entry::from_remote)
                .filter(|entry| show_hidden || !entry.hidden)
                .collect();
            sort_tree_entries(&mut entries);
            self.xt.tree.children.insert(path, entries);
            return;
        }
        let Some(channel_ref) = self.channel.clone() else {
            return;
        };
        if self.xt.tree.tx.is_none() {
            let (tx, rx) = channel();
            self.xt.tree.tx = Some(tx);
            self.xt.tree.rx = Some(rx);
        }
        let Some(tx) = self.xt.tree.tx.clone() else {
            return;
        };
        let Ok(runtime) = runtime_ref() else {
            return;
        };
        let show_hidden = self.remote.filter.show_hidden;
        self.xt.tree.loading.insert(path.clone());
        runtime.spawn(async move {
            let event = match channel_ref.read_dir(&path).await {
                Ok(entries) => {
                    let mut list: Vec<Entry> = entries
                        .iter()
                        .map(Entry::from_remote)
                        .filter(|entry| show_hidden || !entry.hidden)
                        .collect();
                    sort_tree_entries(&mut list);
                    TreeEvent::Listed {
                        path,
                        entries: list,
                    }
                }
                Err(err) => TreeEvent::Failed {
                    path,
                    message: crate::error_text::error_text(&err),
                },
            };
            let _ = tx.send(event);
        });
    }

    /// 打开树形视图时，把 `/` 到当前目录这条路上的目录都展开并读取。
    fn xt_tree_reveal_current(&mut self) {
        let current = if self.remote.path.is_empty() {
            "/".to_owned()
        } else {
            self.remote.path.clone()
        };
        for dir in ancestors(&current) {
            self.xt.tree.expanded.insert(dir.clone());
            self.xt_tree_load(&dir, false);
        }
    }

    fn xt_toggle_tree_view(&mut self, cx: &mut Context<Self>) {
        let on = !self.xt.tree.on;
        self.xt.tree.on = on;
        write_setting(TREE_VIEW_KEY, if on { "true" } else { "false" });
        if on {
            self.xt_tree_reveal_current();
        }
        cx.notify();
    }

    fn xt_tree_toggle_dir(&mut self, path: &str, cx: &mut Context<Self>) {
        if self.xt.tree.expanded.remove(path) {
            cx.notify();
            return;
        }
        self.xt.tree.expanded.insert(path.to_owned());
        self.xt_tree_load(path, false);
        cx.notify();
    }

    fn xt_tree_refresh(&mut self, cx: &mut Context<Self>) {
        let dirs: Vec<String> = self.xt.tree.expanded.iter().cloned().collect();
        for dir in dirs {
            self.xt_tree_load(&dir, true);
        }
        cx.notify();
    }

    // ---- 上传 / 下载 ----

    /// 「上传」：系统文件选择框，选中的文件 / 文件夹传到远端栏当前目录（和从资源管理器拖进来一样）。
    fn xt_pick_upload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some(t(XtFilesMsg::UploadPrompt).into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.xt_upload_paths(&paths);
                cx.notify();
            });
        })
        .detach();
    }

    fn xt_upload_paths(&mut self, paths: &[PathBuf]) {
        let remote_dir = self.remote.path.clone();
        if remote_dir.is_empty() {
            return self.warn(t(SftpMsg::NotConnectedYet));
        }
        let mut started = 0usize;
        let mut first_error: Option<String> = None;
        self.batch_scope = self.engine.as_ref().map(|engine| engine.new_batch());
        for path in paths {
            let local = path.display().to_string();
            let result = match classify_dropped_path(path) {
                DropKind::File => self.start_upload_to(&local, &remote_dir),
                DropKind::Dir => self.start_dir_upload_to(&local, &remote_dir),
                DropKind::Missing => Err(local),
            };
            match result {
                Ok(()) => started += 1,
                Err(err) => {
                    first_error.get_or_insert(err);
                }
            }
        }
        self.batch_scope = None;
        if started > 0 {
            self.queue_open = true;
        }
        match (started, first_error) {
            (0, Some(err)) => self.warn(err),
            (0, None) => {}
            (_, Some(err)) => self.warn(err),
            (_, None) => {}
        }
    }

    // ---- 书签 ----

    fn xt_ensure_bookmarks(&mut self) {
        if !self.xt.bookmarks.loaded {
            self.xt.bookmarks.list = load_bookmarks();
            self.xt.bookmarks.loaded = true;
        }
    }

    fn xt_toggle_bookmarks(&mut self, cx: &mut Context<Self>) {
        self.xt_ensure_bookmarks();
        self.xt.bookmarks.open = !self.xt.bookmarks.open;
        self.xt.bookmarks.editing = None;
        cx.notify();
    }

    fn xt_bookmark_current(&mut self, cx: &mut Context<Self>) {
        self.xt_ensure_bookmarks();
        let path = self.remote.path.clone();
        if path.is_empty() {
            return;
        }
        let host_id = self.host_id;
        if self
            .xt
            .bookmarks
            .list
            .iter()
            .any(|b| b.path == path && b.host_id.is_none_or(|id| id == host_id))
        {
            self.say(t(XtFilesMsg::BookmarkExists));
            cx.notify();
            return;
        }
        let id = self
            .xt
            .bookmarks
            .list
            .iter()
            .map(|b| b.id)
            .max()
            .unwrap_or(0)
            + 1;
        let name = if path == "/" {
            "/".to_owned()
        } else {
            path.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(&path)
                .to_owned()
        };
        self.xt.bookmarks.list.push(DirBookmark {
            id,
            name,
            path,
            host_id: Some(host_id),
        });
        save_bookmarks(&self.xt.bookmarks.list);
        self.say(t(XtFilesMsg::BookmarkAdded));
        cx.notify();
    }

    fn xt_jump_bookmark(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(path) = self
            .xt
            .bookmarks
            .list
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.path.clone())
        else {
            return;
        };
        self.navigate(Side::Remote, &path, NavMode::Visit, cx);
        if self.xt.tree.on {
            for dir in ancestors(&path) {
                self.xt.tree.expanded.insert(dir.clone());
                self.xt_tree_load(&dir, false);
            }
        }
    }

    fn xt_delete_bookmark(&mut self, id: u64, cx: &mut Context<Self>) {
        self.xt.bookmarks.list.retain(|b| b.id != id);
        if self.xt.bookmarks.editing == Some(id) {
            self.xt.bookmarks.editing = None;
        }
        save_bookmarks(&self.xt.bookmarks.list);
        self.say(t(XtFilesMsg::BookmarkDeleted));
        cx.notify();
    }

    fn xt_set_bookmark_scope(&mut self, id: u64, global: bool, cx: &mut Context<Self>) {
        let host_id = self.host_id;
        if let Some(b) = self.xt.bookmarks.list.iter_mut().find(|b| b.id == id) {
            b.host_id = if global { None } else { Some(host_id) };
        }
        save_bookmarks(&self.xt.bookmarks.list);
        cx.notify();
    }

    fn xt_edit_bookmark(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .xt
            .bookmarks
            .list
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.name.clone())
        else {
            return;
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(XtFilesMsg::BookmarkName))
                .default_value(name)
        });
        self.xt.bookmarks.name_input = Some(input);
        self.xt.bookmarks.editing = Some(id);
        cx.notify();
    }

    fn xt_save_bookmark_edit(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.xt.bookmarks.editing else {
            return;
        };
        let name = self
            .xt
            .bookmarks
            .name_input
            .as_ref()
            .map(|input| input.read(cx).value().trim().to_owned())
            .unwrap_or_default();
        if !name.is_empty()
            && let Some(b) = self.xt.bookmarks.list.iter_mut().find(|b| b.id == id)
        {
            b.name = name;
            save_bookmarks(&self.xt.bookmarks.list);
            self.say(t(XtFilesMsg::BookmarkSaved));
        }
        self.xt.bookmarks.editing = None;
        cx.notify();
    }

    // ---- 画 ----

    /// 远端栏工具栏下面那一行常驻按钮。
    pub(super) fn xt_render_toolbar(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entity = cx.entity();
        let connected = self.fixture || self.channel.is_some();
        let tree_on = self.xt.tree.on;
        let bookmarks_open = self.xt.bookmarks.open;
        let selected = self.remote.selected().len();
        let muted = tokens.text_muted;
        let text = tokens.text;
        let hover = tokens.hover;

        let label_button = |id: &'static str, icon: Ico, label: &'static str, active: bool| {
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .px_1p5()
                .py_0p5()
                .rounded_full()
                .cursor_pointer()
                .text_size(crate::typography::ui_text_px(11.0))
                .text_color(if active { tokens.accent } else { text })
                .when(active, |d| d.bg(tokens.accent_soft))
                .hover(move |style| style.bg(hover))
                .child(Icon::new(icon).size_3p5())
                .child(label)
        };

        // 新建：下拉里选文件夹 / 文件，走右键菜单同一个入口。
        let new_button = {
            let folder_entity = entity.clone();
            let file_entity = entity.clone();
            Button::new("xt-files-new")
                .ghost()
                .compact()
                .icon(Ico::FolderPlus)
                .label(t(XtFilesMsg::New))
                .dropdown_menu(move |menu, _window, _cx| {
                    let folder = folder_entity.clone();
                    let file = file_entity.clone();
                    menu.min_w(px(140.0))
                        .item(
                            crate::menu_kit::row(
                                &Tokens::current(_cx),
                                t(XtFilesMsg::NewFolder),
                                Ico::FolderPlus,
                            )
                            .on_click(move |_, window, cx| {
                                folder.update(cx, |this, cx| {
                                    this.run_menu_action(
                                        Side::Remote,
                                        MenuAction::Mkdir,
                                        Vec::new(),
                                        true,
                                        window,
                                        cx,
                                    );
                                });
                            }),
                        )
                        .item(
                            crate::menu_kit::row(
                                &Tokens::current(_cx),
                                t(XtFilesMsg::NewFile),
                                Ico::FilePlus,
                            )
                            .on_click(move |_, window, cx| {
                                file.update(cx, |this, cx| {
                                    this.run_menu_action(
                                        Side::Remote,
                                        MenuAction::Create,
                                        Vec::new(),
                                        true,
                                        window,
                                        cx,
                                    );
                                });
                            }),
                        )
                })
        };
        let _ = muted;

        let upload = {
            let entity = entity.clone();
            label_button("xt-files-upload", Ico::Upload, t(XtFilesMsg::Upload), false)
                .tooltip(|window, cx| Tooltip::new(t(XtFilesMsg::Upload)).build(window, cx))
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| this.xt_pick_upload(window, cx));
                })
        };
        let bookmarks = {
            let entity = entity.clone();
            label_button(
                "xt-files-bookmarks",
                Ico::Bookmark,
                t(XtFilesMsg::Bookmarks),
                bookmarks_open,
            )
            .on_click(move |_, _, cx| {
                entity.update(cx, |this, cx| this.xt_toggle_bookmarks(cx));
            })
        };
        let download = {
            let entity = entity.clone();
            label_button(
                "xt-files-download",
                Ico::Download,
                t(XtFilesMsg::Download),
                false,
            )
            .when(selected == 0, |d| d.opacity(0.6))
            .tooltip(|window, cx| Tooltip::new(t(XtFilesMsg::DownloadTip)).build(window, cx))
            .on_click(move |_, _, cx| {
                entity.update(cx, |this, cx| {
                    let entries = this.remote.selected();
                    this.transfer_entries(Side::Remote, &entries, None);
                    cx.notify();
                });
            })
        };
        let more = {
            let refresh_entity = entity.clone();
            let hidden_entity = entity.clone();
            let props_entity = entity.clone();
            let tree_entity = entity.clone();
            let show_hidden = self.remote.filter.show_hidden;
            Button::new("xt-files-more")
                .ghost()
                .compact()
                .icon(Ico::Ellipsis)
                .label(t(XtFilesMsg::More))
                .tooltip(t(XtFilesMsg::More))
                .dropdown_menu(move |menu, _window, cx| {
                    let tokens = Tokens::current(cx);
                    let refresh = refresh_entity.clone();
                    let hidden = hidden_entity.clone();
                    let props = props_entity.clone();
                    let tree = tree_entity.clone();
                    menu.min_w(px(160.0))
                        .item(
                            crate::menu_kit::row(
                                &tokens,
                                t(XtFilesMsg::Refresh),
                                IconName::RefreshCw,
                            )
                            .on_click(move |_, _, cx| {
                                refresh.update(cx, |this, cx| {
                                    this.refresh(Side::Remote, cx);
                                    if this.xt.tree.on {
                                        this.xt_tree_refresh(cx);
                                    }
                                });
                            }),
                        )
                        .item(
                            crate::menu_kit::choice(
                                if show_hidden {
                                    t(XtFilesMsg::HideHidden)
                                } else {
                                    t(XtFilesMsg::ShowHidden)
                                },
                                show_hidden,
                            )
                            .on_click(
                                move |_: &::gpui::ClickEvent, _, cx| {
                                    hidden.update(cx, |this, cx| {
                                        this.toggle_hidden(Side::Remote, cx)
                                    });
                                },
                            ),
                        )
                        .item(
                            crate::menu_kit::row(
                                &tokens,
                                t(XtFilesMsg::Properties),
                                IconName::Info,
                            )
                            .on_click(move |_, window, cx| {
                                props.update(cx, |this, cx| {
                                    this.run_menu_action(
                                        Side::Remote,
                                        MenuAction::Properties,
                                        Vec::new(),
                                        true,
                                        window,
                                        cx,
                                    );
                                });
                            }),
                        )
                        .item(
                            crate::menu_kit::row(
                                &tokens,
                                t(XtFilesMsg::RefreshTree),
                                Ico::ListTree,
                            )
                            .on_click(move |_, _, cx| {
                                tree.update(cx, |this, cx| this.xt_tree_refresh(cx));
                            }),
                        )
                })
        };
        let view_toggle = {
            let entity = entity.clone();
            div()
                .id("xt-files-view-toggle")
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(22.0))
                .rounded_full()
                .cursor_pointer()
                .text_color(if tree_on { tokens.accent } else { muted })
                .when(tree_on, |d| d.bg(tokens.accent_soft))
                .hover(move |style| style.bg(hover))
                .tooltip(move |window, cx| {
                    Tooltip::new(if tree_on {
                        t(XtFilesMsg::ListView)
                    } else {
                        t(XtFilesMsg::TreeView)
                    })
                    .build(window, cx)
                })
                .gap_1()
                .px_1p5()
                .text_size(crate::typography::ui_text_px(11.0))
                .child(Icon::new(if tree_on { Ico::List } else { Ico::ListTree }).size_3p5())
                .child(if tree_on {
                    t(XtFilesMsg::ListShort)
                } else {
                    t(XtFilesMsg::TreeShort)
                })
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| this.xt_toggle_tree_view(cx));
                })
        };

        // 两列排：窄的左侧文件栏（约 210px）里也不会把按钮挤成零散的几行。
        let cell = |child: AnyElement| {
            div()
                .flex()
                .min_w_0()
                .items_center()
                .overflow_hidden()
                .child(child)
        };
        div()
            .id("xt-files-toolbar")
            .flex_none()
            .grid()
            .grid_cols(2)
            .px_1p5()
            .py_0p5()
            .gap_x_1()
            .gap_y_0p5()
            .border_b_1()
            .border_color(tokens.border)
            .when(!connected, |d| d.opacity(0.6))
            .child(cell(new_button.into_any_element()))
            .child(cell(upload.into_any_element()))
            .child(cell(bookmarks.into_any_element()))
            .child(cell(download.into_any_element()))
            .child(cell(more.into_any_element()))
            .child(cell(view_toggle.into_any_element()))
            .into_any_element()
    }

    /// 书签面板（打开时画在按钮行下面）。
    pub(super) fn xt_render_bookmarks(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.xt.bookmarks.open {
            return None;
        }
        self.xt_ensure_bookmarks();
        let entity = cx.entity();
        let host_id = self.host_id;
        let current = self.remote.path.clone();
        let hover = tokens.hover;
        let visible: Vec<DirBookmark> = self
            .xt
            .bookmarks
            .list
            .iter()
            .filter(|b| bookmark_visible(b, host_id))
            .cloned()
            .collect();
        let editing = self.xt.bookmarks.editing;
        let name_input = self.xt.bookmarks.name_input.clone();

        let add = {
            let entity = entity.clone();
            div()
                .id("xt-bookmark-add")
                .flex()
                .items_center()
                .gap_1()
                .px_1p5()
                .py_0p5()
                .rounded_full()
                .cursor_pointer()
                .text_color(tokens.accent)
                .hover(move |style| style.bg(hover))
                .text_size(crate::typography::ui_text_px(11.0))
                .child(Icon::new(Ico::BookmarkPlus).size_3p5())
                .child(t(XtFilesMsg::BookmarkCurrent))
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| this.xt_bookmark_current(cx));
                })
        };

        let small = |id: SharedString, label: &'static str, color: Hsla| {
            div()
                .id(id)
                .flex_none()
                .px_1()
                .rounded_full()
                .cursor_pointer()
                .text_size(crate::typography::ui_text_px(10.0))
                .text_color(color)
                .hover(move |style| style.bg(hover))
                .child(label)
        };

        let rows = visible.into_iter().enumerate().map(|(index, b)| {
            let id = b.id;
            let global = b.host_id.is_none();
            if editing == Some(id) {
                let save_entity = entity.clone();
                let cancel_entity = entity.clone();
                let server_entity = entity.clone();
                let global_entity = entity.clone();
                let scope_chip = |sid: SharedString, label: &'static str, on: bool| {
                    div()
                        .id(sid)
                        .px_1p5()
                        .rounded_full()
                        .cursor_pointer()
                        .border_1()
                        .border_color(if on { tokens.accent } else { tokens.border })
                        .text_size(crate::typography::ui_text_px(10.0))
                        .when(on, |d| d.bg(tokens.accent_soft).text_color(tokens.accent))
                        .child(label)
                };
                return v_flex()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .children(name_input.clone().map(|input| Input::new(&input).small()))
                    .child(
                        h_flex()
                            .gap_1()
                            .flex_wrap()
                            .items_center()
                            .child(
                                scope_chip(
                                    SharedString::from(format!("xt-bm-scope-server-{index}")),
                                    t(XtFilesMsg::ScopeServer),
                                    !global,
                                )
                                .on_click(move |_, _, cx| {
                                    server_entity.update(cx, |this, cx| {
                                        this.xt_set_bookmark_scope(id, false, cx)
                                    });
                                }),
                            )
                            .child(
                                scope_chip(
                                    SharedString::from(format!("xt-bm-scope-global-{index}")),
                                    t(XtFilesMsg::ScopeGlobal),
                                    global,
                                )
                                .on_click(move |_, _, cx| {
                                    global_entity.update(cx, |this, cx| {
                                        this.xt_set_bookmark_scope(id, true, cx)
                                    });
                                }),
                            )
                            .child(div().flex_1())
                            .child(
                                small(
                                    SharedString::from(format!("xt-bm-save-{index}")),
                                    t(XtFilesMsg::Save),
                                    tokens.accent,
                                )
                                .on_click(move |_, _, cx| {
                                    save_entity
                                        .update(cx, |this, cx| this.xt_save_bookmark_edit(cx));
                                }),
                            )
                            .child(
                                small(
                                    SharedString::from(format!("xt-bm-cancel-{index}")),
                                    t(XtFilesMsg::Cancel),
                                    tokens.text_muted,
                                )
                                .on_click(move |_, _, cx| {
                                    cancel_entity.update(cx, |this, cx| {
                                        this.xt.bookmarks.editing = None;
                                        cx.notify();
                                    });
                                }),
                            ),
                    )
                    .into_any_element();
            }
            let jump_entity = entity.clone();
            let edit_entity = entity.clone();
            let delete_entity = entity.clone();
            let is_current = b.path == current;
            h_flex()
                .gap_1()
                .items_center()
                .px_2()
                .py_0p5()
                .child(
                    h_flex()
                        .id(SharedString::from(format!("xt-bm-jump-{index}")))
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .items_center()
                        .cursor_pointer()
                        .rounded_full()
                        .px_1()
                        .hover(move |style| style.bg(hover))
                        .when(is_current, |d| d.text_color(tokens.accent))
                        .tooltip({
                            let tip = b.path.clone();
                            move |window, cx| Tooltip::new(tip.clone()).build(window, cx)
                        })
                        .child(
                            Icon::new(if global { Ico::Bookmark } else { Ico::Pin })
                                .size_3()
                                .flex_none()
                                .text_color(tokens.text_muted),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(crate::typography::ui_text_px(11.0))
                                        .child(SharedString::from(b.name.clone())),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(crate::typography::ui_text_px(10.0))
                                        .text_color(tokens.text_muted)
                                        .child(SharedString::from(format!(
                                            "{} · {}",
                                            b.path,
                                            if global {
                                                t(XtFilesMsg::ScopeGlobal)
                                            } else {
                                                t(XtFilesMsg::ScopeServer)
                                            }
                                        ))),
                                ),
                        )
                        .on_click(move |_, _, cx| {
                            jump_entity.update(cx, |this, cx| this.xt_jump_bookmark(id, cx));
                        }),
                )
                .child(
                    small(
                        SharedString::from(format!("xt-bm-edit-{index}")),
                        t(XtFilesMsg::Rename),
                        tokens.text_muted,
                    )
                    .on_click(move |_, window, cx| {
                        edit_entity.update(cx, |this, cx| this.xt_edit_bookmark(id, window, cx));
                    }),
                )
                .child(
                    small(
                        SharedString::from(format!("xt-bm-delete-{index}")),
                        t(XtFilesMsg::Delete),
                        tokens.danger,
                    )
                    .on_click(move |_, _, cx| {
                        delete_entity.update(cx, |this, cx| this.xt_delete_bookmark(id, cx));
                    }),
                )
                .into_any_element()
        });

        let empty = self
            .xt
            .bookmarks
            .list
            .iter()
            .all(|b| !bookmark_visible(b, host_id));
        Some(
            v_flex()
                .id("xt-files-bookmarks-panel")
                .flex_none()
                .max_h(px(180.0))
                .overflow_y_scroll()
                .py_1()
                .border_b_1()
                .border_color(tokens.border)
                .bg(tokens.surface)
                .child(
                    v_flex()
                        .px_2()
                        .gap_0p5()
                        .items_start()
                        .child(
                            div()
                                .typo(Role::Caption, tokens)
                                .text_color(tokens.text_muted)
                                .child(t(XtFilesMsg::Bookmarks)),
                        )
                        .child(add),
                )
                .when(empty, |d| {
                    d.child(
                        div()
                            .px_3()
                            .py_1()
                            .typo(Role::Caption, tokens)
                            .text_color(tokens.text_muted)
                            .child(t(XtFilesMsg::NoBookmarks)),
                    )
                })
                .children(rows)
                .into_any_element(),
        )
    }

    pub(super) fn xt_tree_on(&self) -> bool {
        self.xt.tree.on
    }

    /// 树形视图：从 `/` 开始，按展开状态铺平成若干行。
    pub(super) fn xt_render_tree(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        // 第一次画树（比如启动时上次就是树形）时把根和当前路径读出来。
        if !self.xt.tree.expanded.contains("/") && !self.xt.tree.children.contains_key("/") {
            self.xt_tree_reveal_current();
        } else if self.channel.is_some() || self.fixture {
            // 启动时恢复成树形：第一次画的时候连接可能还没好，那次读取没发出去，
            // 展开的目录会一直停在「读取中」。连接好以后在这里补读。
            let pending: Vec<String> = self
                .xt
                .tree
                .expanded
                .iter()
                .filter(|dir| {
                    !self.xt.tree.children.contains_key(*dir)
                        && !self.xt.tree.loading.contains(*dir)
                        && !self.xt.tree.errors.contains_key(*dir)
                })
                .cloned()
                .collect();
            for dir in pending {
                self.xt_tree_load(&dir, false);
            }
        }
        let mut rows = Vec::new();
        self.xt_tree_rows("/", 0, &mut rows);
        let current = self.remote.path.clone();
        let entity = cx.entity();
        let hover = tokens.hover;
        let elements = rows.into_iter().enumerate().map(|(index, row)| {
            let path = row.path.clone();
            let is_current = row.is_dir && row.path == current;
            let arrow = if row.is_dir {
                let entity = entity.clone();
                let toggle_path = row.path.clone();
                div()
                    .id(SharedString::from(format!("xt-tree-arrow-{index}")))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(16.0))
                    .rounded_full()
                    .cursor_pointer()
                    .hover(move |style| style.bg(tokens.subtle))
                    .child(
                        Icon::new(if row.expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .size_3()
                        .text_color(tokens.text_muted),
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        entity.update(cx, |this, cx| this.xt_tree_toggle_dir(&toggle_path, cx));
                    })
                    .into_any_element()
            } else {
                div().size(px(16.0)).flex_none().into_any_element()
            };
            let icon = if row.is_dir {
                crate::icons::folder_icon(row.expanded, 16.0).into_any_element()
            } else {
                crate::file_icons::file_icon(&row.name, 1.0, tokens)
            };
            let click_entity = entity.clone();
            let click_path = path.clone();
            let is_dir = row.is_dir;
            let tip = path.clone();
            h_flex()
                .id(SharedString::from(format!("xt-tree-row-{index}")))
                .h(px(24.0))
                .flex_none()
                .items_center()
                .gap_1()
                .pr_2()
                .pl(px(4.0 + row.depth as f32 * 14.0))
                .cursor_pointer()
                .when(is_current, |d| d.bg(tokens.accent_soft))
                .when(!is_current, |d| d.hover(move |style| style.bg(hover)))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .child(arrow)
                .when(row.note.is_none(), |d| d.child(icon))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::typography::ui_text_px(12.0))
                        .when(row.note.is_some(), |d| d.text_color(tokens.text_muted))
                        .child(SharedString::from(row.name.clone())),
                )
                .on_click(move |_, _, cx| {
                    click_entity.update(cx, |this, cx| {
                        if is_dir {
                            this.navigate(Side::Remote, &click_path, NavMode::Visit, cx);
                            if !this.xt.tree.expanded.contains(&click_path) {
                                this.xt.tree.expanded.insert(click_path.clone());
                                this.xt_tree_load(&click_path, false);
                            }
                        } else {
                            let parent = parent_of(&click_path);
                            if parent != this.remote.path {
                                this.navigate(Side::Remote, &parent, NavMode::Visit, cx);
                            }
                        }
                        cx.notify();
                    });
                })
                .into_any_element()
        });
        div()
            .id("xt-files-tree")
            .size_full()
            .overflow_y_scroll()
            .py_1()
            .flex()
            .flex_col()
            .children(elements)
            .into_any_element()
    }

    fn xt_tree_rows(&self, path: &str, depth: usize, out: &mut Vec<TreeRow>) {
        let expanded = self.xt.tree.expanded.contains(path);
        let name = if path == "/" {
            t(XtFilesMsg::TreeRoot).to_owned()
        } else {
            path.rsplit('/').next().unwrap_or(path).to_owned()
        };
        out.push(TreeRow {
            path: path.to_owned(),
            name,
            depth,
            is_dir: true,
            expanded,
            note: None,
        });
        if !expanded {
            return;
        }
        let note_row = |text: String| TreeRow {
            path: format!("{path}\u{0}note"),
            name: text,
            depth: depth + 1,
            is_dir: false,
            expanded: false,
            note: Some(String::new()),
        };
        if let Some(error) = self.xt.tree.errors.get(path) {
            out.push(note_row(format!(
                "{}{error}",
                t(XtFilesMsg::TreeFailedPrefix)
            )));
            return;
        }
        let Some(children) = self.xt.tree.children.get(path) else {
            out.push(note_row(t(XtFilesMsg::TreeLoading).to_owned()));
            return;
        };
        if children.is_empty() {
            out.push(note_row(t(XtFilesMsg::TreeEmpty).to_owned()));
            return;
        }
        for entry in children {
            if entry.is_enterable() {
                self.xt_tree_rows(&entry.path, depth + 1, out);
            } else {
                out.push(TreeRow {
                    path: entry.path.clone(),
                    name: entry.name.clone(),
                    depth: depth + 1,
                    is_dir: false,
                    expanded: false,
                    note: None,
                });
            }
        }
    }
}

fn sort_tree_entries(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        let da = !a.is_enterable();
        let db = !b.is_enterable();
        da.cmp(&db)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

fn runtime_ref() -> Result<&'static tokio::runtime::Runtime, String> {
    crate::ssh_backend::runtime()
}

#[cfg(test)]
mod tests {
    use super::{DirBookmark, ancestors, bookmark_visible, parent_of};

    #[test]
    fn ancestors_walk_from_root_to_the_path() {
        assert_eq!(ancestors("/"), vec!["/"]);
        assert_eq!(ancestors("/etc/nginx"), vec!["/", "/etc", "/etc/nginx"]);
    }

    #[test]
    fn parent_of_stops_at_root() {
        assert_eq!(parent_of("/etc/nginx/"), "/etc");
        assert_eq!(parent_of("/etc"), "/");
        assert_eq!(parent_of("/"), "/");
    }

    #[test]
    fn server_bookmarks_only_show_on_their_server_and_global_ones_everywhere() {
        let server = DirBookmark {
            id: 1,
            name: "a".into(),
            path: "/a".into(),
            host_id: Some(3),
        };
        let global = DirBookmark {
            id: 2,
            name: "b".into(),
            path: "/b".into(),
            host_id: None,
        };
        assert!(bookmark_visible(&server, 3));
        assert!(!bookmark_visible(&server, 4));
        assert!(bookmark_visible(&global, 4));
    }
}
