# Agent Proxy Launcher（代理启动器）

在 macOS 和 Windows 上，为 Codex、Antigravity 的桌面端和 CLI，以及 Devin Desktop 使用同一套代理。只显示你选中的客户端，不需要修改系统代理。可选开启 Codex ↔ agy 协作。

[下载公开版](https://github.com/CouesF/agent-proxy-launcher/releases/latest) · [更新日志](CHANGELOG.md) · [反馈问题](https://github.com/CouesF/agent-proxy-launcher/issues)

本项目源自于凯歌的 [Codex Proxy Launcher](https://github.com/yukaige/codex-proxy-launcher)，保留原作者版权声明和 [MIT 许可证](LICENSE)。这是独立社区工具，与 OpenAI、Google 无官方关联。

## 下载与安装

**当前公开版 [v0.5.0](https://github.com/CouesF/agent-proxy-launcher/releases/tag/v0.5.0)** 提供 Apple 芯片 Mac 安装包：[下载 DMG](https://github.com/CouesF/agent-proxy-launcher/releases/download/v0.5.0/Agent-Proxy-Launcher-v0.5.0-macos-arm64.dmg) · [SHA-256 校验值](https://github.com/CouesF/agent-proxy-launcher/releases/download/v0.5.0/SHA256SUMS.txt)。本次未提供 Windows ZIP；Windows x64 可从源码构建。

当前源码使用以下名称：

- **仓库与程序名**：`agent-proxy-launcher`，Windows 可执行文件为 `agent-proxy-launcher.exe`。
- **桌面应用显示名**：代理启动器；macOS 应用为 `代理启动器.app`。
- **发布包名**：`Agent-Proxy-Launcher-v<版本>-macos-arm64.dmg`、`Agent-Proxy-Launcher-v<版本>-windows-x64.zip`；实际资产以对应发行页为准。

macOS 11 或更高版本（Apple 芯片）：打开 DMG，将里面的应用拖入「应用程序」。Windows 10 1803 或更高版本（x64）：解压 ZIP 并运行 EXE；若包含 `WebView2Loader.dll`，与 EXE 放在同一目录。Windows 版是便携程序，不提供 MSI/NSIS 安装包，并需要 Microsoft Edge WebView2 Runtime。当前不支持 Linux。

只有本地构建或发行页上实际列出的包可用。正式发布脚本会为上传的包附上 `SHA256SUMS.txt`；早期发行的校验值见对应发行说明。当前构建不使用商业代码签名，macOS 构建采用临时签名，未公证。

## 快速开始

1. 点击「01 代理配置」标题行展开，启用代理并输入地址。支持 SOCKS5、HTTP CONNECT 或带账号密码的 HTTPS。点击「测试代理」检查端口、握手和 HTTPS 请求。
2. 在「02 启动客户端 → 选择客户端」勾选你使用的程序。Codex 桌面端、Codex CLI、Antigravity 桌面端、agy CLI、Devin 桌面端可单独选择；选项会保存在本机。取消勾选只隐藏卡片，不会停止、卸载或更改客户端设置。
3. 已安装桌面端可直接点「代理启动」；未找到时点「选择应用」，选择现有的 `.app` 或 `.exe`。启动器能检测 Windows 商店版 Codex / ChatGPT，但不安装桌面客户端。
4. CLI 可通过代理下载安装。Codex CLI 支持桌面端随附版本或独立安装，登录入口为「打开登录」。Antigravity 桌面端不包含 agy；在 agy 卡片点击「生成登录链接」，复制到你选择的浏览器完成授权，然后把授权码或回调链接贴回启动器。用代理打开的 CLI 终端会继承代理变量，普通终端不会自动继承。
5. 如需确认桌面端的业务流量，先发起一次请求，再点击「验证流量」。该功能依赖「代理配置 → 高级设置与诊断」中的 Chromium net-log 选项。

「应用详情与工具」提供应用路径、版本和复制脚本功能。macOS 生成 zsh 脚本，Windows 生成 PowerShell 脚本；不会持久修改当前终端。Windows 商店版请使用「代理启动」，不支持复制其启动脚本。

**Devin Desktop** 也可识别仍使用 Windsurf 名称的安装。未安装时，在 Devin 卡片点击「官方下载」可前往 [Devin 下载页](https://devin.ai/download)，安装后重新检测或手动选择应用。启动器传入 Electron 代理参数和后台代理环境；语言服务器或扩展是否走代理，以实际流量和 Devin 自身代理设置为准。当前不管理 Devin CLI，也未把 Devin 接入协作桥。

## 双向协作

使用同一个启动器也可以完全不启用协作。需要协作时，安装并登录 agy，准备好相应的 Codex 客户端，点击「03 协作」标题行展开，独立开启所需方向：

- **Codex → agy**：Codex 通过 `agy_bridge` 调用本机 agy。配置写入 Codex 的 `config.toml`。
- **agy → Codex**：agy 通过 `codex_bridge` 调用本机 Codex CLI。配置写入 `~/.gemini/config/mcp_config.json`。

两个方向可以同时启用；单次委派不允许再调用对侧桥接，避免递归。MCP 的 `*_status` 提供当前模型目录，委派可指定 `model` 和 `effort`。修改协作设置或升级启动器后，请通过新启动器重新启动相关客户端，让它们读取更新后的桥接路径和代理环境。启动器拉起的客户端及协作进程使用 `Asia/Singapore` 时区。

## 代理行为与排查

- **测试通过不代表流量已走代理。** 「测试代理」检查代理可达；「代理启动」表示参数已传入；「验证流量」才会检查本次 Chromium net-log 中是否有代理路由证据。可与代理软件的连接日志交叉确认。
- **HTTPS 账号密码模式需要启动器保持运行。** 客户端访问 `127.0.0.1` 上的临时 HTTP 转发端口，由启动器通过 TLS 连接上游并处理认证。上游失败不会回退直连；账号密码不放进启动命令、子进程环境或复制脚本。关闭启动器会断开依赖旧端口的客户端，需用新启动器重新启动这些客户端。
- **Windows 上的 SOCKS5**：Chromium 使用 SOCKS5，后台进程和 CLI 使用同端口的 HTTP CONNECT，因此需要代理软件的混合端口。带账号密码的代理请使用 HTTPS 模式。
- **已有桌面端实例**：新参数不会可靠套用到现有实例。退出后重新启动，或在高级设置中启用「启动前退出已有实例」。
- **直连白名单**：回环和内网 IP 段默认绕过。域名不会因为解析到内网 IP 自动匹配 Chromium 的 CIDR 规则，需单独添加域名。输入完整 URL 只保存主机名和显式端口。
- **Windows 商店版 Codex**：启动器临时写入并恢复 `~/.codex/.env`。app-server 自行重启后可能不再继承代理，需从启动器重新启动并验证。应用包、系统代理和系统证书不会被修改。

配置保存在当前用户的应用数据目录。升级保留原应用标识 `com.codexproxy.launcher` 和原配置文件名，无需重新输入代理。macOS 日志目录为 `~/Library/Logs/CodexProxy/`，Windows 可从「高级设置与诊断 → 打开日志目录」访问。`launcher.log` 会脱敏；`codex-net-log.json`、`antigravity-net-log.json` 和 `devin-net-log.json` 由相应客户端生成，分享前请检查其中的访问域名和连接信息。

## 从源码运行

需要 Node.js 20.19+ 或 22.12+、当前稳定版 Rust，以及对应平台的 [Tauri 2 开发依赖](https://v2.tauri.app/start/prerequisites/)。

```bash
npm ci
npm run dev            # Tauri 桌面应用
npm run dev:renderer   # 浏览器模拟预览，不启动真实客户端
npm run typecheck
npm test
```

本机 Apple 芯片 Mac 只构建可安装的 `.app`（不发 Release）：

```bash
npm run version:local
npm run tauri -- build --target aarch64-apple-darwin --bundles app
```

产物位于 `src-tauri/target/aarch64-apple-darwin/release/bundle/macos/代理启动器.app`。将应用复制到 `/Applications` 即可安装。更新前若还有程序依赖旧启动器的 HTTPS 转发，先结束该会话，或保留旧进程直至切换完成。

## 构建和发布

[`versions.json`](versions.json) 的 `local` 用于本地迭代，`release` 用于公开打包。当前本地版本为 `0.5.3`，公开版为 `0.5.0`。构建脚本会暂时切换到公开版本，完成后恢复本地版本。

- **macOS Apple 芯片**：运行 `bash scripts/build-macos.sh`，构建并校验 DMG，放入 `release/v<版本>/`。
- **Windows x64**：运行 `./scripts/build-windows.ps1`，输出 Windows 便携 ZIP 到相同目录结构。使用 GNU 工具链时需要匹配的 MSYS2 MinGW64 工具链；必要时用 `-MingwBin` 指定路径。
- **发布**：从同一源码提交构建，准备并推送对应 `v<版本>` 标签。使用 GitHub CLI 从 [`RELEASE_NOTES.md`](RELEASE_NOTES.md) 创建草稿，上传已验证的包和 `SHA256SUMS.txt`，核对后发布。也可运行 `./scripts/publish-release.ps1`，它接受至少一个平台的包。GitHub 托管源码和下载，不执行发布构建。
