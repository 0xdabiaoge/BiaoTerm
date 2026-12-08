//! 主机备注。列表副标题 / 表单字段用；同步与备份经 [`crate::sync::package::HostRecord::note`]。

use std::collections::BTreeMap;

use rusqlite::params;

use crate::error::ZeetermError;
use crate::store::db::Database;

/// 备注最长字符数（按 Unicode 标量计）；再长截断保存。
pub const MAX_NOTE_CHARS: usize = 500;

impl Database {
    pub fn host_notes_list(&self) -> Result<BTreeMap<i64, String>, ZeetermError> {
        self.with_conn(|conn| {
            let mut statement = conn.prepare("SELECT host_id, note FROM host_notes")?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut map = BTreeMap::new();
            for row in rows {
                let (host_id, note) = row?;
                if !note.is_empty() {
                    map.insert(host_id, note);
                }
            }
            Ok(map)
        })
    }

    /// 写入备注；空串删除行。返回是否有变化。
    pub fn host_notes_set(&self, host_id: i64, note: &str) -> Result<bool, ZeetermError> {
        let cleaned = clean_note(note);
        let now = crate::store::hosts::now_unix();
        self.with_conn(|conn| {
            let existing: Option<String> = conn
                .query_row(
                    "SELECT note FROM host_notes WHERE host_id = ?1",
                    params![host_id],
                    |row| row.get::<_, String>(0),
                )
                .ok();
            if cleaned.is_empty() {
                if existing.is_none() {
                    return Ok(false);
                }
                conn.execute("DELETE FROM host_notes WHERE host_id = ?1", params![host_id])?;
                return Ok(true);
            }
            if existing.as_deref() == Some(cleaned.as_str()) {
                return Ok(false);
            }
            conn.execute(
                "INSERT INTO host_notes (host_id, note, updated_at) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(host_id) DO UPDATE SET note = excluded.note, updated_at = excluded.updated_at",
                params![host_id, cleaned, now],
            )?;
            Ok(true)
        })
    }
}

/// 去掉首尾空白和控制字符，截到 [`MAX_NOTE_CHARS`]。
pub fn clean_note(raw: &str) -> String {
    let trimmed = raw.trim();
    let filtered: String = trimmed
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    let filtered = filtered.trim();
    filtered.chars().take(MAX_NOTE_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Database;

    #[test]
    fn set_clear_and_follow_the_host() {
        let db = Database::open_in_memory().unwrap();
        let host_id = db
            .host_save(&crate::store::tests::sample_host(None, None))
            .unwrap()
            .id;
        assert!(db.host_notes_list().unwrap().is_empty());
        assert!(db.host_notes_set(host_id, "  生产机  ").unwrap());
        assert!(!db.host_notes_set(host_id, "生产机").unwrap());
        assert_eq!(
            db.host_notes_list()
                .unwrap()
                .get(&host_id)
                .map(String::as_str),
            Some("生产机")
        );
        assert!(db.host_notes_set(host_id, "   ").unwrap());
        assert!(db.host_notes_list().unwrap().is_empty());
        db.host_notes_set(host_id, "x").unwrap();
        db.host_delete(host_id).unwrap();
        assert!(db.host_notes_list().unwrap().is_empty());
    }

    #[test]
    fn clean_note_truncates() {
        let long: String = "啊".repeat(MAX_NOTE_CHARS + 10);
        assert_eq!(clean_note(&long).chars().count(), MAX_NOTE_CHARS);
    }
}
