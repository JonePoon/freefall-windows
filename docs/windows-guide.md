# 微软 Windows 专属适配与安全指南

Landdive (`LDive`) 针对 Windows 10 / Windows 11 桌面环境进行了底层 Win32 API 级别的深度打磨，避免跨平台工具常见的 DPI 错位、中文吞字、黑框闪烁与权限失控问题。

---

## 1. 高 DPI 与多显示器坐标对齐

- **Per-Monitor DPI Awareness v2**：`src/main.rs` 在入口处即调用 `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`，确保 DXGI/GDI 截图、Win32 分层画布、`SendInput` 绝对鼠标坐标与 `IUIAutomation` 控件边界框完全统一在物理像素坐标系。
- **混合缩放与负坐标多屏**：通过 `--monitors all`（或 Settings 中选择 `all`）可拼接所有显示器，`virtual_desktop_absolute()` 按 `SM_*VIRTUALSCREEN` 桶中心公式映射到 `[0, 65535]`，精确点击副屏与左侧负坐标显示器。

---

## 2. Windows UI Automation（UIA）控件感知

开启 `uia_enabled = true`（默认开启）后，每轮视觉规划前会自动抓取当前前台窗口的可见控件树：

- **自身窗口回避**：自动跳过 Landdive 悬浮条自身进程窗口，顺延 Z 序定位用户正在操作的真实应用窗口。
- **严格密码保护**：只要控件 `IsPassword = true` 或读取状态不确定，直接跳过该节点及其全部子节点，绝不向任何大模型发送密码框内容。
- **可控预算**：独立 COM MTA 线程执行 + 1500ms 硬超时保护，最多采集 80 个高价值交互控件，提示词严格截断在 4000 字节内，保证推理低延迟。

---

## 3. 中文与 Emoji 输入优化

Windows 11 新版记事本（WinUI 3）、微信、Chrome 与 Electron 应用在突发键入 Unicode 时容易丢字或乱序。`src/backend/windows.rs` 在 Windows 平台采用：

- 原生 Win32 `SendInput` + `KEYEVENTF_UNICODE` 注入；
- 对 Emoji 等非 BMP 字符将 UTF-16 高低代理对（Surrogate Pair）成对提交；
- 字符间采用 3ms 温和节流，兼顾响应速度与稳定性；
- 自动拆分 `\n` / `\t` 为标准 `Enter` / `Tab` 物理按键。

---

## 4. `computer.open` 内置中英文别名与安全边界

大模型可直接发出 `{"type": "open", "target": "..."}` 快速拉起微软常用应用或目录，免去缓慢寻找开始菜单的步骤：

| 类别 | 支持的中英文别名示例 | 解析目标 |
|---|---|---|
| **系统工具** | `记事本`/`notepad`、`计算器`/`calc`、`画图`/`paint`、`任务管理器`/`taskmgr` | `notepad.exe`、`calc.exe`、`mspaint.exe`、`taskmgr.exe` |
| **系统界面** | `设置`/`系统设置`/`settings`、`资源管理器`/`文件管理器`/`explorer`、`终端`/`wt` | `ms-settings:`、`explorer.exe`、`wt.exe` |
| **浏览器与办公** | `edge`/`微软浏览器`、`chrome`、`firefox`、`vscode`/`code`、`word`、`excel` | 对应系统注册可执行程序 |
| **用户常用目录** | `桌面`/`desktop`、`文档`/`documents`、`下载`/`downloads`、`图片`/`pictures` | 自动解析为 `%USERPROFILE%\...` |
| **安全网址** | `https://...`、`http://...`、`mailto:...` | 调用系统默认浏览器/邮件客户端 |

**安全拦截**：`validate_target` 默认拒绝危险 URI 协议（`file://`、`javascript:`、`ms-msdt:`、`search-ms:` 等）以及直接执行脚本或安装包扩展名（`.bat`、`.cmd`、`.ps1`、`.vbs`、`.js`、`.hta`、`.scr`、`.msi`）。

---

## 5. 三种运行模式与双重安全制动

### 运行模式对比

- **`Drive`（自动操控）**：允许执行键鼠操作、打开应用与透明标注；命中高危规则时自动触发确认弹窗。
- **`Guide`（仅标注指导）**：底层强拦截全部键鼠操控与 `computer.open`，仅允许透明画布绘制方框、圆圈、箭头与中文卡片。适合教学演示、排查问题或处理敏感业务窗口。
- **`Dry-run`（演练预览）**：零真实键鼠输入，自动把模型计划的点击、输入动作绘制为橙色预览圆圈与编号步骤卡片。

### 高危操作自动拦截清单

当 `confirm_dangerous = true`（默认开启）时，以下动作强制插入 `computer.confirm` 人工审批：
- **高危组合键**：`Alt+F4`、`Shift+Delete`、`Ctrl+Alt+Delete`、`Win+R`、`Win+X` 等；
- **危险终端指令文本**：`rm -rf`、`del /`、`format `、`shutdown`、`reg delete`、`powershell -enc`、`diskpart`、`bcdedit`、`net user` 等；
- **敏感操作语义**：支付、付款、转账、删除、清空、格式化、发送邮件、提交订单等。

### 全局双按 `Esc` 急停与 UAC 提权注意事项

- 独立线程运行 Win32 `WH_KEYBOARD_LL` 低级钩子，永不吞掉正常按键，自动忽略注入按键（`LLKHF_INJECTED`）；任意窗口下 750ms 内连按两次 `Esc` 立即终止任务并释放全部修饰键。
- **Windows UIPI 限制说明**：当拥有**管理员权限（UAC 提权）**的窗口处于前台焦点时，Windows 出于安全隔离不会将键盘消息传递给普通权限进程的低级钩子，也不会允许普通进程向提权窗口注入键鼠事件。如需急停，请先点击任意普通窗口或直接关闭 Landdive。
