<p align="center">
  <img src="native/biaoterm-gpui/assets/brand/biaoterm-logo.svg" width="88" height="88" alt="BiaoTerm logo" />
</p>

<h1 align="center">BiaoTerm</h1>

<p align="center">
  <strong>A native SSH workspace. Built with Rust and GPUI.</strong><br />
  Terminals, file transfers, remote editing, and AI assistance in one desktop application.<br />
  Rendered natively with GPUI on the GPU: <strong>No Electron. No WebView2. No embedded browser.</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-native-DEA584?style=flat-square" alt="Built with Rust" />
  <img src="https://img.shields.io/badge/UI-GPUI-8B5CF6?style=flat-square" alt="GPUI native UI" />
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D4?style=flat-square" alt="Windows 10 and 11 x64" />
  <img src="https://img.shields.io/badge/Linux-x86__64%20%7C%20ARM64-FCC624?style=flat-square" alt="Linux x86_64 and ARM64" />
  <img src="https://img.shields.io/badge/macOS-arm64%20%7C%20Intel%20(preview)-000000?style=flat-square" alt="macOS Apple Silicon and Intel, preview builds" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-22C55E?style=flat-square" alt="GPL-3.0-or-later license" /></a>
</p>

<p align="center">
  <a href="https://github.com/0xdabiaoge/BiaoTerm/releases/latest"><strong>Download</strong></a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="https://github.com/0xdabiaoge/BiaoTerm">Repository</a> ·
  <a href="https://github.com/0xdabiaoge/BiaoTerm#readme">Docs</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

## Upstream & derivative notice

BiaoTerm is a **derivative** of the open-source project **[ZeeTerm](https://github.com/MoeShinX/ZeeTerm)** (this repository: [`0xdabiaoge/BiaoTerm`](https://github.com/0xdabiaoge/BiaoTerm)).

| | |
| :--- | :--- |
| **Upstream project** | [ZeeTerm](https://github.com/MoeShinX/ZeeTerm) (formerly Z-SSH) |
| **Upstream authors / maintainers** | [MoeShinX](https://github.com/MoeShinX) and ZeeTerm / Z-SSH contributors |
| **Upstream repository** | https://github.com/MoeShinX/ZeeTerm |
| **This repository** | https://github.com/0xdabiaoge/BiaoTerm |
| **License** | Continues under [GPL-3.0-or-later](LICENSE); see [NOTICE](NOTICE) for third-party and ported-code attribution |

Some UI and AI/SFTP-related pieces were adapted from [Netcatty](https://github.com/binaricat/Netcatty) (GPL-3.0-or-later); see `NOTICE`. Brand / env-var migration notes: [docs/MIGRATION-BRAND.md](docs/MIGRATION-BRAND.md).

## ✨ Highlights

- **Bring your own AI agent.** BiaoTerm finds the **Claude Code, Codex or OpenCode** already installed on your computer and lets it work on your servers from a chat panel next to the terminal: it sees the session it is attached to and runs commands there under the approval mode you pick (ask for every command, run read-only commands automatically, or full access). No agent installed? The built-in **BiaoPilot** works with any OpenAI-compatible or Anthropic endpoint.
- **Dual-pane file manager, Xftp style.** Local and remote folders side by side, docked right next to the terminal, in a tab of its own, or in a separate window. Drag files between the panes, follow the terminal's current directory, and keep a transfer queue with pause, resume and automatic reconnect.
- **Native, not a web page.** Written in Rust and drawn by GPUI on the GPU: no Electron, no WebView2, no embedded browser. It starts fast and stays light.
- **One workspace on Windows, Linux and macOS**, with end-to-end encrypted sync (WebDAV, S3, GitHub Gist or OneDrive) and up to five extra cloud backups.
- **Your secrets stay protected.** Saved passwords and keys are encrypted with the operating system's own facilities (DPAPI, Secret Service, macOS Keychain); an app lock covers the window while sessions keep running; updates are installed only after their signature is verified.

## ⚡ Rebuilt for native rendering

BiaoTerm's desktop interface and terminal rendering are implemented in Rust, with GPUI handling the UI and the Alacritty terminal engine maintaining terminal state.

**No Electron. No WebView2. No embedded browser UI.** The desktop application does not require a Node.js runtime.

![BiaoTerm workspace: split terminal panes, host tree and snippets bar](docs/images/terminal-split.png)

*Light skin shown. Screenshots use fictional hosts and a local demo backend.*

## 🧰 One workspace for remote operations

| Capability | What you can do |
| :--- | :--- |
| **Terminal workspace** | Work across tabs and split panes, detach tabs into separate windows, customize scrollback, and use themes and keyword highlighting. |
| **Sessions & authentication** | Organize connections in a searchable session tree. Use passwords, SSH keys, or an SSH agent; connect through proxies and jump hosts; configure port forwarding; or import hosts from your OpenSSH config file (`~/.ssh/config`). |
| **SFTP file management** | A dual-pane local / remote file manager docked beside the terminal, in a tab or in its own window. Drag to transfer, follow the terminal directory, and manage queued transfers with resume and automatic reconnect. |
| **Remote editing** | Edit remote files in tabs with syntax highlighting, save conflict checks, and recoverable drafts. |
| **AI assistance** | Drive the Claude Code, Codex or OpenCode installed on your computer, or use the built-in **BiaoPilot** with your own endpoint. Agents run commands in the attached session under per-command approval, automatic read-only mode, or full access. |
| **Encrypted sync & backup** | Sync through WebDAV, S3-compatible storage, GitHub Gist, or OneDrive. Keep encrypted local backups and additional cloud backup targets. |
| **Server overview** | Inspect CPU, memory, disk, and network information alongside your terminal. |
| **App lock** | Lock the workspace manually or after inactivity while sessions and transfers continue in the background. |

SSH is the primary workflow; **Telnet and serial connections** are also available. External AI tools are optional and have their own installation, account, and runtime requirements.

### A closer look

<table>
  <tr>
    <td width="50%"><img src="docs/images/hosts.png" alt="Host management: a grouped host tree and host cards" /><br /><sub><b>Host management</b>: groups, tags and OS icons for every host.</sub></td>
    <td width="50%"><img src="docs/images/sftp.png" alt="SFTP file manager with local and remote folders side by side" /><br /><sub><b>SFTP</b>: local and remote side by side, with a transfer queue.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/ai.png" alt="BiaoPilot investigating a server and asking for approval before a command" /><br /><sub><b>AI assistant</b>: read-only commands run automatically; anything that changes the server waits for your approval.</sub></td>
    <td width="50%"><img src="docs/images/themes.png" alt="Appearance settings with light and dark skins" /><br /><sub><b>Appearance</b>: 16 skins, light and dark, with separate terminal colors.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/overview.png" alt="Server overview panel beside a split terminal" /><br /><sub><b>Server overview</b>: CPU, memory, disk and network next to your terminal.</sub></td>
    <td width="50%"><img src="docs/images/forwards.png" alt="Port forwarding rules" /><br /><sub><b>Port forwarding</b>: local and remote tunnels, started with one click.</sub></td>
  </tr>
</table>

## Get started

**Supported platforms: Windows 10 / 11 (x64), Linux (x86_64 and ARM64), and macOS (Apple Silicon and Intel, preview builds).**

### Windows

1. Download `BiaoTerm-Setup-<version>.exe` from [GitHub Releases](https://github.com/0xdabiaoge/BiaoTerm/releases/latest).
2. Run the installer. Installation is per user and does not require administrator privileges.
3. Add a session, choose an authentication method, and connect. For SSH, review the server fingerprint before trusting a new host.

Data is stored in `%APPDATA%\BiaoTerm` by default. Set `BIATERM_DATA_DIR` to use a different directory.

**Portable version (no installer):** download `BiaoTerm-<version>-windows-x64-portable.zip`, extract it anywhere you can write to, and run `BiaoTerm.exe`. It keeps its data in a `data` folder beside the program instead of `%APPDATA%`, writes nothing to the registry, can run alongside an installed copy, and updates itself in the app. Saved passwords are bound to your Windows user (DPAPI), so to move to another computer or Windows user, export an offline backup file first.

### Linux

Requirements: x86_64 or ARM64, **glibc 2.35 or newer** (Ubuntu 22.04+, Debian 12+, or a distribution of the same generation), Wayland or X11, and a **Vulkan driver** (for example `mesa-vulkan-drivers`; the `.deb` recommends it). The ARM64 packages are preview builds until they have been verified on real ARM64 Linux desktops.

- **Debian / Ubuntu (`.deb`):** download `BiaoTerm-<version>-linux-x86_64.deb` (or `-linux-aarch64.deb` on ARM64) from [GitHub Releases](https://github.com/0xdabiaoge/BiaoTerm/releases/latest) and run `sudo apt install ./BiaoTerm-<version>-linux-<arch>.deb`. Remove it with `sudo apt remove biaoterm`.
- **Any distribution (`.tar.gz`):** download `BiaoTerm-<version>-linux-x86_64.tar.gz` (or `-linux-aarch64.tar.gz`), extract it, and run `./install.sh` inside the extracted folder. It installs to `~/.local` without root (`--prefix <dir>` changes the location); `~/.local/share/biaoterm/uninstall.sh` removes it. You can also run `./biaoterm` straight from the folder.

Both packages add the application menu entry and icon (application ID `app.biaoterm.BiaoTerm`). `biaoterm --version` prints the installed version. The programs live in `lib/biaoterm/` (`/usr/lib/biaoterm` for the `.deb`, `<prefix>/lib/biaoterm` for `install.sh`); the only command on your `PATH` is the `biaoterm` symlink in `bin/`. `biaoterm-mcp` is an internal helper that must stay next to the real `biaoterm` program, and both packages already place it there.

Updates: the in-app update window recognizes how BiaoTerm was installed. For the `.deb` it downloads and verifies the new package, then asks for administrator permission through the system prompt (`pkexec apt-get install`); for the `.tar.gz` it replaces the program files in place when the install folder is writable. If there is no `pkexec`, the prompt is cancelled, or the folder is not writable, the verified package is kept and the window shows how to install it by hand. Restart BiaoTerm afterwards (the window has a button for it).

Data is stored in `$XDG_DATA_HOME/BiaoTerm` (usually `~/.local/share/BiaoTerm`) with owner-only permissions; `BIATERM_DATA_DIR` still takes priority. Saved passwords and keys are protected through the desktop keyring (Secret Service: GNOME Keyring, KeePassXC, KWallet, and so on) — install and unlock one for best results. If no keyring service is running at all, BiaoTerm keeps its key in a file in the data directory instead and says so in the settings.

### macOS (Apple Silicon and Intel, preview)

Requirements: an Apple Silicon Mac (M1 or newer) or an Intel Mac, running **macOS 14 or newer**. Both are preview builds until they have been verified on real hardware. The Intel build is not a Universal binary: download the zip that matches your Mac.

On Apple Silicon you can also use [Homebrew](https://brew.sh/) (the cask does not offer the Intel build yet; on an Intel Mac install manually): `brew install --cask 0xdabiaoge/BiaoTerm` (update with `brew upgrade --cask biaoterm`; the first launch still has to be allowed once, see step 2). Or install manually:

1. Download `BiaoTerm-<version>-macos-arm64.zip` (Apple Silicon) or `BiaoTerm-<version>-macos-x64.zip` (Intel) from [GitHub Releases](https://github.com/0xdabiaoge/BiaoTerm/releases/latest), unzip it, and drag `BiaoTerm.app` into your Applications folder.
2. The first launch is blocked: the macOS build is not signed with an Apple Developer ID and not notarized (it carries only an ad-hoc signature). Double-click BiaoTerm in Applications once, then open **System Settings → Privacy & Security**, scroll to the bottom and click **Open Anyway**. After that it opens normally. Alternatively, run `xattr -dr com.apple.quarantine /Applications/BiaoTerm.app` in Terminal and open it again. Since macOS 15, right-click → Open no longer bypasses this.
3. When you save a password, and the first time you start a newly updated version, macOS may ask whether "BiaoTerm wants to use the keychain". Choose **Always Allow**.

There is no in-app auto-update on macOS yet (both architectures only show a notice). To update, run `brew upgrade --cask biaoterm`, or download the new version for your architecture from [GitHub Releases](https://github.com/0xdabiaoge/BiaoTerm/releases/latest) and replace BiaoTerm in Applications; your data and saved hosts are not affected. Data is stored in `~/Library/Application Support/BiaoTerm` (`BIATERM_DATA_DIR` still takes priority).

## 🔐 Security & data ownership

- **Local storage by default.** Sessions and application data stay on your machine; you choose whether to configure cloud synchronization or AI services.
- **Protected saved credentials.** Passwords, stored private keys, passphrases, and synchronization secrets use Windows DPAPI, bound to the Windows user context. On macOS they are kept in the system Keychain. On Linux they are encrypted with a random vault key held in the desktop keyring (Secret Service).
- **Encrypted synchronization.** Sync packages use **Argon2id + XChaCha20-Poly1305** with a master password. Use encrypted export or sync when moving credentials between machines.
- **SSH host-key verification.** Review unknown hosts and changed fingerprints before connecting.
- **Verified updates.** The updater validates the release signature and signed version before running the installer.

The app lock protects an unattended workspace; it does not replace operating-system security. AI services receive the context needed for the operations you enable, so choose their permissions and provider accordingly.

## Under the hood

| Layer | Implementation |
| :--- | :--- |
| Desktop UI | Rust · GPUI · GPUI Kit |
| Terminal state | Alacritty terminal engine |
| SSH / SFTP | `russh` · `russh-sftp` |
| Async runtime | Tokio |
| Local storage | SQLite · Windows DPAPI · Linux Secret Service |
| Encrypted sync | Argon2id · XChaCha20-Poly1305 |
| Distribution | NSIS installer · `.deb` / `.tar.gz` for Linux · `.zip` for macOS · minisign update verification |

The repository uses two Cargo workspaces:

- **`crates/`** — Shared application core, runtime, Windows integration, and MCP tool bridge.
- **`native/`** — GPUI application, terminal and session components, editor, highlighting, updater, and installer.

## Build from source

Requirements: **Windows 10/11 x64**, the Rust MSVC toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml), and **Visual Studio 2022 C++ Build Tools** with a Windows SDK. Building the installer also requires [NSIS](https://nsis.sourceforge.io/). The project uses the `ring` SSH backend; CMake and NASM are not required.

```powershell
git clone https://github.com/0xdabiaoge/BiaoTerm.git
cd BiaoTerm

# Build the native application
cargo build --manifest-path native/Cargo.toml --release --locked

# Run formatting, lint, test, and gate-profile checks
powershell -File scripts/gates.ps1

# Build the Windows installer (PowerShell 7)
pwsh -File native/installer/build.ps1
```

The application binary is written to `native/target/release/biaoterm-gpui.exe`; installers are written to `native/installer/out/`.

**Linux:** install the system packages with `scripts/linux-build-deps.sh` (the list lives in that script; CI uses it too) and the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml), then:

```bash
git clone https://github.com/0xdabiaoge/BiaoTerm.git
cd BiaoTerm

# Build the native application
cargo build --manifest-path native/Cargo.toml --release --locked

# Format, lint, test (inside a throw-away D-Bus session with an unlocked keyring) and gate-profile checks
scripts/gates.sh

# Build the .deb and .tar.gz into dist/<version>/
scripts/package-linux.sh
```

The application binary is written to `native/target/release/biaoterm-gpui`. Release packages must be built on Ubuntu 22.04 to keep the glibc 2.35 baseline; see [docs/RELEASING.md](docs/RELEASING.md).

See [AGENTS.md](AGENTS.md) for development conventions and isolated test-data requirements, and [docs/RELEASING.md](docs/RELEASING.md) for release and signing instructions.

## 💬 Community & project links

- **[GitHub · BiaoTerm](https://github.com/0xdabiaoge/BiaoTerm)** — Questions, feedback, and discussion.
- **[Repository README](https://github.com/0xdabiaoge/BiaoTerm#readme)** — User guide and changelog live in-repo; downloads are published on GitHub Releases.
- **[GitHub Issues](https://github.com/0xdabiaoge/BiaoTerm/issues)** — Bug reports and feature requests. Include the app version, reproduction steps, and sanitized screenshots or logs. In the app, **Settings → About → Feedback** opens the new-issue page with the version and system already filled in.
- **[Changelog](CHANGELOG.md)** — Release history and recent changes.

## License & acknowledgements

BiaoTerm is open source under **[GPL-3.0-or-later](LICENSE)**. It is a derivative of **[ZeeTerm](https://github.com/MoeShinX/ZeeTerm)** (upstream authors / maintainers: [MoeShinX](https://github.com/MoeShinX)), which itself descends from Z-SSH by the same lineage.

- Upstream repository: https://github.com/MoeShinX/ZeeTerm  
- This repository: https://github.com/0xdabiaoge/BiaoTerm  

Third-party components, adapted code, and acknowledgements are documented in [NOTICE](NOTICE) and [native/NOTICE](native/NOTICE) (including Netcatty).
