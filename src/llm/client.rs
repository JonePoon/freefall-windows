//! Multi-protocol vision LLM HTTP client (OpenAI-compatible, Anthropic, Gemini)
//! and JPEG screenshot resizing/scaling helpers.
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail, ensure};
use image::{
    ExtendedColorType, GenericImageView, codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use reqwest::Client;
use serde_json::{Value, json};

use crate::llm::config::{LlmConfig, LlmProviderKind, redact_secret};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(90);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_MAX_TOKENS: u32 = 4096;
const JPEG_RESIZE_QUALITY: u8 = 82;
const MAX_ERROR_BODY_CHARS: usize = 400;

/// One turn in the vision conversation sent to an LLM provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LlmMessage {
    pub role: String,
    pub text: String,
    pub image_jpeg_b64: Option<String>,
}

/// Resized (or pass-through) JPEG screenshot plus coordinate scale factors back to screen pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedImage {
    pub jpeg: Vec<u8>,
    pub sent_width: u32,
    pub sent_height: u32,
    pub scale_x: f64,
    pub scale_y: f64,
}

/// Prepare a captured JPEG screenshot for vision LLM input.
/// Downscales proportionally when wider than `max_width` and computes `scale_x`/`scale_y`
/// mapping model coordinates (in sent image pixels) back to `(screen_w, screen_h)`.
pub fn prepare_jpeg_for_llm(
    jpeg: &[u8],
    screen_w: u32,
    screen_h: u32,
    max_width: u32,
) -> Result<PreparedImage> {
    ensure!(!jpeg.is_empty(), "Empty screenshot JPEG");
    let img = image::load_from_memory(jpeg).context("Failed to decode screenshot image")?;
    let (orig_w, orig_h) = img.dimensions();
    ensure!(orig_w > 0 && orig_h > 0, "Invalid screenshot dimensions");

    let target_screen_w = if screen_w > 0 { screen_w } else { orig_w };
    let target_screen_h = if screen_h > 0 { screen_h } else { orig_h };
    let cap_w = max_width.max(320);

    if orig_w <= cap_w {
        return Ok(PreparedImage {
            jpeg: jpeg.to_vec(),
            sent_width: orig_w,
            sent_height: orig_h,
            scale_x: f64::from(target_screen_w) / f64::from(orig_w),
            scale_y: f64::from(target_screen_h) / f64::from(orig_h),
        });
    }

    let sent_width = cap_w;
    let sent_height = ((u64::from(orig_h) * u64::from(sent_width)) / u64::from(orig_w)).max(1) as u32;
    let resized = img.resize_exact(sent_width, sent_height, FilterType::Triangle);
    let rgb = resized.to_rgb8();

    let mut out = Vec::with_capacity(jpeg.len() / 2);
    let mut encoder = JpegEncoder::new_with_quality(&mut out, JPEG_RESIZE_QUALITY);
    encoder
        .encode(
            rgb.as_raw(),
            sent_width,
            sent_height,
            ExtendedColorType::Rgb8,
        )
        .context("Failed to encode resized JPEG")?;

    Ok(PreparedImage {
        jpeg: out,
        sent_width,
        sent_height,
        scale_x: f64::from(target_screen_w) / f64::from(sent_width),
        scale_y: f64::from(target_screen_h) / f64::from(sent_height),
    })
}

/// Async multi-provider HTTP client for vision chat completions.
#[derive(Clone, Debug)]
pub struct LlmClient {
    config: LlmConfig,
    api_key: Option<String>,
    http: Client,
}

impl LlmClient {
    pub fn new(config: LlmConfig) -> Result<Self> {
        ensure!(
            !config.is_skydive(),
            "Skydive provider uses WebRTC signaling instead of LlmClient"
        );
        config.validate()?;
        let api_key = config.resolve_api_key();
        if config.requires_api_key() && api_key.is_none() {
            let hint = if config.api_key_env.trim().is_empty() {
                "请在设置中填写 API Key（或切换为 Ollama/LM Studio 本地模型）".to_owned()
            } else {
                format!(
                    "缺少 API Key：请在设置中填写 API Key 或设置环境变量 {}",
                    config.api_key_env.trim()
                )
            };
            bail!("{hint}");
        }

        let http = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .user_agent(concat!("landdive/", env!("CARGO_PKG_VERSION")))
            .build()
            .context("Failed to build LLM HTTP client")?;

        Ok(Self {
            config,
            api_key,
            http,
        })
    }

    pub fn config(&self) -> &LlmConfig {
        &self.config
    }

    /// Send a multi-modal vision chat request and return the assistant's text reply.
    pub async fn chat_vision(&self, system: &str, messages: &[LlmMessage]) -> Result<String> {
        ensure!(!messages.is_empty(), "LLM request requires at least one message");
        let (url, body) = match self.config.provider {
            LlmProviderKind::OpenAiCompatible => (
                openai_endpoint(&self.config.base_url),
                build_openai_request(&self.config, system, messages, DEFAULT_MAX_TOKENS),
            ),
            LlmProviderKind::Anthropic => (
                anthropic_endpoint(&self.config.base_url),
                build_anthropic_request(&self.config, system, messages, DEFAULT_MAX_TOKENS),
            ),
            LlmProviderKind::Gemini => (
                gemini_endpoint(&self.config.base_url, &self.config.model),
                build_gemini_request(&self.config, system, messages, DEFAULT_MAX_TOKENS),
            ),
            LlmProviderKind::Skydive => bail!("Skydive provider is not supported by LlmClient"),
        };

        let raw = self.post_json(&url, &body).await?;
        let parsed: Value = serde_json::from_str(&raw).map_err(|e| {
            anyhow!(
                "Invalid JSON response from LLM: {} ({})",
                redact_secret(&e.to_string(), self.api_key.as_deref()),
                truncate_and_redact(&raw, self.api_key.as_deref(), 200)
            )
        })?;

        let text = match self.config.provider {
            LlmProviderKind::OpenAiCompatible => parse_openai_response(&parsed),
            LlmProviderKind::Anthropic => parse_anthropic_response(&parsed),
            LlmProviderKind::Gemini => parse_gemini_response(&parsed),
            LlmProviderKind::Skydive => bail!("Skydive provider is not supported by LlmClient"),
        };

        text.map_err(|e| anyhow!("{}", redact_secret(&e.to_string(), self.api_key.as_deref())))
    }

    /// Send a minimal text probe to verify endpoint connectivity, auth, and model availability.
    pub async fn test_connection(&self) -> Result<String> {
        let start = Instant::now();
        let probe = [LlmMessage {
            role: "user".to_owned(),
            text: "Reply with OK.".to_owned(),
            image_jpeg_b64: None,
        }];
        let reply = self.chat_vision("Reply briefly.", &probe).await?;
        let elapsed_ms = start.elapsed().as_millis();
        let single_line = reply.split_whitespace().collect::<Vec<_>>().join(" ");
        let preview = truncate_and_redact(&single_line, self.api_key.as_deref(), 80);
        if preview.is_empty() {
            Ok(format!("Connected ({elapsed_ms}ms)"))
        } else {
            Ok(format!("Connected ({elapsed_ms}ms): {preview}"))
        }
    }

    async fn post_json(&self, url: &str, body: &Value) -> Result<String> {
        let mut req = self.http.post(url).header("Content-Type", "application/json");
        match self.config.provider {
            LlmProviderKind::OpenAiCompatible => {
                if let Some(key) = &self.api_key {
                    req = req.bearer_auth(key);
                }
                if self.config.base_url.to_ascii_lowercase().contains("openrouter.ai") {
                    req = req
                        .header("HTTP-Referer", "https://landdive.local")
                        .header("X-Title", "Landdive");
                }
            }
            LlmProviderKind::Anthropic => {
                req = req.header("anthropic-version", "2023-06-01");
                if let Some(key) = &self.api_key {
                    req = req.header("x-api-key", key);
                }
            }
            LlmProviderKind::Gemini => {
                // Always send Gemini API key in header rather than URL query to prevent URL leakage.
                if let Some(key) = &self.api_key {
                    req = req.header("x-goog-api-key", key);
                }
            }
            LlmProviderKind::Skydive => bail!("Skydive provider is not supported by LlmClient"),
        }

        let response = req.json(body).send().await.map_err(|e| {
            let msg = redact_secret(&e.to_string(), self.api_key.as_deref());
            anyhow!("LLM network request failed: {msg}")
        })?;

        let status = response.status();
        let text = response.text().await.map_err(|e| {
            let msg = redact_secret(&e.to_string(), self.api_key.as_deref());
            anyhow!("Failed reading LLM response body: {msg}")
        })?;

        if !status.is_success() {
            let snippet = truncate_and_redact(&text, self.api_key.as_deref(), MAX_ERROR_BODY_CHARS);
            if snippet.is_empty() {
                bail!("LLM API error HTTP {status}");
            }
            bail!("LLM API error HTTP {status}: {snippet}");
        }
        Ok(text)
    }
}

fn truncate_and_redact(raw: &str, secret: Option<&str>, max_chars: usize) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = redact_secret(&collapsed, secret);
    if clean.chars().count() > max_chars {
        let prefix: String = clean.chars().take(max_chars).collect();
        format!("{prefix}...")
    } else {
        clean
    }
}

pub(crate) fn openai_endpoint(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/chat/completions") {
        trimmed.to_owned()
    } else {
        format!("{trimmed}/chat/completions")
    }
}

pub(crate) fn anthropic_endpoint(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/messages") {
        trimmed.to_owned()
    } else if trimmed.ends_with("/v1") {
        format!("{trimmed}/messages")
    } else {
        format!("{trimmed}/v1/messages")
    }
}

pub(crate) fn gemini_endpoint(base_url: &str, model: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.contains(":generateContent") {
        return trimmed.to_owned();
    }
    let clean_model = model.trim().trim_start_matches("models/");
    if trimmed.ends_with("/v1beta") || trimmed.ends_with("/v1") {
        format!("{trimmed}/models/{clean_model}:generateContent")
    } else {
        format!("{trimmed}/v1beta/models/{clean_model}:generateContent")
    }
}

pub(crate) fn build_openai_request(
    config: &LlmConfig,
    system: &str,
    messages: &[LlmMessage],
    max_tokens: u32,
) -> Value {
    let mut out_messages = Vec::with_capacity(messages.len() + 1);
    if !system.trim().is_empty() {
        out_messages.push(json!({
            "role": "system",
            "content": system,
        }));
    }
    for msg in messages {
        let role = normalize_openai_role(&msg.role);
        if let Some(b64) = msg.image_jpeg_b64.as_deref().filter(|s| !s.is_empty()) {
            let mut parts = Vec::with_capacity(2);
            if !msg.text.is_empty() {
                parts.push(json!({
                    "type": "text",
                    "text": msg.text,
                }));
            }
            parts.push(json!({
                "type": "image_url",
                "image_url": {
                    "url": format!("data:image/jpeg;base64,{b64}"),
                    "detail": "high",
                }
            }));
            out_messages.push(json!({
                "role": role,
                "content": parts,
            }));
        } else {
            out_messages.push(json!({
                "role": role,
                "content": msg.text,
            }));
        }
    }
    json!({
        "model": config.model.trim(),
        "temperature": config.temperature,
        "max_tokens": max_tokens,
        "messages": out_messages,
    })
}

fn normalize_openai_role(role: &str) -> &'static str {
    match role.trim().to_ascii_lowercase().as_str() {
        "system" => "system",
        "assistant" | "model" => "assistant",
        _ => "user",
    }
}

pub(crate) fn build_anthropic_request(
    config: &LlmConfig,
    system: &str,
    messages: &[LlmMessage],
    max_tokens: u32,
) -> Value {
    let mut out_messages: Vec<Value> = Vec::with_capacity(messages.len());
    for msg in messages {
        let role = match msg.role.trim().to_ascii_lowercase().as_str() {
            "assistant" | "model" => "assistant",
            _ => "user",
        };
        let mut content = Vec::new();
        if let Some(b64) = msg.image_jpeg_b64.as_deref().filter(|s| !s.is_empty()) {
            content.push(json!({
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": "image/jpeg",
                    "data": b64,
                }
            }));
        }
        if !msg.text.is_empty() || content.is_empty() {
            content.push(json!({
                "type": "text",
                "text": msg.text,
            }));
        }
        // Merge consecutive messages with the same role as required by Anthropic Messages API.
        if let Some(prev) = out_messages.last_mut()
            && prev["role"].as_str() == Some(role)
            && let Some(arr) = prev["content"].as_array_mut()
        {
            arr.extend(content);
            continue;
        }
        out_messages.push(json!({
            "role": role,
            "content": content,
        }));
    }

    let mut body = json!({
        "model": config.model.trim(),
        "max_tokens": max_tokens,
        "temperature": config.temperature,
        "messages": out_messages,
    });
    if !system.trim().is_empty() {
        body["system"] = json!(system);
    }
    body
}

pub(crate) fn build_gemini_request(
    config: &LlmConfig,
    system: &str,
    messages: &[LlmMessage],
    max_tokens: u32,
) -> Value {
    let mut contents = Vec::with_capacity(messages.len());
    for msg in messages {
        let role = match msg.role.trim().to_ascii_lowercase().as_str() {
            "assistant" | "model" => "model",
            _ => "user",
        };
        let mut parts = Vec::new();
        if !msg.text.is_empty() {
            parts.push(json!({ "text": msg.text }));
        }
        if let Some(b64) = msg.image_jpeg_b64.as_deref().filter(|s| !s.is_empty()) {
            parts.push(json!({
                "inlineData": {
                    "mimeType": "image/jpeg",
                    "data": b64,
                }
            }));
        }
        if parts.is_empty() {
            parts.push(json!({ "text": "" }));
        }
        contents.push(json!({
            "role": role,
            "parts": parts,
        }));
    }

    let mut body = json!({
        "contents": contents,
        "generationConfig": {
            "temperature": config.temperature,
            "maxOutputTokens": max_tokens,
        }
    });
    if !system.trim().is_empty() {
        body["systemInstruction"] = json!({
            "parts": [{ "text": system }]
        });
    }
    body
}

pub(crate) fn parse_openai_response(body: &Value) -> Result<String> {
    if let Some(err) = body.get("error") {
        let msg = err["message"]
            .as_str()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| err.to_string());
        bail!("OpenAI-compatible error: {msg}");
    }
    let choice = body["choices"]
        .as_array()
        .and_then(|arr| arr.first())
        .context("Missing choices[0] in OpenAI-compatible response")?;
    let message = &choice["message"];
    if let Some(text) = message["content"].as_str() {
        if !text.trim().is_empty() {
            return Ok(text.to_owned());
        }
    } else if let Some(parts) = message["content"].as_array() {
        let joined: String = parts
            .iter()
            .filter_map(|p| {
                if p["type"].as_str().is_none_or(|t| t == "text" || t == "output_text") {
                    p["text"].as_str()
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
        }
    }
    if let Some(reasoning) = message["reasoning_content"].as_str()
        && !reasoning.trim().is_empty()
    {
        return Ok(reasoning.to_owned());
    }
    bail!("Empty content in OpenAI-compatible response")
}

pub(crate) fn parse_anthropic_response(body: &Value) -> Result<String> {
    if let Some(err) = body.get("error") {
        let msg = err["message"]
            .as_str()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| err.to_string());
        bail!("Anthropic error: {msg}");
    }
    let blocks = body["content"]
        .as_array()
        .context("Missing content array in Anthropic response")?;
    let joined: String = blocks
        .iter()
        .filter_map(|block| {
            if block["type"].as_str() == Some("text") {
                block["text"].as_str()
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    ensure!(!joined.trim().is_empty(), "Empty text in Anthropic response");
    Ok(joined)
}

pub(crate) fn parse_gemini_response(body: &Value) -> Result<String> {
    if let Some(err) = body.get("error") {
        let msg = err["message"]
            .as_str()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| err.to_string());
        bail!("Gemini error: {msg}");
    }
    if let Some(reason) = body["promptFeedback"]["blockReason"].as_str() {
        bail!("Gemini blocked prompt: {reason}");
    }
    let parts = body["candidates"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|c| c["content"]["parts"].as_array())
        .context("Missing candidates[0].content.parts in Gemini response")?;
    let joined: String = parts
        .iter()
        .filter_map(|part| part["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    ensure!(!joined.trim().is_empty(), "Empty text in Gemini response");
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, extract::State, http::StatusCode, routing::post};
    use image::{Rgb, RgbImage};
    use std::sync::Arc;
    use tokio::sync::Mutex;

    fn sample_jpeg(width: u32, height: u32) -> Vec<u8> {
        let mut img = RgbImage::new(width, height);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = Rgb([(x % 255) as u8, (y % 255) as u8, 128]);
        }
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 80)
            .encode(img.as_raw(), width, height, ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    #[test]
    fn prepare_jpeg_scales_down_wide_screenshots_and_computes_coordinate_ratios() {
        let wide = sample_jpeg(2560, 1440);
        let prepared = prepare_jpeg_for_llm(&wide, 2560, 1440, 1280).unwrap();
        assert_eq!(prepared.sent_width, 1280);
        assert_eq!(prepared.sent_height, 720);
        assert!((prepared.scale_x - 2.0).abs() < 1e-6);
        assert!((prepared.scale_y - 2.0).abs() < 1e-6);
        let decoded = image::load_from_memory(&prepared.jpeg).unwrap();
        assert_eq!(decoded.dimensions(), (1280, 720));

        // Small image passes through without re-encoding
        let small = sample_jpeg(800, 600);
        let pass = prepare_jpeg_for_llm(&small, 1600, 1200, 1280).unwrap();
        assert_eq!(pass.jpeg, small);
        assert_eq!(pass.sent_width, 800);
        assert!((pass.scale_x - 2.0).abs() < 1e-6);
    }

    #[test]
    fn endpoint_builders_avoid_duplicate_paths() {
        assert_eq!(
            openai_endpoint("https://api.openai.com/v1"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            openai_endpoint("https://api.openai.com/v1/chat/completions"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            anthropic_endpoint("https://api.anthropic.com"),
            "https://api.anthropic.com/v1/messages"
        );
        assert_eq!(
            anthropic_endpoint("http://127.0.0.1:8080/v1"),
            "http://127.0.0.1:8080/v1/messages"
        );
        assert_eq!(
            gemini_endpoint("https://generativelanguage.googleapis.com", "gemini-2.5-flash"),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent"
        );
        assert_eq!(
            gemini_endpoint("http://127.0.0.1:8080/v1", "models/gemini-2.5-flash"),
            "http://127.0.0.1:8080/v1/models/gemini-2.5-flash:generateContent"
        );
    }

    #[test]
    fn request_builders_and_response_parsers_work_for_all_three_protocols() {
        let msgs = [LlmMessage {
            role: "user".to_owned(),
            text: "Click OK".to_owned(),
            image_jpeg_b64: Some("AAAA".to_owned()),
        }];

        // OpenAI
        let mut cfg = LlmConfig::default();
        let oai = build_openai_request(&cfg, "sys", &msgs, 512);
        assert_eq!(oai["messages"][0]["role"], "system");
        assert_eq!(
            oai["messages"][1]["content"][1]["image_url"]["url"],
            "data:image/jpeg;base64,AAAA"
        );
        let oai_resp = json!({"choices": [{"message": {"content": "{\"done\":true}"}}]});
        assert_eq!(parse_openai_response(&oai_resp).unwrap(), "{\"done\":true}");

        // Anthropic
        cfg.apply_preset("anthropic");
        let ant = build_anthropic_request(&cfg, "sys", &msgs, 512);
        assert_eq!(ant["system"], "sys");
        assert_eq!(ant["messages"][0]["content"][0]["type"], "image");
        assert_eq!(ant["messages"][0]["content"][0]["source"]["data"], "AAAA");
        let ant_resp = json!({"content": [{"type": "text", "text": "hello claude"}]});
        assert_eq!(parse_anthropic_response(&ant_resp).unwrap(), "hello claude");

        // Gemini
        cfg.apply_preset("gemini");
        let gem = build_gemini_request(&cfg, "sys", &msgs, 512);
        assert_eq!(gem["systemInstruction"]["parts"][0]["text"], "sys");
        assert_eq!(gem["contents"][0]["parts"][1]["inlineData"]["data"], "AAAA");
        let gem_resp = json!({"candidates": [{"content": {"parts": [{"text": "hello gemini"}]}}]});
        assert_eq!(parse_gemini_response(&gem_resp).unwrap(), "hello gemini");
    }

    #[tokio::test]
    async fn mock_http_tests_all_protocols_and_redacts_401_secrets() {
        #[derive(Default)]
        struct CaptureState {
            last_path: Option<String>,
            last_body: Option<Value>,
        }
        let state = Arc::new(Mutex::new(CaptureState::default()));

        let app = Router::new()
            .route(
                "/v1/chat/completions",
                post({
                    let state = state.clone();
                    move |State(st): State<Arc<Mutex<CaptureState>>>, body: axum::Json<Value>| async move {
                        let _ = &state;
                        let mut g = st.lock().await;
                        g.last_path = Some("/v1/chat/completions".into());
                        g.last_body = Some(body.0);
                        axum::Json(json!({"choices": [{"message": {"content": "oai-ok"}}]}))
                    }
                }),
            )
            .route(
                "/v1/messages",
                post(|State(st): State<Arc<Mutex<CaptureState>>>, body: axum::Json<Value>| async move {
                    let mut g = st.lock().await;
                    g.last_path = Some("/v1/messages".into());
                    g.last_body = Some(body.0);
                    axum::Json(json!({"content": [{"type": "text", "text": "ant-ok"}]}))
                }),
            )
            .route(
                "/v1beta/models/gemini-test:generateContent",
                post(|State(st): State<Arc<Mutex<CaptureState>>>, body: axum::Json<Value>| async move {
                    let mut g = st.lock().await;
                    g.last_path = Some("/v1beta/models/gemini-test:generateContent".into());
                    g.last_body = Some(body.0);
                    axum::Json(json!({"candidates": [{"content": {"parts": [{"text": "gem-ok"}]}}]}))
                }),
            )
            .route(
                "/err/chat/completions",
                post(|| async {
                    (
                        StatusCode::UNAUTHORIZED,
                        "unauthorized for key test-secret and Bearer tok_abc123",
                    )
                }),
            )
            .with_state(state.clone());

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let msg = [LlmMessage {
            role: "user".into(),
            text: "hi".into(),
            image_jpeg_b64: Some("AQID".into()),
        }];

        // OpenAI
        let mut cfg = LlmConfig {
            provider: LlmProviderKind::OpenAiCompatible,
            base_url: format!("http://{addr}/v1"),
            model: "test-model".into(),
            api_key: "test-secret".into(),
            ..LlmConfig::default()
        };
        let client = LlmClient::new(cfg.clone()).unwrap();
        assert_eq!(client.chat_vision("sys", &msg).await.unwrap(), "oai-ok");
        assert!(client.test_connection().await.unwrap().contains("oai-ok"));

        // Anthropic
        cfg.provider = LlmProviderKind::Anthropic;
        cfg.base_url = format!("http://{addr}");
        let ant_client = LlmClient::new(cfg.clone()).unwrap();
        assert_eq!(ant_client.chat_vision("sys", &msg).await.unwrap(), "ant-ok");

        // Gemini
        cfg.provider = LlmProviderKind::Gemini;
        cfg.base_url = format!("http://{addr}");
        cfg.model = "gemini-test".into();
        let gem_client = LlmClient::new(cfg.clone()).unwrap();
        assert_eq!(gem_client.chat_vision("sys", &msg).await.unwrap(), "gem-ok");

        // 401 error redaction
        cfg.provider = LlmProviderKind::OpenAiCompatible;
        cfg.base_url = format!("http://{addr}/err");
        let err_client = LlmClient::new(cfg).unwrap();
        let err = err_client.chat_vision("sys", &msg).await.unwrap_err().to_string();
        assert!(err.contains("401"), "{err}");
        assert!(!err.contains("test-secret"), "leaked secret: {err}");
        assert!(!err.contains("tok_abc123"), "leaked bearer: {err}");
        assert!(err.contains("[REDACTED]"), "{err}");

        server.abort();
    }
}
