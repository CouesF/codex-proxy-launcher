Agent Proxy Launcher（代理启动器）现可用同一套代理启动 Codex 和 Antigravity 的桌面端及 CLI。仓库已更名为 `agent-proxy-launcher`，源自 [yukaige/codex-proxy-launcher](https://github.com/yukaige/codex-proxy-launcher)。

- 启动区只显示勾选的客户端，Codex 和 Antigravity 的桌面端、CLI 可分别选择。
- 代理、启动客户端和协作统一为可点击标题行展开的面板；代理配置和协作默认收起。
- 支持勾选并代理启动 Devin Desktop（原 Windsurf），未安装时可打开官方下载页。
- 可通过代理安装、登录和启动 Codex CLI 或 agy。
- 支持通过 MCP 双向协作，两个方向可独立开启；委派时可指定模型和推理强度，并防止递归回叫。
- Windows 商店版 Codex / ChatGPT 支持从启动器单应用代理启动；无需系统代理或 TUN。

## 下载

- **Apple 芯片 Mac**：下载 `Agent-Proxy-Launcher-v0.5.0-macos-arm64.dmg`，打开后将「代理启动器」拖入「应用程序」。
- **Windows x64**：本次未附 Windows ZIP，可按 README 从源码构建。
- **校验**：`SHA256SUMS.txt` 包含安装包的 SHA-256 校验值。

发布物没有商业代码签名。启动期间新开的 Codex CLI 可能读到短暂存在的代理值；app-server 后续自行重启时可能需要重新通过启动器启动。请结合代理连接日志验证实际流量。
