-- 主机规格缓存（核数 / 内存 / 磁盘）与本机备注。
-- 只存本机，不进配置同步和备份：规格下次连上会刷新；备注同步是后续事项。
-- 写好的迁移不再改，新增列走新迁移。

CREATE TABLE host_specs (
    host_id    INTEGER PRIMARY KEY REFERENCES hosts(id) ON DELETE CASCADE,
    os_label   TEXT    NOT NULL DEFAULT '',
    cores      INTEGER,
    mem_mib    INTEGER,
    disk_mib   INTEGER,
    updated_at INTEGER NOT NULL
);

CREATE TABLE host_notes (
    host_id    INTEGER PRIMARY KEY REFERENCES hosts(id) ON DELETE CASCADE,
    note       TEXT    NOT NULL DEFAULT '',
    updated_at INTEGER NOT NULL
);
