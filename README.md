<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="src/brand/wordmark-dark.svg">
  <img src="src/brand/wordmark.svg" width="320" alt="LDive — Landdive">
</picture>

### Landdive (`LDive`) — Windows 原生多 LLM 视觉桌面 Agent 与点击穿透透明标注客户端

**彻底摆脱 GPT / OpenAI Skydive 独占 · 单一 Rust 原生 EXE · 深度适配微软 Windows 10 / 11**

[![Release](https://img.shields.io/github/v/release/JonePoon/landdive?color=0EA5E9&style=flat-square)](https://github.com/JonePoon/landdive/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6?style=flat-square&logo=windows)](https://github.com/JonePoon/landdive/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-Edition%202024-F97316?style=flat-square&logo=rust)](Cargo.toml)
[![Multi-LLM](https://img.shields.io/badge/Models-OpenAI%20%7C%20Claude%20%7C%20Gemini%20%7C%20DeepSeek%20%7C%20Qwen%20%7C%20Ollama-10B981?style=flat-square)](docs/providers.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-3B82F6?style=flat-square)](LICENSE)

[**下载最新 Windows 版**](https://github.com/JonePoon/landdive/releases/latest) · [**大模型接入指南**](docs/providers.md) · [**Windows 适配与安全指南**](docs/windows-guide.md) · [**系统架构设计**](docs/architecture.md) · [**变更日志**](CHANGELOG.md)

</div>

<br>

<div align="center">
  <img src="docs/assets/demo-hero-windows.gif" width="880" alt="Landdive (LDive) Windows 多 LLM 端到端演示：DXGI 截屏 + Win32 UIA 控件感知 + Unicode 中文输入 + 点击穿透透明画布标注">
  <br>
  <sub><strong>实时视觉闭环演示</strong>：任意多模态大模型观看 Windows 桌面 + Win32 UI Automation 控件树 → 稳定写入中文 → 在点击穿透透明画布上实时画框、画箭头与文字卡片。</sub>
</div>

---

## 为什么做这个 Windows 改造版？

社区里有两个同名的 Freefall 项目，但各有局限：

| 特性对比 | 原版 `colonelpanic8/freefall` | `walidboulanouar/freefall` | **本项目 `Landdive (LDive)` (v0.9.1)** |
|---|---|---|---|
| **支持的大模型** | 仅限 OpenAI Skydive（需 ChatGPT 账号） | 多模型（OpenAI / Claude / Gemini / Ollama 等） | **全模型原生支持（12 个一键预设 + 任意兼容接口）+ 可选 Skydive** |
| **Windows GUI 悬浮条** | 原生 Rust 透明悬浮条 | 仅 macOS 有 Swift App，Windows 为无头 CLI 预览 | **原生 Rust 透明悬浮条 + 内置 Model/LLM 设置页 + 托盘** |
| **Windows 点击穿透画布** | Win32 `WS_EX_LAYERED \| WS_EX_TRANSPARENT` | Windows 暂不支持屏幕画笔 | **完整保留并适配任意多模态大模型画框 / 画圈 / 箭头 / 中文卡片** |
| **Windows UIA 控件感知** | 无 | 有（未实机验收） | **原生 `IUIAutomation` 前台控件提取 + 严格密码框屏蔽 + 实机验证** |
| **运行依赖** | 单 EXE（需伴生 `freefall-rtc.exe`） | 需捆绑 Python 运行时 + 本地 WebSocket Brain | **单一纯 Rust `landdive.exe`，零 Python 依赖，双击即用** |
| **安全模式与急停** | 基础确认弹窗 | Drive / Guide / Dry-run + 风险拦截 | **三模式快切 + 高危操作拦截确认 + 全局 `WH_KEYBOARD_LL` 双按 `Esc` 急停** |

---

## 交互演示

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/assets/demo-providers-ui.gif" alt="Freefall Windows 设置面板一键切换多大模型厂商预设并测试连通性">
      <br>
      <sub><strong>12 大厂商预设一键切换 &amp; 实时连通测试</strong> — 悬浮条内置 <code>Model / LLM</code> 设置页，自动保存至 <code>%APPDATA%\landdive\config.toml</code>，彻底摆脱 ChatGPT 登录限制。</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/assets/demo-modes-safety.gif" alt="Guide、Dry-run、Drive 三种安全控制模式与全局双 Esc 急停演示">
      <br>
      <sub><strong>三种运行模式 &amp; 双重安全防护</strong> — <code>Guide</code> 硬拦截所有点击输入，<code>Dry-run</code> 仅画橙色预览，<code>Drive</code> 自动拦截删除/支付等高危指令并支持任意窗口双按 <code>Esc</code> 急停。</sub>
    </td>
  </tr>
</table>

---

## 四级分拆提准架构（小模型也能 95%+ 精准操控）

普通多模态模型操作桌面失败，大多是因为把“拆解步骤 + 猜像素坐标 + 记快捷键”全压在一次推理里。Landdive v0.9.0 采用**四级分拆协同**：

1. **Level 1 · 零模型瞬间命令（1ms / 0 费用）**：对“打开记事本/设置/下载”“向下滚”“复制/粘贴/保存/切窗口/截图”“清空画布”等高频单一指令本地 1ms 直达，不发截图、不花 Token；复合多步骤指令自动交回大模型。
2. **Level 2 · Win32 UIA `#N` 控件编号直点（0ms 定位）**：前台 UIA 控件树自动编号，模型直接返回 `click_element(#3)` / `type_element(#5, "文本")` 命中精确物理像素中心，无需硬猜坐标，且严格跳过密码框及其子树。
3. **Level 3 · Planner + Grounder 双模型分拆（可选）**：强推理主模型（DeepSeek / Claude / Qwen-Max 等）专注规划并输出 `point("右上角设置齿轮")`，由本地 UIA 匹配或轻量视觉定位器（如本地 Ollama `qwen2.5vl:7b`）专精找坐标点击。
4. **Level 4 · 免费双向语音闭环**：内置 **Windows 原生离线免费语音识别（STT → LLM）** 与 5 组一键语音预设（含免费本地 `whisper.cpp`、硅基流动 `SenseVoice`、Groq `Whisper`），配合免费 **Windows SAPI 中文语音播报（支持一键试听）**。

```mermaid
flowchart LR
    U[用户指令<br/>全中文悬浮条 / CLI / 免费语音 STT] --> INST{Level 1: 瞬间命令?<br/>src/llm/instant.rs}
    INST -->|高频直达 1ms / 0 Token| G{安全门控 & 模式策略<br/>src/llm/safety.rs}
    INST -->|复杂视觉任务| A[Multi-LLM Planner 闭环<br/>src/llm/agent.rs]
    C[DXGI / GDI 物理帧捕获<br/>Per-Monitor DPI v2] --> A
    UIA[Win32 UI Automation<br/>#N 控件树 · 屏蔽密码框] --> A
    A --> P{多协议视觉模型<br/>OpenAI兼容 / Claude / Gemini}
    P -->|click_element #N| UIARES[Level 2: UIA 物理中心直点]
    P -->|point 目标描述| GRD[Level 3: UIA匹配 / Grounder定位小模型]
    P -->|常规像素/画笔| R[容错解析 & 坐标缩放]
    UIARES & GRD & R --> G
    G -->|Guide / Dry-run| INK[Win32 点击穿透透明画布<br/>+ 免费 SAPI 中文语音播报]
    G -->|Drive 高危| CFM[人工确认横幅<br/>Alt+A 允许 / Alt+D 拒绝]
    CFM -->|允许| EXEC[Win32 执行器<br/>SendInput Unicode / ShellExecuteW]
    G -->|Drive 常规| EXEC
    ESC[WH_KEYBOARD_LL 全局钩子<br/>任意窗口连按两次 Esc] -.->|立即中止并释放按键| A
```

更多底层设计细节请参阅 [docs/architecture.md](docs/architecture.md)。

---

## 支持的大模型厂商与一键预设

在悬浮条 **Settings → Model / LLM** 中点击预设按钮，或命令行传入 `--llm-preset <ID>` 即可一键切换：

| 预设 ID | 厂商名称 | 协议类型 | 默认 Base URL | 默认视觉模型 | 默认环境变量 | 密钥要求 |
|---|---|---|---|---|---|---|
| `openai` | OpenAI | OpenAI 兼容 | `https://api.openai.com/v1` | `gpt-4o` | `OPENAI_API_KEY` | 需要 |
| `deepseek` | DeepSeek | OpenAI 兼容 | `https://api.deepseek.com/v1` | `deepseek-chat` | `DEEPSEEK_API_KEY` | 需要 |
| `qwen` | 阿里通义千问 (DashScope) | OpenAI 兼容 | `https://dashscope.aliyuncs.com/compatible-mode/v1` | `qwen-vl-max` | `DASHSCOPE_API_KEY` | 需要 |
| `glm` | 智谱 GLM | OpenAI 兼容 | `https://open.bigmodel.cn/api/paas/v4` | `glm-4v-plus` | `ZHIPU_API_KEY` | 需要 |
| `siliconflow` | 硅基流动 (SiliconFlow) | OpenAI 兼容 | `https://api.siliconflow.cn/v1` | `Qwen/Qwen2.5-VL-72B-Instruct` | `SILICONFLOW_API_KEY` | 需要 |
| `openrouter` | OpenRouter | OpenAI 兼容 | `https://openrouter.ai/api/v1` | `anthropic/claude-sonnet-4` | `OPENROUTER_API_KEY` | 需要 |
| `anthropic` | Anthropic Claude | Anthropic 原生 | `https://api.anthropic.com` | `claude-sonnet-4-20250514` | `ANTHROPIC_API_KEY` | 需要 |
| `gemini` | Google Gemini | Gemini 原生 | `https://generativelanguage.googleapis.com` | `gemini-2.5-flash` | `GEMINI_API_KEY` | 需要 |
| `ollama` | Ollama (本地离线) | OpenAI 兼容 | `http://127.0.0.1:11434/v1` | `qwen2.5vl:7b` | *(无)* | **免 Key** |
| `lmstudio` | LM Studio (本地离线) | OpenAI 兼容 | `http://127.0.0.1:1234/v1` | `qwen2.5-vl-7b-instruct` | *(无)* | **免 Key** |
| `custom` | 自定义 OpenAI 兼容 / OneAPI | OpenAI 兼容 | `http://127.0.0.1:8000/v1` | `gpt-4o-mini` | `LANDDIVE_LLM_API_KEY` | 视地址而定 |
| `skydive` | OpenAI Skydive (原 WebRTC) | Skydive | *(WebRTC)* | *(Skydive)* | *(ChatGPT OAuth)* | ChatGPT 登录 |

> [!TIP]
> 凡是指向本机回环地址（`127.0.0.1`、`localhost`、`::1`）的接口均自动放行免 API Key 检查；所有日志、错误提示与 `--probe` 输出都会自动将 API Key、`Bearer ...`、`sk-...`、`AIza...` 脱敏为 `[REDACTED]`。详细配置请参阅 [docs/providers.md](docs/providers.md)。

---

## 快速开始

### 1. 下载即用（推荐）

从 [**GitHub Releases**](https://github.com/JonePoon/landdive/releases/latest) 下载 `landdive-v0.9.1-windows-x86_64.zip`，解压后直接**双击 `landdive.exe`** 启动桌面透明悬浮条（无黑框控制台，无需安装 Python 或 VC++ 运行库）：

1. 展开全中文悬浮条（未配置密钥时顶部自动展示 3 步新手引导），进入 **设置 → 模型与大脑**。
2. 点选任意厂商预设（例如 **通义千问**、**DeepSeek**、**Claude**、**Gemini** 或本地 **Ollama**）。
3. 按 `Ctrl+V` 或点击输入框旁 **「粘贴」** 填入 API Key（本地 Ollama / LM Studio 免密），点击 **测试连接** 确认绿灯连通。
4. 在输入框输入指令（如 `打开记事本写一段会议纪要，并圈出保存按钮`）回车即可；或点击 **语音** 使用免费 Windows 原生离线语音识别（可在 **设置 → 语音与播报** 切换 5 组 STT 预设并试听免费中文语音播报）。

### 2. 离线体验透明穿透画布（无需任何 API Key）

```powershell
.\landdive.exe --mode windows --demo
```

### 3. 命令行与自动化调用

```powershell
# 使用通义千问视觉模型直接执行 Windows 桌面任务
$env:DASHSCOPE_API_KEY = "sk-xxxx"
.\landdive.exe --llm-preset qwen --prompt "打开计算器并计算 128 * 36"

# 使用本地 Ollama（完全离线、无需 Key）进入 Guide 模式：仅在屏幕画箭头标注，禁止点击
.\landdive.exe --provider ollama --llm-model qwen2.5vl:7b --agent-mode guide --prompt "圈出当前窗口里的设置入口"

# 使用 Anthropic Claude 进入 Dry-run 演练模式：以橙色圆圈预览将要点击的位置
$env:ANTHROPIC_API_KEY = "sk-ant-xxxx"
.\landdive.exe --llm-preset anthropic --agent-mode dry-run --prompt "帮我清理浏览器缓存"

# 交互式多轮终端（支持 /overlay off|on、/clear、/quit）
.\landdive.exe --llm-preset openrouter --interactive --timeout 300

# 环境与大模型配置诊断（自动脱敏密钥）
.\landdive.exe --probe
```

---

## Windows 专属原生适配亮点

- **多屏物理像素捕获与高 DPI 适配**：进程启动自动声明 `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`，支持单屏、指定屏与 `--monitors all` 负坐标混合缩放多屏拼接。
- **Win32 点击穿透透明画布**：采用 `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST` + 纯 Rust `tiny-skia` & `cosmic-text`，自动发现系统微软雅黑等中文字体，画笔悬浮于任意窗口上方且不阻挡鼠标点击。
- **微软 `IUIAutomation` 前台控件感知**：每轮自动提取前台窗口可见交互控件及精确像素中心点，大幅提升非 GUI 专精大模型的点击命中率；遇到 `IsPassword = true` 密码框直接跳过整棵子树，绝不读取密文。
- **Win32 `SendInput` Unicode 中文稳定输入**：逐 UTF-16 code unit（成对处理 Emoji 代理对）发送并温和节流，解决 Windows 11 新版记事本、微信、Electron 应用与浏览器吞字/乱码问题。
- **`ShellExecuteW` 中英文应用直达（`computer.open`）**：原生识别“记事本”“计算器”“画图”“设置”“资源管理器”“终端”“桌面”“下载”等中英文别名及 `https://` 链接，内置协议与脚本后缀黑名单（拦截 `.bat`/`.ps1`/`.vbs`/`.msi` 等）。
- **全局 `WH_KEYBOARD_LL` 双按 `Esc` 急停**：独立线程监听真实键盘事件，任意窗口下 750ms 内连按两次 `Esc` 立即停止 Agent 循环、释放全部按住的修饰键并清空画布。
- **Windows SAPI 中文语音播报修复**：启用 `--speak-labels` 时强制 UTF-8 管道编码与隐藏窗口运行，彻底消除中文乱码与 PowerShell 闪框。
- **WASAPI 录音 + Whisper 兼容 STT**：悬浮条一键录音转文字，让纯视觉文本模型也能语音控制桌面。

详细 Windows 权限、UAC 提权注意事项与别名表请参阅 [docs/windows-guide.md](docs/windows-guide.md)。

---

## 配置文件与常用参数

所有在悬浮条所做的修改均原子保存至 `%APPDATA%\landdive\config.toml`（CLI 参数仅覆盖单次运行）：

```toml
bar_theme = "dark"
monitors = "primary"
overlay = true
close_to_tray = false

[llm]
provider = "openai-compatible"
preset = "qwen"
base_url = "https://dashscope.aliyuncs.com/compatible-mode/v1"
model = "qwen-vl-max"
api_key = ""
api_key_env = "DASHSCOPE_API_KEY"
agent_mode = "drive"        # drive | guide | dry-run
uia_enabled = true          # 启用 Win32 UI Automation 控件感知与 #N 编号直点
instant_commands = true     # 启用 1ms 零模型瞬间命令直达
max_steps = 20              # 单次任务最大循环步数 (1..=200)
step_delay_ms = 450         # 执行后等待 UI 刷新毫秒数
temperature = 0.1
max_image_width = 1280      # 截图发给 LLM 前的最大等比缩放宽度
confirm_dangerous = true    # 高危操作弹出 Allow/Deny 确认横幅
system_prompt = ""

[llm.grounder]
enabled = false             # 可选：启用双模型定位器（用轻量视觉模型专精找坐标）
provider = "openai-compatible"
preset = "ollama"
base_url = "http://127.0.0.1:11434/v1"
model = "qwen2.5vl:7b"
api_key = ""
api_key_env = ""

[stt]
enabled = true
backend = "windows-native"  # windows-native (免费离线) | openai-compatible
preset = "windows-native"   # windows-native | whisper-local | siliconflow | groq | openai
base_url = "https://api.openai.com/v1"
model = "whisper-1"
api_key = ""
api_key_env = "OPENAI_API_KEY"
language = "zh"
```

<details>
<summary><strong>展开查看完整 CLI 参数与快捷键速查</strong></summary>

| 参数 | 说明 |
|---|---|
| `--provider <PROVIDER>` | 协议或厂商别名：`openai-compatible`、`anthropic`、`gemini`、`skydive`、`deepseek`、`qwen`、`claude`、`ollama`、`openrouter` 等 |
| `--llm-preset <PRESET>` | 应用 12 个内置厂商预设之一 |
| `--llm-base-url <URL>` | 覆盖模型 API Base URL |
| `--llm-model <MODEL>` | 覆盖多模态模型名称 |
| `--llm-api-key <KEY>` | 临时指定 API Key（建议优先用环境变量） |
| `--llm-api-key-env <ENV>` | 指定 API Key 读取的环境变量名 |
| `--agent-mode <drive\|guide\|dry-run>` | 指定运行安全模式 |
| `--no-uia` | 关闭 Windows UI Automation 控件树感知与 `#N` 编号直点 |
| `--no-instant` | 关闭 1ms 零模型瞬间命令路由 |
| `--grounder-base-url` / `--grounder-model` / `--grounder-api-key` | 启用并覆盖双模型视觉定位器（Grounder）配置 |
| `--max-steps <N>` | 单次任务最大步数（`1..=200`） |
| `--no-confirm-dangerous` | 关闭高危操作弹窗确认（慎用） |
| `--stt-backend <windows-native\|openai-compatible>` / `--stt-preset <ID>` | 选择免费 Windows 原生离线 STT 或云端/本地 Whisper 预设 |
| `--stt-base-url` / `--stt-model` / `--stt-api-key` / `--stt-language` | 覆盖语音转文字（STT）接口配置 |
| `--bar` / `--prompt` / `--interactive` | 启动悬浮条 / 单次任务 / 终端多轮交互 |
| `--monitors <primary\|all\|INDEX\|NAME>` | 选择主屏、全部显示器或指定显示器 |
| `--probe` / `--doctor` | 环境与模型诊断报告（零密钥泄漏） |
| `--demo` | 离线点击穿透画布演示 |

**快捷键**：
- **`Esc` 连按两次**：全局紧急停止、释放全部按住按键、清空透明画布
- **确认横幅弹出时**：`Alt+A`（或非输入态 `Y`）允许，`Alt+D`（或非输入态 `N`）拒绝
- **悬浮条输入框 `Enter`**：自动连接并执行任务

</details>

---

## 从源码编译（Windows）

需要 **Rust 1.85+**（`edition = "2024"`、`x86_64-pc-windows-msvc`）与 **Visual Studio C++ Build Tools**。默认构建主程序 `landdive.exe` **无需 NASM / CMake / OpenH264 / Opus**：

```powershell
# 建议将编译目录指向短英文路径，规避 Windows 260 字符路径限制
$env:CARGO_TARGET_DIR = "$env:TEMP\freefall-target"

# 1. 编译 Release 版多 LLM 主程序
cargo build --release --bin landdive

# 2. 运行全部单元测试（312+ 项测试，含多协议与 Windows 适配单测）
$env:NO_PROXY = "127.0.0.1,localhost"
cargo test --lib
cargo test --bin landdive

# 3. 严格静态检查
cargo clippy --bin landdive -- -D warnings

# 4. 重新生成 README 演示动画 GIF（需 Python 3.11+ 与 Pillow）
python scripts\generate-demos.py
```

如需同时重新编译可选的 OpenAI Skydive WebRTC 辅助进程 `freefall-rtc.exe`，安装 CMake 与 NASM 并先运行 `scripts\prepare-deps.ps1`：

```powershell
cargo build --release --features skydive-rtc --bin landdive --bin landdive-rtc
```

---

## 致谢与许可证

本项目基于 MIT 许可证开源（见 [LICENSE](LICENSE)），并站在以下优秀开源项目的基础上完成面向 Windows 与多 LLM 的深度融合改造：

- 原生 Rust Windows 客户端、悬浮控制条、DXGI 捕获与 Win32 透明穿透画布底座源自 [`colonelpanic8/freefall`](https://github.com/colonelpanic8/freefall)（MIT）
- 多模型适配理念、Drive/Guide/Dry-run 分级安全模式与 Windows UI Automation 控件感知设计参考自 [`walidboulanouar/freefall`](https://github.com/walidboulanouar/freefall)（MIT）
