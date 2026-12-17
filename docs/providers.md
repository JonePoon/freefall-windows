# 多大模型（LLM）与语音转文字（STT）接入指南

Landdive (`LDive`) 原生支持三套主流多模态 HTTP 协议（**OpenAI 兼容**、**Anthropic 原生**、**Google Gemini 原生**）以及本地离线推理服务，无需安装任何厂商 SDK，也不需要 ChatGPT 账号。

> [!IMPORTANT]
> 请务必选择**具备视觉理解能力（Vision / Multimodal）**的模型，因为 Landdive 每一步都会将当前桌面截图（JPEG）与 UIA 控件表一起发送给模型。

---

## 1. 推荐配置速查

### 国内直连大模型（推荐）

#### 阿里通义千问（DashScope）
```powershell
$env:DASHSCOPE_API_KEY = "sk-你的DashScope密钥"
.\landdive.exe --llm-preset qwen --bar
# 推荐模型：qwen-vl-max、qwen2.5-vl-72b-instruct、qwen-vl-plus
```

#### 智谱 GLM
```powershell
$env:ZHIPU_API_KEY = "你的智谱密钥"
.\landdive.exe --llm-preset glm --bar
# 推荐模型：glm-4v-plus、glm-4.1v-thinking-flash
```

#### 硅基流动（SiliconFlow）
```powershell
$env:SILICONFLOW_API_KEY = "sk-你的SiliconFlow密钥"
.\landdive.exe --llm-preset siliconflow --bar
# 推荐模型：Qwen/Qwen2.5-VL-72B-Instruct、Pro/Qwen/Qwen2.5-VL-7B-Instruct
```

#### DeepSeek / 自定义兼容中转
```powershell
$env:DEEPSEEK_API_KEY = "sk-你的密钥"
.\landdive.exe --llm-preset deepseek --llm-model <支持视觉的模型名> --bar
```
> 注意：部分纯文本 DeepSeek 端点不支持 `image_url`，若接口报不支持图片，可改用支持多模态的兼容模型或通过 OpenRouter / 硅基流动接入视觉模型。

---

### 国际主流大模型

#### OpenAI
```powershell
$env:OPENAI_API_KEY = "sk-xxxx"
.\landdive.exe --llm-preset openai --llm-model gpt-4o --bar
```

#### Anthropic Claude（原生 `/v1/messages`）
```powershell
$env:ANTHROPIC_API_KEY = "sk-ant-xxxx"
.\landdive.exe --llm-preset anthropic --llm-model claude-sonnet-4-20250514 --bar
```

#### Google Gemini（原生 `:generateContent`，Header 鉴权）
```powershell
$env:GEMINI_API_KEY = "AIzaSyxxxx"
.\landdive.exe --llm-preset gemini --llm-model gemini-2.5-flash --bar
```

#### OpenRouter（一个 Key 调用所有顶级视觉模型）
```powershell
$env:OPENROUTER_API_KEY = "sk-or-xxxx"
.\landdive.exe --llm-preset openrouter --llm-model anthropic/claude-sonnet-4 --bar
# 也可切换为：google/gemini-2.5-pro、openai/gpt-4o、qwen/qwen2.5-vl-72b-instruct
```

---

### 本地私有部署（零费用 · 零隐私外泄 · 免 API Key）

#### Ollama（推荐 `qwen2.5vl`）
1. 安装并启动 Ollama，拉取视觉模型：
   ```powershell
   ollama pull qwen2.5vl:7b
   ```
2. 启动 Landdive：
   ```powershell
   .\landdive.exe --llm-preset ollama --llm-model qwen2.5vl:7b --bar
   ```

#### LM Studio
1. 在 LM Studio 加载多模态模型（如 `qwen2.5-vl-7b-instruct`）并启动 Local Server（默认端口 `1234`）。
2. 启动 Landdive：
   ```powershell
   .\landdive.exe --llm-preset lmstudio --bar
   ```

#### vLLM / OneAPI / NewAPI / 私有网关
```powershell
.\landdive.exe --provider openai-compatible `
  --llm-base-url "https://your-gateway.example.com/v1" `
  --llm-model "gpt-4o" `
  --llm-api-key-env "MY_GATEWAY_KEY" `
  --bar
```

---

## 2. API Key 解析优先级

`LlmConfig::resolve_api_key()` 按以下顺序查找密钥：

1. 命令行 `--llm-api-key` 或 `config.toml` 中的 `llm.api_key`（如非空）；
2. `llm.api_key_env` 指定的环境变量名（如 `DASHSCOPE_API_KEY`）；
3. 通用兜底环境变量 `LANDDIVE_LLM_API_KEY`；
4. 当前 Provider / Preset 的默认标准环境变量（`OPENAI_API_KEY` / `ANTHROPIC_API_KEY` / `GEMINI_API_KEY` 等）。

> 若 `base_url` 指向 `127.0.0.1`、`localhost` 或 `::1`，则允许无 API Key 直接请求。

---

## 3. 语音转文字（WASAPI + STT）配置

绝大多数文本/视觉多模态接口不直接接收原始音频流。Landdive Windows 内置了原生 **WASAPI (`cpal`) 16kHz 单声道录音器**，可在悬浮条点击 **Voice** 录音并自动提交至任意 OpenAI 兼容的 `/v1/audio/transcriptions` 转写服务：

```toml
[stt]
enabled = true
# 支持 OpenAI、Groq、硅基流动 (FunAudioLLM/SenseVoiceSmall) 或本地 whisper.cpp server
base_url = "https://api.siliconflow.cn/v1"
model = "FunAudioLLM/SenseVoiceSmall"
api_key = ""
api_key_env = "SILICONFLOW_API_KEY"
language = "zh"
```

使用本地 `whisper.cpp` 离线语音转写示例：
```powershell
.\whisper-server.exe --host 127.0.0.1 --port 8178 --inference-path /v1/audio/transcriptions -l auto -m ggml-base.bin
.\landdive.exe --bar --stt-base-url "http://127.0.0.1:8178/v1" --stt-model "whisper-1" --stt-language "zh"
```

---

## 4. 常见问题排查

| 现象 | 排查方式 |
|---|---|
| 提示 `API Key missing` | 运行 `.\landdive.exe --probe` 查看 `api_key_source`，在 **Settings → Model / LLM** 填写 Key 或确认当前终端环境变量已生效。 |
| 报错 `400 Bad Request` 且含 `image_url` | 当前所选模型不支持视觉输入，请切换至支持多模态的模型（如 `qwen-vl-max`、`gpt-4o`、`claude-sonnet-4-20250514`、`gemini-2.5-flash`、`qwen2.5vl:7b`）。 |
| 请求本地 Ollama / LM Studio 被系统代理拦截 | 启动前设置 `$env:NO_PROXY = "127.0.0.1,localhost"`。 |
| 响应较慢或超 Token 限制 | 在 **Settings → Model / LLM** 调低 `Max image width`（如 `1024`）或关闭非必要时的 `Windows UIA`。 |
