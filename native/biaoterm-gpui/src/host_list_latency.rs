//! 主机列表上的延迟列：已连接主机优先用 SSH keepalive 往返；未连接的直连 SSH 可选慢速 TCP 探测。
//!
//! 跳板机 / 串口 / 指定代理的主机未连接时显示「—」（TCP 测不到真实路径）。Telnet 不在列表里探
//! （会话内 TCP 探测默认也是关的）。设置键 `hosts.list_latency_probe`，默认开。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use biaoterm_core::model::{Host, Protocol, ProxyMode};
use biaoterm_core::ssh::connection::Connection;
use biaoterm_core::ssh::latency::{
    self, LatencyMonitor, LatencyViewer, Level, ProbeOutcome, Sample, TcpProbe,
    format_sample,
};

/// 未连接主机的 TCP 探测间隔。
pub const TCP_LIST_INTERVAL: Duration = Duration::from_secs(45);
/// 同时最多几条 TCP 探测。
pub const TCP_LIST_CONCURRENCY: usize = 8;

const SETTING_KEY: &str = "hosts.list_latency_probe";

struct SshEntry {
    monitor: Weak<LatencyMonitor>,
    /// 主机页可见时握着，让后台测量继续跑。
    viewer: Option<LatencyViewer>,
}

struct State {
    ssh: HashMap<i64, SshEntry>,
    tcp: HashMap<i64, Sample>,
    /// 当前这一轮要探的目标（host_id → 地址端口）。
    targets: HashMap<i64, (String, u16)>,
    version: u64,
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(State {
            ssh: HashMap::new(),
            tcp: HashMap::new(),
            targets: HashMap::new(),
            version: 0,
        })
    })
}

fn bump(state: &mut State) {
    state.version = state.version.wrapping_add(1);
}

/// 列表探测开关（默认开）。
pub fn probe_enabled() -> bool {
    static CACHED: OnceLock<AtomicBool> = OnceLock::new();
    let flag = CACHED.get_or_init(|| AtomicBool::new(true));
    flag.load(Ordering::Relaxed)
}

pub fn set_probe_enabled(on: bool) {
    static CACHED: OnceLock<AtomicBool> = OnceLock::new();
    let flag = CACHED.get_or_init(|| AtomicBool::new(true));
    flag.store(on, Ordering::Relaxed);
    // 关掉时清掉 TCP 样本，避免关了还显示旧值。
    if !on {
        let mut state = state().lock().unwrap_or_else(|p| p.into_inner());
        if !state.tcp.is_empty() {
            state.tcp.clear();
            bump(&mut state);
        }
    }
}

pub fn load_probe_setting(db: &biaoterm_core::store::Database) -> bool {
    match db.setting_get(SETTING_KEY) {
        Ok(Some(raw)) => {
            let on = raw != "false" && raw != "0";
            set_probe_enabled(on);
            on
        }
        _ => {
            set_probe_enabled(true);
            true
        }
    }
}

pub fn save_probe_setting(db: &biaoterm_core::store::Database, on: bool) -> Result<(), String> {
    set_probe_enabled(on);
    db.setting_set(SETTING_KEY, if on { "true" } else { "false" })
        .map_err(|err| crate::error_text::error_text(&err))
}

/// 新 SSH 连接进池时登记：列表优先读它的 keepalive 往返。
pub fn register_ssh(host_id: i64, connection: &Arc<Connection>) {
    connection.start_latency_probe();
    let monitor = Arc::clone(connection.latency());
    let mut state = state().lock().unwrap_or_else(|p| p.into_inner());
    state.ssh.insert(
        host_id,
        SshEntry {
            monitor: Arc::downgrade(&monitor),
            viewer: None,
        },
    );
    // 已连接就不再需要 TCP 样本。
    state.tcp.remove(&host_id);
    bump(&mut state);
}

/// 主机页可见时调用：给已登记的 SSH 监视器挂上 LatencyViewer（可见），并同步 TCP 探测目标。
pub fn sync_vault_visible(hosts: &[Host], visible: bool) {
    let mut state = state().lock().unwrap_or_else(|p| p.into_inner());
    // 清理已经 Gone 的弱引用。
    state
        .ssh
        .retain(|_, entry| entry.monitor.upgrade().is_some());

    if visible {
        for entry in state.ssh.values_mut() {
            if entry.viewer.is_none() {
                if let Some(monitor) = entry.monitor.upgrade() {
                    let mut viewer = monitor.viewer();
                    viewer.set_visible(true);
                    entry.viewer = Some(viewer);
                }
            } else if let Some(viewer) = entry.viewer.as_mut() {
                viewer.set_visible(true);
            }
        }
    } else {
        for entry in state.ssh.values_mut() {
            if let Some(viewer) = entry.viewer.as_mut() {
                viewer.set_visible(false);
            }
            entry.viewer = None;
        }
    }

    let mut next_targets = HashMap::new();
    if visible && probe_enabled() {
        for host in hosts {
            if !tcp_probe_eligible(host) {
                continue;
            }
            if state
                .ssh
                .get(&host.id)
                .and_then(|e| e.monitor.upgrade())
                .is_some_and(|m| !m.snapshot().stopped)
            {
                continue;
            }
            next_targets.insert(host.id, (host.host.clone(), host.port));
        }
    }
    if state.targets != next_targets {
        // 目标变了：不在名单里的 TCP 样本清掉。
        let ids: HashSet<i64> = next_targets.keys().copied().collect();
        state.tcp.retain(|id, _| ids.contains(id));
        state.targets = next_targets;
        bump(&mut state);
    }

    let kick = visible && !state.targets.is_empty() && probe_enabled();
    drop(state);
    ensure_tcp_loop();
    // 主机页刚露出来（或目标刚就绪）时先探一轮，不要干等 45 秒间隔。
    // 页面藏起来就清掉这次标记，下次再打开再探。不在这里嵌套加锁。
    static KICKED_WHILE_VISIBLE: AtomicBool = AtomicBool::new(false);
    if !visible {
        KICKED_WHILE_VISIBLE.store(false, Ordering::SeqCst);
    } else if kick && !KICKED_WHILE_VISIBLE.swap(true, Ordering::SeqCst) {
        if let Ok(runtime) = crate::ssh_backend::runtime() {
            runtime.spawn(async {
                refresh_round().await;
            });
        } else {
            KICKED_WHILE_VISIBLE.store(false, Ordering::SeqCst);
        }
    }
}

fn tcp_probe_eligible(host: &Host) -> bool {
    if host.protocol.protocol != Protocol::Ssh {
        return false;
    }
    if host.jump_host_id.is_some() {
        return false;
    }
    // 指定代理：直连 TCP 测不到真实路径。
    if host.proxy_mode == ProxyMode::Custom {
        return false;
    }
    true
}

/// 列表单元格：文字 + 色档；没有样本时 `None`（界面画「—」或空）。
pub fn cell(host: &Host) -> Option<(String, Level)> {
    if host.protocol.protocol == Protocol::Serial {
        return None;
    }
    if host.jump_host_id.is_some() && host.protocol.protocol == Protocol::Ssh {
        // 未连接的跳板机路径：SSH 监视器没有就显示不了。
        let state = state().lock().unwrap_or_else(|p| p.into_inner());
        if let Some(sample) = ssh_sample(&state, host.id) {
            return Some((format_sample(sample), latency::level(sample)));
        }
        return None;
    }
    let state = state().lock().unwrap_or_else(|p| p.into_inner());
    if let Some(sample) = ssh_sample(&state, host.id) {
        return Some((format_sample(sample), latency::level(sample)));
    }
    if host.protocol.protocol != Protocol::Ssh {
        return None;
    }
    if !probe_enabled() || !tcp_probe_eligible(host) {
        return None;
    }
    state
        .tcp
        .get(&host.id)
        .copied()
        .map(|sample| (format_sample(sample), latency::level(sample)))
}

fn ssh_sample(state: &State, host_id: i64) -> Option<Sample> {
    let entry = state.ssh.get(&host_id)?;
    let monitor = entry.monitor.upgrade()?;
    let snap = monitor.snapshot();
    if snap.stopped {
        return None;
    }
    snap.stats.last()
}

pub fn version() -> u64 {
    // 必须在同一把锁里算完：`std::sync::Mutex` 不可重入。
    // 以前先锁着再调 `ssh_versions()`（内部再锁一次）会在主窗口 tick 里把界面线程卡死。
    let state = state().lock().unwrap_or_else(|p| p.into_inner());
    let ssh = state
        .ssh
        .values()
        .filter_map(|e| e.monitor.upgrade())
        .map(|m| m.version())
        .fold(0, u64::wrapping_add);
    state.version.wrapping_add(ssh)
}

/// 立刻再跑一轮 TCP 列表探测（主机页「刷新」按钮）。不嵌套加锁。
pub fn request_refresh() {
    ensure_tcp_loop();
    FORCE_REFRESH
        .get_or_init(|| AtomicBool::new(false))
        .store(true, Ordering::SeqCst);
    // 后台立刻起一轮，不等 45 秒间隔。
    if let Ok(runtime) = crate::ssh_backend::runtime() {
        runtime.spawn(async {
            refresh_round().await;
            FORCE_REFRESH
                .get_or_init(|| AtomicBool::new(false))
                .store(false, Ordering::SeqCst);
        });
    }
}

static FORCE_REFRESH: OnceLock<AtomicBool> = OnceLock::new();

async fn refresh_round() {
    if !probe_enabled() {
        return;
    }
    let semaphore = Arc::new(tokio::sync::Semaphore::new(TCP_LIST_CONCURRENCY));
    let targets: Vec<(i64, String, u16)> = {
        let state = state().lock().unwrap_or_else(|p| p.into_inner());
        state
            .targets
            .iter()
            .map(|(id, (host, port))| (*id, host.clone(), *port))
            .collect()
    };
    if targets.is_empty() {
        return;
    }
    let mut joins = Vec::new();
    for (id, host, port) in targets {
        let permit = match semaphore.clone().acquire_owned().await {
            Ok(p) => p,
            Err(_) => break,
        };
        joins.push(tokio::spawn(async move {
            let probe = TcpProbe::new(host, port);
            let sample = match probe_once(&probe).await {
                Some(s) => s,
                None => Sample::Timeout,
            };
            drop(permit);
            (id, sample)
        }));
    }
    for join in joins {
        if let Ok((id, sample)) = join.await {
            let mut state = state().lock().unwrap_or_else(|p| p.into_inner());
            if state.targets.contains_key(&id) {
                state.tcp.insert(id, sample);
                bump(&mut state);
            }
        }
    }
}

static TCP_LOOP: OnceLock<AtomicBool> = OnceLock::new();

fn ensure_tcp_loop() {
    let started = TCP_LOOP.get_or_init(|| AtomicBool::new(false));
    if started.swap(true, Ordering::SeqCst) {
        return;
    }
    let Ok(runtime) = crate::ssh_backend::runtime() else {
        started.store(false, Ordering::SeqCst);
        return;
    };
    runtime.spawn(tcp_loop());
}

async fn tcp_loop() {
    let semaphore = Arc::new(tokio::sync::Semaphore::new(TCP_LIST_CONCURRENCY));
    loop {
        tokio::time::sleep(TCP_LIST_INTERVAL).await;
        if !probe_enabled() {
            continue;
        }
        let targets: Vec<(i64, String, u16)> = {
            let state = state().lock().unwrap_or_else(|p| p.into_inner());
            state
                .targets
                .iter()
                .map(|(id, (host, port))| (*id, host.clone(), *port))
                .collect()
        };
        if targets.is_empty() {
            continue;
        }
        let mut joins = Vec::new();
        for (id, host, port) in targets {
            let permit = match semaphore.clone().acquire_owned().await {
                Ok(p) => p,
                Err(_) => break,
            };
            joins.push(tokio::spawn(async move {
                let probe = TcpProbe::new(host, port);
                let sample = match probe_once(&probe).await {
                    Some(s) => s,
                    None => Sample::Timeout,
                };
                drop(permit);
                (id, sample)
            }));
        }
        for join in joins {
            if let Ok((id, sample)) = join.await {
                let mut state = state().lock().unwrap_or_else(|p| p.into_inner());
                if state.targets.contains_key(&id) {
                    state.tcp.insert(id, sample);
                    bump(&mut state);
                }
            }
        }
    }
}

async fn probe_once(probe: &TcpProbe) -> Option<Sample> {
    // 列表探测走短超时，避免一批 192.0.2.x 假地址把 loopback 等可达主机挤到「—」。
    match probe.run_list().await {
        ProbeOutcome::Done(sample) => Some(sample),
        ProbeOutcome::Gone => None,
    }
}

/// 排序用：有样本按毫秒；超时极大；没有样本更大（排最后）。
pub fn sort_key(host: &Host) -> u64 {
    match cell(host) {
        Some((_, _)) => match cell_sample(host) {
            Some(Sample::Rtt(rtt)) => rtt.as_millis().min(u128::from(u64::MAX - 2)) as u64,
            Some(Sample::Timeout) => u64::MAX - 1,
            None => u64::MAX,
        },
        None => u64::MAX,
    }
}

fn cell_sample(host: &Host) -> Option<Sample> {
    let state = state().lock().unwrap_or_else(|p| p.into_inner());
    if let Some(sample) = ssh_sample(&state, host.id) {
        return Some(sample);
    }
    state.tcp.get(&host.id).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use biaoterm_core::model::{AuthMethod, ProtocolSettings};
    use std::time::Duration;

    fn host(id: i64, jump: Option<i64>) -> Host {
        Host {
            id,
            group_id: None,
            name: format!("h{id}"),
            host: "127.0.0.1".into(),
            port: 22,
            username: "u".into(),
            auth_method: AuthMethod::Password,
            identity_id: None,
            proxy_id: None,
            jump_host_id: jump,
            proxy_mode: ProxyMode::None,
            tags: Vec::new(),
            sort: 0,
            legacy_algorithms: false,
            created_at: 0,
            updated_at: 0,
            protocol: ProtocolSettings::default(),
        }
    }

    #[test]
    fn jump_hosts_have_no_tcp_cell() {
        set_probe_enabled(true);
        let h = host(1, Some(9));
        assert!(cell(&h).is_none());
        assert!(!tcp_probe_eligible(&h));
    }

    #[test]
    fn version_does_not_deadlock_on_empty_state() {
        // 回归：主窗口每 500ms tick 都会调 version()；嵌套加锁会卡死 UI。
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = version();
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(2))
            .expect("version() must return without deadlocking");
    }

    #[test]
    fn tcp_sample_shows_when_enabled() {
        set_probe_enabled(true);
        let h = host(42, None);
        {
            let mut state = state().lock().unwrap();
            state.tcp.insert(42, Sample::Rtt(Duration::from_millis(12)));
        }
        let (text, level) = cell(&h).expect("cell");
        assert_eq!(text, "12ms");
        assert_eq!(level, Level::Good);
        set_probe_enabled(false);
        assert!(cell(&h).is_none());
        set_probe_enabled(true);
    }
}
