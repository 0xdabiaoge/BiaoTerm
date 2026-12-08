//! 主机规格缓存（连上之后由状态采集写入），主机列表「信息」列用。只存本机。

use std::collections::BTreeMap;

use rusqlite::params;

use crate::error::ZeetermError;
use crate::ssh::stats::ServerStats;
use crate::store::db::Database;

/// 一台主机最近一次采到的规格。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostSpecs {
    /// 短系统名，如 `Ubuntu`；没有时为空串（界面回退到 `host_os` 图标）。
    pub os_label: String,
    pub cores: Option<u32>,
    pub mem_mib: Option<u64>,
    /// 根分区总容量（MiB），没有读数时是 `None`。
    pub disk_mib: Option<u64>,
    pub updated_at: i64,
}

impl HostSpecs {
    /// 列表 / 卡片上的信息行：`Ubuntu · 4核 · 8G · 120G`；啥都没有时是空串。
    pub fn info_line(&self) -> String {
        format_info_line(
            self.os_label.as_str(),
            self.cores,
            self.mem_mib,
            self.disk_mib,
        )
    }

    /// 有没有值得显示的内容（系统名或任一规格）。
    pub fn is_empty(&self) -> bool {
        self.os_label.trim().is_empty()
            && self.cores.is_none()
            && self.mem_mib.is_none()
            && self.disk_mib.is_none()
    }
}

/// 从一次状态采样抽出要落库的规格。
pub fn specs_from_stats(stats: &ServerStats) -> HostSpecs {
    HostSpecs {
        os_label: short_os_label(&stats.os_name),
        cores: stats.cpu_cores.filter(|c| *c > 0),
        mem_mib: stats.mem_total_mib.filter(|m| *m > 0),
        disk_mib: stats
            .disk_total_mib
            .filter(|d| d.is_finite() && *d > 0.0)
            .map(|d| d.round() as u64),
        updated_at: 0,
    }
}

/// `os_name`（如 `Ubuntu 22.04.3 LTS`）压成短标签。
pub fn short_os_label(os_name: &str) -> String {
    let trimmed = os_name.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let first = trimmed
        .split(|c: char| c.is_whitespace() || c == '/')
        .find(|part| !part.is_empty())
        .unwrap_or(trimmed);
    let mut label = first.chars().take(24).collect::<String>();
    if label.eq_ignore_ascii_case("linux") {
        return String::new();
    }
    if let Some(first_ch) = label.chars().next() {
        if first_ch.is_ascii_lowercase() {
            label = format!(
                "{}{}",
                first_ch.to_ascii_uppercase(),
                label.chars().skip(1).collect::<String>()
            );
        }
    }
    label
}

/// 拼信息行；空段跳过。
pub fn format_info_line(
    os_label: &str,
    cores: Option<u32>,
    mem_mib: Option<u64>,
    disk_mib: Option<u64>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    let os = os_label.trim();
    if !os.is_empty() {
        parts.push(os.to_owned());
    }
    if let Some(cores) = cores.filter(|c| *c > 0) {
        parts.push(format!("{cores}核"));
    }
    if let Some(mem) = mem_mib.filter(|m| *m > 0) {
        parts.push(format_gib_short(mem));
    }
    if let Some(disk) = disk_mib.filter(|d| *d > 0) {
        parts.push(format_gib_short(disk));
    }
    parts.join(" · ")
}

fn format_gib_short(mib: u64) -> String {
    if mib < 1024 {
        format!("{mib}M")
    } else {
        let gib = (mib as f64) / 1024.0;
        if (gib - gib.round()).abs() < 0.05 {
            format!("{}G", gib.round() as u64)
        } else {
            format!("{gib:.1}G")
        }
    }
}

fn from_sql_u64(value: Option<i64>) -> Option<u64> {
    value.filter(|v| *v >= 0).map(|v| v as u64)
}

impl Database {
    pub fn host_specs_list(&self) -> Result<BTreeMap<i64, HostSpecs>, ZeetermError> {
        self.with_conn(|conn| {
            let mut statement = conn.prepare(
                "SELECT host_id, os_label, cores, mem_mib, disk_mib, updated_at FROM host_specs",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    HostSpecs {
                        os_label: row.get::<_, String>(1)?,
                        cores: row.get::<_, Option<i64>>(2)?.map(|v| v as u32),
                        mem_mib: from_sql_u64(row.get(3)?),
                        disk_mib: from_sql_u64(row.get(4)?),
                        updated_at: row.get(5)?,
                    },
                ))
            })?;
            let mut map = BTreeMap::new();
            for row in rows {
                let (id, specs) = row?;
                map.insert(id, specs);
            }
            Ok(map)
        })
    }

    /// 写入 / 覆盖一台主机的规格。内容没变返回 `false`。
    pub fn host_specs_set(&self, host_id: i64, specs: &HostSpecs) -> Result<bool, ZeetermError> {
        let now = crate::store::hosts::now_unix();
        self.with_conn(|conn| {
            let existing = conn
                .query_row(
                    "SELECT os_label, cores, mem_mib, disk_mib FROM host_specs WHERE host_id = ?1",
                    params![host_id],
                    |row| {
                        let os: String = row.get(0)?;
                        let cores = row.get::<_, Option<i64>>(1)?.map(|v| v as u32);
                        let mem = from_sql_u64(row.get(2)?);
                        let disk = from_sql_u64(row.get(3)?);
                        Ok(HostSpecs {
                            os_label: os,
                            cores,
                            mem_mib: mem,
                            disk_mib: disk,
                            updated_at: 0,
                        })
                    },
                )
                .ok();
            if let Some(existing) = existing.as_ref() {
                if existing.os_label == specs.os_label
                    && existing.cores == specs.cores
                    && existing.mem_mib == specs.mem_mib
                    && existing.disk_mib == specs.disk_mib
                {
                    return Ok(false);
                }
            }
            conn.execute(
                "INSERT INTO host_specs (host_id, os_label, cores, mem_mib, disk_mib, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT(host_id) DO UPDATE SET \
                   os_label = excluded.os_label, \
                   cores = excluded.cores, \
                   mem_mib = excluded.mem_mib, \
                   disk_mib = excluded.disk_mib, \
                   updated_at = excluded.updated_at",
                params![
                    host_id,
                    specs.os_label,
                    specs.cores.map(|v| v as i64),
                    specs.mem_mib.map(|v| v as i64),
                    specs.disk_mib.map(|v| v as i64),
                    now
                ],
            )?;
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Database;

    #[test]
    fn format_info_line_skips_empty_parts() {
        assert_eq!(format_info_line("", None, None, None), "");
        assert_eq!(
            format_info_line("Ubuntu", Some(4), Some(8192), Some(122_880)),
            "Ubuntu · 4核 · 8G · 120G"
        );
        assert_eq!(format_info_line("", Some(2), Some(512), None), "2核 · 512M");
        assert_eq!(format_info_line("Debian", None, None, None), "Debian");
    }

    #[test]
    fn short_os_label_takes_first_token() {
        assert_eq!(short_os_label("Ubuntu 22.04.3 LTS"), "Ubuntu");
        assert_eq!(short_os_label("debian"), "Debian");
        assert_eq!(short_os_label("Linux"), "");
        assert_eq!(short_os_label(""), "");
    }

    #[test]
    fn set_list_and_follow_the_host() {
        let db = Database::open_in_memory().unwrap();
        let host_id = db
            .host_save(&crate::store::tests::sample_host(None, None))
            .unwrap()
            .id;
        assert!(db.host_specs_list().unwrap().is_empty());
        let specs = HostSpecs {
            os_label: "Ubuntu".into(),
            cores: Some(4),
            mem_mib: Some(8192),
            disk_mib: Some(102_400),
            updated_at: 0,
        };
        assert!(db.host_specs_set(host_id, &specs).unwrap());
        assert!(!db.host_specs_set(host_id, &specs).unwrap());
        let loaded = db.host_specs_list().unwrap();
        let got = loaded.get(&host_id).unwrap();
        assert_eq!(got.info_line(), "Ubuntu · 4核 · 8G · 100G");
        db.host_delete(host_id).unwrap();
        assert!(db.host_specs_list().unwrap().is_empty());
    }

    #[test]
    fn specs_from_stats_maps_fields() {
        let stats = ServerStats {
            os_name: "Ubuntu 24.04 LTS".into(),
            cpu_cores: Some(8),
            mem_total_mib: Some(16_384),
            disk_total_mib: Some(512_000.0),
            ..Default::default()
        };
        let specs = specs_from_stats(&stats);
        assert_eq!(specs.info_line(), "Ubuntu · 8核 · 16G · 500G");
    }
}
