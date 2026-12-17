# 变更日志 (Changelog)

## v0.8.1 (2026-12-17) — 品牌更名 Landdive 与全新 `LDive` Logo 发布

- **项目全面更名为 `Landdive` (`landdive`)**：Crate / 二进制可执行文件更名为 `landdive.exe`，默认配置与状态目录迁至 `%APPDATA%\landdive\config.toml` 与 `%LOCALAPPDATA%\landdive`，Windows 托盘、悬浮条标题、单实例锁与 `--probe` 诊断标题同步更新。
- **全新 `LDive` 视觉品牌系统 (`scripts/generate-brand.py`)**：重绘深海蓝-电光天青渐变俯冲图标与 **`LDive`** 徽章，覆盖明暗双主题 SVG/PNG Wordmark、悬浮条图标以及内嵌至 `landdive.exe` 的 7 分辨率 Windows `.ico` 图标（16px–256px）。
- **演示动画与文档同步升级**：重新生成内嵌 `LDive` 徽章的 3 组高清 GIF 演示动画，更新全套中文技术文档与 GitHub 仓库 `JonePoon/landdive`。

## v0.8.0 (2026-12-17) — Windows 多 LLM 深度改造版

### 核心新增
- **内置纯 Rust 多模态多 LLM 视觉 Agent 引擎 (`src/llm/`)**：
  - 原生支持 **OpenAI 兼容**（`/v1/chat/completions`）、**Anthropic Claude**（`/v1/messages`）与 **Google Gemini**（`:generateContent` Header 鉴权）三套协议，保留可选 **OpenAI Skydive** WebRTC 链路。
  - 内置 **12 个一键厂商预设**：OpenAI、DeepSeek、阿里通义千问 (DashScope)、智谱 GLM、硅基流动 (SiliconFlow)、OpenRouter、Anthropic Claude、Google Gemini、Ollama 本地、LM Studio 本地、自定义 OpenAI 兼容、OpenAI Skydive。
  - 强容错 JSON 解析器（自动剥离 `<think>` 推理标签、Markdown 代码块与常见动作别名）及图像等比缩放与坐标精确反算。
  - 三种安全运行模式：**`Drive`（自动操控）**、**`Guide`（仅标注指导）**、**`Dry-run`（演练预览）** 与 Windows 高危操作自动拦截弹窗确认机制。
  - 原生 Windows WASAPI (`cpal`) 16kHz 录音与 OpenAI 兼容 Whisper `/v1/audio/transcriptions` 语音转文字（STT）。
  - 全链路 API Key 脱敏（日志、报错、`--probe`、UI 均自动替换为 `[REDACTED]`）。

### 微软 Windows 原生深度适配 (`src/backend/`, `src/readback.rs`)
- 新增 **Win32 `IUIAutomation` 前台控件树感知 (`src/backend/win_uia.rs`)**：自动回避自身窗口、严格屏蔽 `IsPassword` 密码框及其整棵子树、1500ms 超时保护。
- 新增 **Win32 `ShellExecuteW` 安全打开应用/目录/链接 (`src/backend/win_open.rs`)**：支持中英文常见微软应用与用户目录别名，默认拦截危险 URI 协议与高危脚本扩展名。
- 新增 **全局 `WH_KEYBOARD_LL` 双按 `Esc` 急停 (`src/backend/win_hooks.rs`)**：任意前台窗口 750ms 内连按两次真实 `Esc` 立即停止任务并释放所有修饰键。
- 升级 Windows 中文与 Emoji 输入（`SendInput` + `KEYEVENTF_UNICODE` 代理对原子发送 + 3ms 节流）及完整 Windows 命名快捷键映射。
- 修复 Windows SAPI 本地语音播报（`--speak-labels`）在中文系统下 PowerShell GBK 代码页乱码与窗口闪烁问题。

### 悬浮控制条、配置与构建 (`src/bar.rs`, `src/config.rs`, `src/options.rs`, `Cargo.toml`)
- 悬浮条新增首个设置标签页 **`Model / LLM`**（一键预设、密钥掩码与显隐切换、控制模式、UIA/确认开关、STT 配置与异步 **Test Connection** 连通测试）。
- 彻底解除 ChatGPT 登录阻塞；展开条新增模型徽章、模式快切芯片与 Windows `Voice` 录音转写按钮；Windows 下隐藏 Linux 专属 Hyprland/Portal 选项。
- 增强 `--probe` / `--doctor` 展示 `LLM Backend` 与 Windows UIA 状态。
- 将 `openh264` / `opus` / `webrtc` 移入可选 `skydive-rtc` feature，使 `freefall.exe` 主程序在 Windows MSVC 上零 NASM / CMake 依赖即可直接编译。
- 新增全套中文文档与 3 组可复现高清演示动画 GIF (`scripts/generate-demos.py`)。
