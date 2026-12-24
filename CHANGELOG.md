# 更新日志

## [v0.5.0](https://github.com/CouesF/agent-proxy-launcher/releases/tag/v0.5.0)

- 本地版本与公开发布版本分开管理。本地继续迭代，GitHub Release 使用独立的发布号。
- 启动区按 Codex、Antigravity 和 Devin 分组，只显示勾选的客户端。
- 增加 Codex CLI 检测、代理安装、登录和启动。
- GitHub 仓库更名为 `agent-proxy-launcher`。
- 加入 Devin Desktop（原 Windsurf）的安装检测、官方下载入口和代理启动。
- 代理、启动客户端和协作统一为可点击标题行展开的面板。
- 支持 Codex 与 agy 双向 MCP 协作、动态模型目录和推理强度参数。
- 本次公开资产为 Apple 芯片 Mac DMG 和 SHA-256 校验文件；未提供 Windows ZIP。

## [v0.4.0](https://github.com/CouesF/agent-proxy-launcher/releases/tag/v0.4.0)

- 增加带账号密码的 HTTPS 代理，使用本机转发端口；上游失败不回退直连。
- Apple 芯片 Mac 安装包使用旧项目名，历史资产保持不变。

## 本地迭代 v0.5.3

- 协作 MCP 的 status 会返回当前可用模型和 effort，delegate 可按任务传入 model / effort。
- 支持把 luna light 解析为当前的 gpt-6-luna + low，不再写死旧模型名单。
- 重做启动器界面：拆分前端组件，三列客户端卡片，协作改为两个独立开关。

## 本地迭代 v0.5.2

- 增加可选反向协作：agy 通过 MCP 把任务交给本机 Codex CLI，并转发启动器代理。
- 两个协作方向可以同时接通：Codex → agy，以及 agy → Codex。互相派发时会阻止再次回叫。
- 同一份安装包按本机实际安装的客户端显示功能，不按用户单独打包。

## 本地迭代 v0.5.1

- 增加“用代理启动 agy”：打开终端并注入启动器代理环境，启动器需保持运行。也可用 `--launch-agy` 在打开启动器后自动执行这一步。
- 启动器拉起的 Codex、Antigravity、agy 以及协作 MCP 统一使用新加坡时区 `Asia/Singapore`。
- 启动器日志改为新加坡时间显示。

## 本地迭代 v0.5.0

- 启动器改为同时支持 Codex、Antigravity 桌面端和 agy CLI，按本机实际安装情况显示。
- HTTPS 账号密码代理继续通过本机转发端口提供给所有客户端，不依赖 Clash。
- 增加 agy 检测、代理登录和登录状态检查。
- 增加可选的 Codex → agy 单向协作，并在 MCP 配置中转发代理变量。

## v0.3.3

- 支持自动检测当前用户安装的 Windows 商店版 Codex / ChatGPT。
- 优先读取 AppxManifest.xml 中的实际桌面入口，修复 Codex 包使用 ChatGPT.exe 时选错程序的问题；已有配置会自动纠正。
- 统一 WindowsApps 目录映射和扩展路径的比较，修复运行状态、正常退出和启动结果识别。
- 启动时使用应用所在目录，并在启动失败时记录进程退出状态。
- 复制的 PowerShell 启动脚本使用相同的进程识别逻辑。
- 调整桌面库构建配置，避免 Windows GNU 构建超过 DLL 导出符号上限。
- 发布构建改为自有 Windows 电脑和 Mac 执行，Windows 便携 ZIP 包含所需 DLL；提供本机构建和发布脚本。
