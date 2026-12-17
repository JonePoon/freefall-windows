//! Multi-LLM provider configuration, presets, API key resolution, and secret redaction.
use std::env;

use anyhow::{Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// Protocol family used to talk to the visual LLM backend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum LlmProviderKind {
    #[default]
    #[serde(rename = "openai-compatible", alias = "open-ai-compatible")]
    #[value(name = "openai-compatible", alias = "open-ai-compatible")]
    OpenAiCompatible,
    Anthropic,
    Gemini,
    Skydive,
}

impl LlmProviderKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAiCompatible => "OpenAI 兼容",
            Self::Anthropic => "Anthropic Claude",
            Self::Gemini => "Google Gemini",
            Self::Skydive => "OpenAI Skydive",
        }
    }

    /// Parse provider kind from canonical names or common vendor aliases.
    pub fn parse_loose(raw: &str) -> Option<Self> {
        let key = raw.trim().to_ascii_lowercase();
        match key.as_str() {
            "openai-compatible"
            | "openai_compatible"
            | "openai"
            | "oai"
            | "compatible"
            | "deepseek"
            | "qwen"
            | "dashscope"
            | "glm"
            | "zhipu"
            | "siliconflow"
            | "openrouter"
            | "ollama"
            | "lmstudio"
            | "lm-studio"
            | "vllm"
            | "local"
            | "custom" => Some(Self::OpenAiCompatible),
            "anthropic" | "claude" => Some(Self::Anthropic),
            "gemini" | "google" | "google-gemini" | "google_gemini" => Some(Self::Gemini),
            "skydive" | "webrtc" | "chatgpt" => Some(Self::Skydive),
            _ => None,
        }
    }
}

/// Execution policy for desktop actions returned by the LLM agent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum AgentMode {
    /// Execute pointer, keyboard, app-launch, and ink annotation commands.
    #[default]
    Drive,
    /// Block all input actions; allow screen ink annotations only.
    Guide,
    /// Convert input actions into orange screen preview annotations without acting.
    DryRun,
}

impl AgentMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Drive => "自动操控 (Drive)",
            Self::Guide => "仅标注指导 (Guide)",
            Self::DryRun => "演练预览 (Dry-run)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Drive => "Drive",
            Self::Guide => "Guide",
            Self::DryRun => "Dry-run",
        }
    }
}

/// Built-in preset template for an LLM provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: LlmProviderKind,
    pub base_url: &'static str,
    pub default_model: &'static str,
    pub api_key_env: &'static str,
    pub requires_key: bool,
}

pub const PROVIDER_PRESETS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "openai",
        label: "OpenAI",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "https://api.openai.com/v1",
        default_model: "gpt-4o",
        api_key_env: "OPENAI_API_KEY",
        requires_key: true,
    },
    ProviderPreset {
        id: "deepseek",
        label: "DeepSeek",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "https://api.deepseek.com/v1",
        default_model: "deepseek-chat",
        api_key_env: "DEEPSEEK_API_KEY",
        requires_key: true,
    },
    ProviderPreset {
        id: "qwen",
        label: "通义千问 (DashScope)",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        default_model: "qwen-vl-max",
        api_key_env: "DASHSCOPE_API_KEY",
        requires_key: true,
    },
    ProviderPreset {
        id: "glm",
        label: "智谱 GLM",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "https://open.bigmodel.cn/api/paas/v4",
        default_model: "glm-4v-plus",
        api_key_env: "ZHIPU_API_KEY",
        requires_key: true,
    },
    ProviderPreset {
        id: "siliconflow",
        label: "硅基流动 (SiliconFlow)",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "https://api.siliconflow.cn/v1",
        default_model: "Qwen/Qwen2.5-VL-72B-Instruct",
        api_key_env: "SILICONFLOW_API_KEY",
        requires_key: true,
    },
    ProviderPreset {
        id: "openrouter",
        label: "OpenRouter",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "https://openrouter.ai/api/v1",
        default_model: "anthropic/claude-sonnet-4",
        api_key_env: "OPENROUTER_API_KEY",
        requires_key: true,
    },
    ProviderPreset {
        id: "anthropic",
        label: "Anthropic Claude",
        kind: LlmProviderKind::Anthropic,
        base_url: "https://api.anthropic.com",
        default_model: "claude-sonnet-4-20250514",
        api_key_env: "ANTHROPIC_API_KEY",
        requires_key: true,
    },
    ProviderPreset {
        id: "gemini",
        label: "Google Gemini",
        kind: LlmProviderKind::Gemini,
        base_url: "https://generativelanguage.googleapis.com",
        default_model: "gemini-2.5-flash",
        api_key_env: "GEMINI_API_KEY",
        requires_key: true,
    },
    ProviderPreset {
        id: "ollama",
        label: "Ollama (本地)",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "http://127.0.0.1:11434/v1",
        default_model: "qwen2.5vl:7b",
        api_key_env: "",
        requires_key: false,
    },
    ProviderPreset {
        id: "lmstudio",
        label: "LM Studio (本地)",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "http://127.0.0.1:1234/v1",
        default_model: "qwen2.5-vl-7b-instruct",
        api_key_env: "",
        requires_key: false,
    },
    ProviderPreset {
        id: "custom",
        label: "自定义 OpenAI 兼容",
        kind: LlmProviderKind::OpenAiCompatible,
        base_url: "http://127.0.0.1:8000/v1",
        default_model: "gpt-4o-mini",
        api_key_env: "LANDDIVE_LLM_API_KEY",
        requires_key: false,
    },
    ProviderPreset {
        id: "skydive",
        label: "OpenAI Skydive (WebRTC)",
        kind: LlmProviderKind::Skydive,
        base_url: "",
        default_model: "",
        api_key_env: "",
        requires_key: false,
    },
];

/// Lookup a provider preset by canonical id (case-insensitive) or common alias.
pub fn find_preset(id: &str) -> Option<&'static ProviderPreset> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(preset) = PROVIDER_PRESETS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(trimmed))
    {
        return Some(preset);
    }
    let alias = match trimmed.to_ascii_lowercase().as_str() {
        "claude" => "anthropic",
        "google" | "google-gemini" => "gemini",
        "dashscope" | "tongyi" => "qwen",
        "zhipu" | "bigmodel" => "glm",
        "lm-studio" | "lm_studio" => "lmstudio",
        "webrtc" | "chatgpt" => "skydive",
        _ => return None,
    };
    PROVIDER_PRESETS.iter().find(|p| p.id == alias)
}

/// Check whether an HTTP(S) URL targets the local loopback interface.
pub(crate) fn is_loopback_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    let without_scheme = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .unwrap_or(trimmed);
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    // Strip optional userinfo (`user:pass@host`).
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, right)| right);
    let host = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split(']').next().unwrap_or_default()
    } else {
        host_port.split(':').next().unwrap_or_default()
    };
    let lower = host.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "127.0.0.1" | "localhost" | "::1" | "0.0.0.0"
    ) || lower.starts_with("127.")
}

fn validate_http_url(url: &str, field: &str) -> Result<()> {
    let trimmed = url.trim();
    ensure!(
        !trimmed.is_empty()
            && trimmed.len() <= 1024
            && !trimmed.chars().any(char::is_control)
            && (trimmed.starts_with("http://") || trimmed.starts_with("https://")),
        "{field} must be a valid http:// or https:// URL"
    );
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .unwrap_or_default();
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    ensure!(!host.is_empty(), "{field} is missing a host");
    Ok(())
}

fn validate_env_name(name: &str, field: &str) -> Result<()> {
    let trimmed = name.trim();
    ensure!(
        trimmed.len() <= 128
            && !trimmed
                .chars()
                .any(|c| c.is_control() || c.is_whitespace()),
        "{field} must be a valid environment variable name without whitespace"
    );
    Ok(())
}

/// Persistent and runtime configuration for the multi-LLM visual agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LlmConfig {
    pub provider: LlmProviderKind,
    pub preset: String,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub api_key_env: String,
    pub agent_mode: AgentMode,
    pub uia_enabled: bool,
    pub max_steps: u32,
    pub step_delay_ms: u64,
    pub temperature: f32,
    pub max_image_width: u32,
    pub confirm_dangerous: bool,
    pub system_prompt: String,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: LlmProviderKind::OpenAiCompatible,
            preset: "openai".to_owned(),
            base_url: "https://api.openai.com/v1".to_owned(),
            model: "gpt-4o".to_owned(),
            api_key: String::new(),
            api_key_env: "OPENAI_API_KEY".to_owned(),
            agent_mode: AgentMode::Drive,
            uia_enabled: true,
            max_steps: 20,
            step_delay_ms: 450,
            temperature: 0.1,
            max_image_width: 1280,
            confirm_dangerous: true,
            system_prompt: String::new(),
        }
    }
}

impl LlmConfig {
    pub fn is_skydive(&self) -> bool {
        self.provider == LlmProviderKind::Skydive
    }

    /// Whether this configuration requires a non-empty API key before connecting.
    pub fn requires_api_key(&self) -> bool {
        if self.is_skydive() {
            return false;
        }
        if is_loopback_url(&self.base_url) {
            return false;
        }
        true
    }

    /// Resolve API key from explicit config first, then from the configured environment variable.
    pub fn resolve_api_key(&self) -> Option<String> {
        self.resolve_api_key_with(|name| env::var(name).ok())
    }

    pub(crate) fn resolve_api_key_with<F>(&self, lookup: F) -> Option<String>
    where
        F: FnOnce(&str) -> Option<String>,
    {
        let direct = self.api_key.trim();
        if !direct.is_empty() {
            return Some(direct.to_owned());
        }
        let env_name = self.api_key_env.trim();
        if !env_name.is_empty()
            && let Some(val) = lookup(env_name)
        {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
        None
    }

    /// Return a human-readable, non-secret description of where the API key comes from.
    /// Never returns the actual secret value.
    pub fn api_key_source(&self) -> String {
        self.api_key_source_with(|name| env::var(name).ok())
    }

    pub(crate) fn api_key_source_with<F>(&self, lookup: F) -> String
    where
        F: FnOnce(&str) -> Option<String>,
    {
        if self.is_skydive() {
            return "none (local)".to_owned();
        }
        if !self.api_key.trim().is_empty() {
            return "config".to_owned();
        }
        let env_name = self.api_key_env.trim();
        if !env_name.is_empty()
            && lookup(env_name).is_some_and(|v| !v.trim().is_empty())
        {
            return format!("env:{env_name}");
        }
        if !self.requires_api_key() {
            return "none (local)".to_owned();
        }
        "missing".to_owned()
    }

    /// Return true when the provider has enough configuration to attempt a session.
    pub fn is_ready(&self) -> bool {
        self.is_ready_with(|name| env::var(name).ok())
    }

    pub(crate) fn is_ready_with<F>(&self, lookup: F) -> bool
    where
        F: FnOnce(&str) -> Option<String>,
    {
        if self.is_skydive() {
            return true;
        }
        !self.base_url.trim().is_empty()
            && !self.model.trim().is_empty()
            && (!self.requires_api_key() || self.resolve_api_key_with(lookup).is_some())
    }

    /// Short label suitable for status bars and model chips.
    pub fn display_label(&self) -> String {
        if self.is_skydive() {
            return "Skydive (WebRTC)".to_owned();
        }
        let vendor = find_preset(&self.preset)
            .filter(|p| p.kind == self.provider)
            .map(|p| p.label)
            .unwrap_or_else(|| self.provider.label());
        let model = self.model.trim();
        if model.is_empty() {
            vendor.to_owned()
        } else {
            format!("{vendor} · {model}")
        }
    }

    /// Populate provider kind, base URL, default model, and API key env from a preset.
    pub fn apply_preset(&mut self, preset_id: &str) {
        if let Some(preset) = find_preset(preset_id) {
            self.preset = preset.id.to_owned();
            self.provider = preset.kind;
            self.base_url = preset.base_url.to_owned();
            self.model = preset.default_model.to_owned();
            self.api_key_env = preset.api_key_env.to_owned();
        }
    }

    /// Switch the wire protocol while keeping `preset`, `base_url`, and `model` consistent.
    /// Prevents stale `"skydive"` or incompatible preset defaults from blocking validation.
    pub fn set_provider(&mut self, kind: LlmProviderKind) {
        if kind == LlmProviderKind::Skydive {
            self.apply_preset("skydive");
            return;
        }
        let was_skydive = self.is_skydive() || self.preset.eq_ignore_ascii_case("skydive");
        let preset_mismatch = find_preset(&self.preset).is_some_and(|p| p.kind != kind);
        self.provider = kind;
        if was_skydive || preset_mismatch || self.base_url.trim().is_empty() {
            let default_preset = match kind {
                LlmProviderKind::OpenAiCompatible => "openai",
                LlmProviderKind::Anthropic => "anthropic",
                LlmProviderKind::Gemini => "gemini",
                LlmProviderKind::Skydive => "skydive",
            };
            if let Some(preset) = find_preset(default_preset) {
                if was_skydive || self.base_url.trim().is_empty() {
                    self.base_url = preset.base_url.to_owned();
                    self.preset = preset.id.to_owned();
                } else {
                    self.preset = if kind == LlmProviderKind::OpenAiCompatible {
                        "custom".to_owned()
                    } else {
                        preset.id.to_owned()
                    };
                }
                if was_skydive || self.model.trim().is_empty() {
                    self.model = preset.default_model.to_owned();
                }
                if was_skydive || self.api_key_env.trim().is_empty() {
                    self.api_key_env = preset.api_key_env.to_owned();
                }
            }
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=200).contains(&self.max_steps),
            "LLM max_steps must be between 1 and 200"
        );
        ensure!(
            self.step_delay_ms <= 30_000,
            "LLM step_delay_ms must be at most 30000 ms"
        );
        ensure!(
            self.temperature.is_finite() && (0.0..=2.0).contains(&self.temperature),
            "LLM temperature must be between 0.0 and 2.0"
        );
        ensure!(
            (320..=4096).contains(&self.max_image_width),
            "LLM max_image_width must be between 320 and 4096 pixels"
        );
        ensure!(
            self.system_prompt.len() <= 32 * 1024 && !self.system_prompt.contains('\0'),
            "LLM system_prompt must be valid text up to 32 KiB"
        );
        ensure!(
            !self.api_key.chars().any(char::is_control),
            "LLM api_key must not contain control characters"
        );
        validate_env_name(&self.api_key_env, "LLM api_key_env")?;
        if !self.is_skydive() {
            validate_http_url(&self.base_url, "LLM base_url")?;
            let model = self.model.trim();
            ensure!(
                !model.is_empty() && model.len() <= 256 && !model.chars().any(char::is_control),
                "LLM model must be non-empty single-line text up to 256 characters"
            );
        }
        Ok(())
    }
}

/// Optional Speech-to-Text (Whisper-compatible) configuration for voice input with custom LLMs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SttConfig {
    pub enabled: bool,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub api_key_env: String,
    pub language: String,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: "https://api.openai.com/v1".to_owned(),
            model: "whisper-1".to_owned(),
            api_key: String::new(),
            api_key_env: "OPENAI_API_KEY".to_owned(),
            language: "zh".to_owned(),
        }
    }
}

impl SttConfig {
    /// Resolve STT API key from STT config, STT env var, or fallback to LLM config key.
    pub fn resolve_api_key(&self, llm: &LlmConfig) -> Option<String> {
        self.resolve_api_key_with(llm, |name| env::var(name).ok())
    }

    pub(crate) fn resolve_api_key_with<F>(&self, llm: &LlmConfig, lookup: F) -> Option<String>
    where
        F: Fn(&str) -> Option<String>,
    {
        let direct = self.api_key.trim();
        if !direct.is_empty() {
            return Some(direct.to_owned());
        }
        let env_name = self.api_key_env.trim();
        if !env_name.is_empty()
            && let Some(val) = lookup(env_name)
        {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
        llm.resolve_api_key_with(lookup)
    }

    pub fn validate(&self) -> Result<()> {
        validate_http_url(&self.base_url, "STT base_url")?;
        let model = self.model.trim();
        ensure!(
            !model.is_empty() && model.len() <= 128 && !model.chars().any(char::is_control),
            "STT model must be non-empty single-line text up to 128 characters"
        );
        ensure!(
            self.language.len() <= 32 && !self.language.chars().any(char::is_control),
            "STT language must be single-line text up to 32 characters"
        );
        ensure!(
            !self.api_key.chars().any(char::is_control),
            "STT api_key must not contain control characters"
        );
        validate_env_name(&self.api_key_env, "STT api_key_env")?;
        Ok(())
    }
}

/// Replace an explicit secret and common API token patterns (`Bearer ...`, `sk-...`, `nvapi-...`,
/// `AIza...`, `gsk_...`, `xai-...`, `x-api-key: ...`, `key=...`) with `[REDACTED]`.
pub fn redact_secret(text: &str, secret: Option<&str>) -> String {
    let mut out = text.to_owned();
    if let Some(raw_secret) = secret.map(str::trim).filter(|s| !s.is_empty()) {
        out = out.replace(raw_secret, "[REDACTED]");
    }
    out = redact_after_prefix_ci(&out, "bearer ");
    out = redact_after_prefix_ci(&out, "basic ");
    out = redact_after_prefix_ci(&out, "x-api-key:");
    out = redact_after_prefix_ci(&out, "x-goog-api-key:");
    out = redact_query_param_ci(&out, "key=");
    out = redact_query_param_ci(&out, "api_key=");
    out = redact_token_prefix(&out, "sk-", 6);
    out = redact_token_prefix(&out, "nvapi-", 8);
    out = redact_token_prefix(&out, "AIza", 8);
    out = redact_token_prefix(&out, "gsk_", 8);
    out = redact_token_prefix(&out, "xai-", 8);
    out = redact_token_prefix(&out, "hf_", 8);
    out = redact_token_prefix(&out, "ghp_", 8);
    out = redact_token_prefix(&out, "github_pat_", 8);
    out
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/' | b'=')
}

fn is_boundary_before(bytes: &[u8], idx: usize) -> bool {
    idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric() && bytes[idx - 1] != b'_'
}

fn redact_after_prefix_ci(input: &str, prefix_lower: &str) -> String {
    let bytes = input.as_bytes();
    let lower = input.to_ascii_lowercase();
    let lower_bytes = lower.as_bytes();
    let plen = prefix_lower.len();
    let mut result = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if i + plen <= bytes.len()
            && &lower_bytes[i..i + plen] == prefix_lower.as_bytes()
            && is_boundary_before(bytes, i)
        {
            result.push_str(&input[i..i + plen]);
            i += plen;
            // Preserve spaces between header colon and token value.
            while i < bytes.len() && bytes[i] == b' ' {
                result.push(' ');
                i += 1;
            }
            if input[i..].starts_with("[REDACTED]") {
                result.push_str("[REDACTED]");
                i += "[REDACTED]".len();
                continue;
            }
            let start = i;
            while i < bytes.len() && is_token_char(bytes[i]) {
                i += 1;
            }
            if i > start {
                result.push_str("[REDACTED]");
            }
        } else {
            let ch = input[i..].chars().next().unwrap();
            result.push(ch);
            i += ch.len_utf8();
        }
    }
    result
}

fn redact_query_param_ci(input: &str, param_lower: &str) -> String {
    let bytes = input.as_bytes();
    let lower = input.to_ascii_lowercase();
    let lower_bytes = lower.as_bytes();
    let plen = param_lower.len();
    let mut result = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if i + plen <= bytes.len()
            && &lower_bytes[i..i + plen] == param_lower.as_bytes()
            && (i == 0 || matches!(bytes[i - 1], b'?' | b'&' | b' ' | b'"' | b'\''))
        {
            result.push_str(&input[i..i + plen]);
            i += plen;
            if input[i..].starts_with("[REDACTED]") {
                result.push_str("[REDACTED]");
                i += "[REDACTED]".len();
                continue;
            }
            let start = i;
            while i < bytes.len() && is_token_char(bytes[i]) {
                i += 1;
            }
            if i > start {
                result.push_str("[REDACTED]");
            }
        } else {
            let ch = input[i..].chars().next().unwrap();
            result.push(ch);
            i += ch.len_utf8();
        }
    }
    result
}

fn redact_token_prefix(input: &str, prefix: &str, min_suffix_len: usize) -> String {
    let bytes = input.as_bytes();
    let pbytes = prefix.as_bytes();
    let plen = pbytes.len();
    let mut result = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if i + plen <= bytes.len()
            && &bytes[i..i + plen] == pbytes
            && is_boundary_before(bytes, i)
        {
            let mut end = i + plen;
            while end < bytes.len()
                && (bytes[end].is_ascii_alphanumeric()
                    || matches!(bytes[end], b'-' | b'_' | b'.'))
            {
                end += 1;
            }
            if end - (i + plen) >= min_suffix_len {
                result.push_str("[REDACTED]");
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        result.push(ch);
        i += ch.len_utf8();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_cover_all_required_vendors_and_apply_cleanly() {
        let required = [
            "openai",
            "deepseek",
            "qwen",
            "glm",
            "siliconflow",
            "openrouter",
            "anthropic",
            "gemini",
            "ollama",
            "lmstudio",
            "custom",
            "skydive",
        ];
        for id in required {
            let preset = find_preset(id).unwrap_or_else(|| panic!("missing preset: {id}"));
            assert_eq!(preset.id, id);

            let mut cfg = LlmConfig::default();
            cfg.apply_preset(id);
            assert_eq!(cfg.preset, id);
            assert_eq!(cfg.provider, preset.kind);
            assert_eq!(cfg.base_url, preset.base_url);
            assert_eq!(cfg.model, preset.default_model);
            assert_eq!(cfg.api_key_env, preset.api_key_env);
            cfg.validate()
                .unwrap_or_else(|e| panic!("preset {id} failed validate: {e:#}"));
        }

        // Verify alias lookup and loose provider parsing.
        assert_eq!(find_preset("claude").unwrap().id, "anthropic");
        assert_eq!(find_preset("dashscope").unwrap().id, "qwen");
        assert_eq!(find_preset("lm-studio").unwrap().id, "lmstudio");
        assert_eq!(
            LlmProviderKind::parse_loose("claude"),
            Some(LlmProviderKind::Anthropic)
        );
        assert_eq!(
            LlmProviderKind::parse_loose("google"),
            Some(LlmProviderKind::Gemini)
        );
        assert_eq!(
            LlmProviderKind::parse_loose("deepseek"),
            Some(LlmProviderKind::OpenAiCompatible)
        );
        assert_eq!(
            LlmProviderKind::parse_loose("skydive"),
            Some(LlmProviderKind::Skydive)
        );
        assert_eq!(LlmProviderKind::parse_loose("unknown-vendor"), None);
    }

    #[test]
    fn api_key_resolution_and_source_never_leak_secret() {
        let mut cfg = LlmConfig::default();
        assert!(cfg.requires_api_key());
        assert_eq!(cfg.api_key_source_with(|_| None), "missing");
        assert!(!cfg.is_ready_with(|_| None));

        // Env var resolution
        let fake_env_key = concat!("sk-", "env123456");
        let source = cfg.api_key_source_with(|k| (k == "OPENAI_API_KEY").then(|| fake_env_key.into()));
        assert_eq!(source, "env:OPENAI_API_KEY");
        assert!(!source.contains("env123456"));
        assert!(cfg.is_ready_with(|k| (k == "OPENAI_API_KEY").then(|| fake_env_key.into())));

        // Explicit config key overrides env
        let fake_direct_key = concat!("sk-", "direct-key-999");
        cfg.api_key = fake_direct_key.to_owned();
        let src2 = cfg.api_key_source_with(|_| Some(fake_env_key.into()));
        assert_eq!(src2, "config");
        assert!(!src2.contains("direct-key"));
        assert_eq!(
            cfg.resolve_api_key_with(|_| Some(fake_env_key.into())).as_deref(),
            Some(fake_direct_key)
        );

        // Local loopback URL requires no key
        let mut local = LlmConfig::default();
        local.apply_preset("ollama");
        assert!(!local.requires_api_key());
        assert_eq!(local.api_key_source_with(|_| None), "none (local)");
        assert!(local.is_ready_with(|_| None));

        // Even with OpenAI preset, loopback base_url requires no key (e.g. local mock server)
        let mock = LlmConfig {
            base_url: "http://127.0.0.1:9999/v1".to_owned(),
            ..LlmConfig::default()
        };
        assert!(!mock.requires_api_key());
    }

    #[test]
    fn redact_secret_scrubs_explicit_and_pattern_tokens() {
        let sk_tok = concat!("sk-", "proj-abcdef123456");
        let g_tok = concat!("AIza", "SyDummyKey12345678");
        let raw = format!(
            "HTTP 401: invalid key test-secret, Authorization: Bearer abc.def_123, {sk_tok}, {g_tok}, url=https://x?key=my_google_key&foo=bar"
        );
        let clean = redact_secret(&raw, Some("test-secret"));
        assert!(!clean.contains("test-secret"), "{clean}");
        assert!(!clean.contains("abc.def_123"), "{clean}");
        assert!(!clean.contains(sk_tok), "{clean}");
        assert!(!clean.contains(g_tok), "{clean}");
        assert!(!clean.contains("my_google_key"), "{clean}");
        assert!(clean.contains("Bearer [REDACTED]"), "{clean}");
        assert!(clean.contains("?key=[REDACTED]&foo=bar"), "{clean}");
    }

    #[test]
    fn stt_config_falls_back_to_llm_api_key_and_validates() {
        let llm = LlmConfig {
            api_key: "llm-fallback-key".to_owned(),
            ..LlmConfig::default()
        };
        let stt = SttConfig::default();
        stt.validate().unwrap();
        assert_eq!(
            stt.resolve_api_key_with(&llm, |_| None).as_deref(),
            Some("llm-fallback-key")
        );

        let mut custom_stt = SttConfig {
            api_key: "stt-own-key".to_owned(),
            ..SttConfig::default()
        };
        assert_eq!(
            custom_stt.resolve_api_key_with(&llm, |_| None).as_deref(),
            Some("stt-own-key")
        );
        custom_stt.base_url = "ftp://invalid".to_owned();
        assert!(custom_stt.validate().is_err());
    }

    #[test]
    fn toml_round_trip_preserves_defaults_and_rejects_unknown_fields() {
        let cfg = LlmConfig::default();
        let serialized = toml::to_string(&cfg).unwrap();
        assert!(
            serialized.contains("provider = \"openai-compatible\""),
            "unexpected serialized provider: {serialized}"
        );
        let parsed: LlmConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(parsed, cfg);

        let legacy: LlmConfig = toml::from_str("provider = \"open-ai-compatible\"").unwrap();
        assert_eq!(legacy.provider, LlmProviderKind::OpenAiCompatible);

        let bad: std::result::Result<LlmConfig, _> = toml::from_str("bogus_field = 1");
        assert!(bad.is_err());
    }
}
