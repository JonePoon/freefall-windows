# 系统架构与模块设计

本文档说明 `freefall-windows`（v0.8.0）在保留原有 Windows 原生图形/输入能力的基础上，如何以零侵入、无 Python 依赖的方式引入多 LLM 视觉闭环引擎与微软 Windows 深度特性。

---

## 1. 总体架构与核心抽象

原版 `colonelpanic8/freefall` 将桌面执行器（`Backend`）、透明画布渲染器（`Renderer`）、悬浮控制条 UI（`bar.rs`）与远程传输层解耦为一套干净的 `Session <-> Peer` 消息通道：

- `Peer::incoming`：接收远端事件（`session.created`、`computer.commands`、`annotations.clear`、`computer.label.updated`、`session.closed`）。
- `Peer::outgoing`：发送本地视频帧（`Packet::Frame(VideoFrame, Delivery)`）与回执/输入事件（`input.text.append`、`computer.command.results`）。

本次改造直接复用这套 `Session <-> Peer` 通道，在不破坏原有 Skydive WebRTC 链路的前提下，实现了一套纯 Rust 多模态 Agent 引擎 `src/llm/`：

```mermaid
sequenceDiagram
    participant UI as 悬浮条 / CLI / STT
    participant S as Session (src/session.rs)
    participant A as Multi-LLM Agent (src/llm/agent.rs)
    participant W as Win32 Capture & UIA
    participant L as LlmClient (OpenAI / Claude / Gemini)
    participant B as Windows Backend & Ink Overlay

    UI->>S: 输入文本指令 (input.text.append)
    S->>A: Packet::Json(dc_send)
    loop 多步视觉闭环 (1..=max_steps)
        A->>W: 捕获实时 JPEG + 前台 UIA 控件树 (跳过密码框)
        W-->>A: 缩放后图像 (scale_x, scale_y) + 控件坐标表
        A->>L: chat_vision(system_prompt, history + frame)
        L-->>A: 原始模型响应 (支持剥离 <think> / 代码块)
        A->>A: parse_agent_turn + 坐标映射 + Safety 安全门控
        alt 命中高危规则 (Drive 模式)
            A->>S: 注入 computer.confirm
            S->>UI: 弹出 Allow / Deny 确认横幅
            UI-->>S: 用户确认结果
            S-->>A: computer.command.results
        end
        A->>S: 推送 computer.commands 批次
        S->>B: 执行键鼠 / ShellExecuteW / Win32 透明画布渲染
        B-->>S: 执行结果
        S-->>A: computer.command.results
    end
```

---

## 2. 目录与模块职责

```text
src/
├── llm/                      # 纯 Rust 多模态多 LLM Agent 引擎
│   ├── mod.rs                # 公共类型与模块导出
│   ├── config.rs             # LlmProviderKind, AgentMode, 12 厂商预设, 密钥解析与脱敏
│   ├── client.rs             # OpenAI 兼容 / Anthropic / Gemini 协议适配, 图像缩放, 连通测试
│   ├── prompt.rs             # Windows 系统提示词, 容错 JSON 解析器, 动作到 Freefall 协议翻译
│   ├── safety.rs             # Drive/Guide/Dry-run 策略, 高危键/命令/敏感词拦截, 预览渲染
│   ├── agent.rs              # 复用 Session/Peer 的多步视觉闭环 (run / run_controlled)
│   └── stt.rs                # Windows WASAPI (cpal) 16kHz WAV 录音 + Whisper 兼容转写
├── backend/
│   ├── mod.rs                # 统一 Backend 抽象与 capture_origin() 虚拟桌面坐标原点
│   ├── windows.rs            # SendInput 虚拟桌面绝对移动 + KEYEVENTF_UNICODE 中文输入 + 快捷键
│   ├── win_capture.rs        # Windows DXGI / GDI 多屏捕获（含光标合成）
│   ├── win_uia.rs            # Win32 IUIAutomation 前台窗口控件树采集与密码框子树隔离
│   ├── win_open.rs           # ShellExecuteW 安全启动（中英文应用/目录别名 + 黑名单校验）
│   ├── win_hooks.rs          # WH_KEYBOARD_LL 全局低级键盘钩子（750ms 双按 Esc 急停）
│   └── keys.rs               # Windows 键名/修饰键完整别名映射
├── overlay.rs                # Win32 WS_EX_LAYERED | WS_EX_TRANSPARENT 点击穿透透明画布
├── ink.rs & fonts.rs         # tiny-skia + cosmic-text 纯 Rust 墨水渲染与系统 CJK 字体发现
├── readback.rs               # Windows SAPI 本地语音播报（UTF-8 管道 + 无黑框隐藏进程）
├── bar.rs                    # eframe/egui 原生透明悬浮条、Model/LLM 设置页与语音输入
├── config.rs & options.rs    # TOML/JSON 持久化配置与 CLI 参数合并校验
├── native.rs & main.rs       # 自动按 uses_custom_llm() 路由至多 LLM 引擎或 Skydive WebRTC
└── protocol.rs               # --probe / --doctor 诊断报告（脱敏展示 LLM Backend 与 Windows 环境）
```

---

## 3. 关键工程设计细节

### 3.1 帧新鲜度与零阻塞 Pump (`src/llm/agent.rs`)

`Session::run` 内部要求通过 `Delivery::transmit` 确认捕获帧已被消费，否则 `Freshness` 检查会拦截后续命令执行。多 LLM 引擎通过独立的 `outgoing` pump 协程持续处理 `Packet::Frame` 确认与 `Packet::Json` 分发，确保即使在 LLM HTTP 请求耗时数秒期间，本地悬浮条控制、确认弹窗和急停信号仍保持毫秒级响应。

### 3.2 图像缩放与坐标反算 (`src/llm/client.rs` & `src/llm/prompt.rs`)

为降低多模态 Token 消耗并加速推理，捕获的物理屏幕 JPEG 在发送前若宽度超过 `max_image_width`（默认 `1280`），会按比例缩小并记录 `(scale_x, scale_y)`；同时 UIA 控件坐标也对齐到同一发送坐标系。收到模型输出的动作坐标后，翻译器按比例乘回真实物理屏幕坐标并裁剪至 `[0, width-1] × [0, height-1]`。

### 3.3 隐私隔离与密钥脱敏

- **密码框隔离 (`src/backend/win_uia.rs`)**：UIA 树遍历时提前缓存 `UIA_IsPasswordPropertyId`。只要某节点 `IsPassword == true` 或属性读取失败（Fail-Closed），立即剪枝跳过该节点及其整棵子树，不读取任何 Value。
- **全链路密钥脱敏 (`src/llm/config.rs`)**：`redact_secret` 同时匹配显式配置的 API Key 与常见密钥前缀模式（`Bearer ...`、`sk-...`、`AIza...`），应用于 HTTP 错误、日志、`--probe` 输出与 UI 状态提示。

### 3.4 零原生依赖裁剪 (`Cargo.toml`)

原版为支持 WebRTC 强依赖 `openh264`、`opus` 与 `webrtc`（在 Windows 上编译需安装 NASM 与 CMake）。本仓库将其拆入可选 feature `skydive-rtc`（默认关闭），使 `freefall.exe` 主程序仅依赖纯 Rust crate 与微软官方 `windows = "0.62"` / `windows-sys = "0.61"`，开箱编译零障碍；同时仍支持通过同目录预编译的 `freefall-rtc.exe` 按需切回原 Skydive 模式。
