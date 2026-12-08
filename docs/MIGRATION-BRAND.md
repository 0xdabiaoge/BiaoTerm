# 环境变量与 MCP 工具名前缀迁移

BiaoTerm 由 ZeeTerm 衍生改名。对外前缀已统一为 **BIATERM_** / **biaoterm**。

| 旧（ZeeTerm） | 新（BiaoTerm） |
| --- | --- |
| `ZEETERM_*` | `BIATERM_*` |
| `ZEETERM_DATA_DIR` | `BIATERM_DATA_DIR` |
| `mcp__zeeterm__*` | `mcp__biaoterm__*` |
| 包名 / crate `zeeterm-*` | `biaoterm-*` |
| 默认数据目录 `%APPDATA%\ZeeTerm` | `%APPDATA%\BiaoTerm` |

脚本、CI、本地测试钩子若仍写旧前缀，请改为上表右侧。本仓库不再读取 `ZEETERM_*`。

溯源与第三方许可见根目录 `LICENSE`（GPL-3.0-or-later）与 `NOTICE`（含 ZeeTerm / Z-SSH / Netcatty）。
