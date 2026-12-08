# 品牌、环境变量与上游溯源

## 上游项目（二改来源）

BiaoTerm 是对开源项目 **ZeeTerm** 的二改衍生版，不是无关的全新产品。

| 项 | 内容 |
| --- | --- |
| 原项目名称 | ZeeTerm（前身：Z-SSH） |
| 原作者 / 上游维护方 | [MoeShinX](https://github.com/MoeShinX) 及 ZeeTerm / Z-SSH 贡献者 |
| 原项目仓库 | https://github.com/MoeShinX/ZeeTerm |
| 本项目仓库 | https://github.com/0xdabiaoge/BiaoTerm |
| 许可证 | GPL-3.0-or-later（与上游一致；全文见根目录 `LICENSE`） |
| 详细溯源 | 根目录 `NOTICE`、`native/NOTICE`（含 Netcatty 等第三方改编说明） |

## 环境变量与 MCP 工具名前缀迁移

对外前缀已统一为 **BIATERM_** / **biaoterm**。

| 旧（ZeeTerm） | 新（BiaoTerm） |
| --- | --- |
| `ZEETERM_*` | `BIATERM_*` |
| `ZEETERM_DATA_DIR` | `BIATERM_DATA_DIR` |
| `mcp__zeeterm__*` | `mcp__biaoterm__*` |
| 包名 / crate `zeeterm-*` | `biaoterm-*` |
| 默认数据目录 `%APPDATA%\ZeeTerm` | `%APPDATA%\BiaoTerm` |

脚本、CI、本地测试钩子若仍写旧前缀，请改为上表右侧。本仓库不再读取 `ZEETERM_*`。

溯源与第三方许可见根目录 `LICENSE`（GPL-3.0-or-later）与 `NOTICE`（含 ZeeTerm / Z-SSH / Netcatty）。
