//! Windows microphone voice recorder (16 kHz mono WAV) and OpenAI-compatible STT transcription.
use std::io::Cursor;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use hound::{SampleFormat as HoundSampleFormat, WavSpec, WavWriter};
use reqwest::{
    Client,
    multipart::{Form, Part},
};
use serde_json::Value;

use crate::llm::config::{LlmConfig, SttConfig, is_loopback_url, redact_secret};

const TARGET_SAMPLE_RATE: u32 = 16_000;
const STT_TIMEOUT: Duration = Duration::from_secs(60);
#[cfg(windows)]
const MAX_RECORD_SECONDS: usize = 120;

#[cfg(windows)]
type RecordedAudio = (u32, Vec<i16>);

/// Active microphone recording session that produces 16 kHz mono 16-bit PCM WAV bytes on stop.
pub struct VoiceRecorder {
    #[cfg(windows)]
    stop_tx: Option<std::sync::mpsc::Sender<()>>,
    #[cfg(windows)]
    handle: Option<std::thread::JoinHandle<Result<RecordedAudio>>>,
}

impl VoiceRecorder {
    /// Start recording audio from the requested (or default) microphone.
    #[cfg(windows)]
    pub fn start(device_name: Option<&str>) -> Result<Self> {
        use std::sync::{Arc, Mutex, mpsc};

        use cpal::traits::{DeviceTrait, StreamTrait};
        use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};

        let requested = device_name.map(ToOwned::to_owned);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<()>>(1);
        let (stop_tx, stop_rx) = mpsc::channel::<()>();

        let handle = std::thread::Builder::new()
            .name("freefall-stt-rec".into())
            .spawn(move || -> Result<RecordedAudio> {
                let host = cpal::default_host();
                let (device, _resolved) =
                    crate::audio_devices::pick_cpal_input_device(&host, requested.as_deref());
                let Some(device) = device else {
                    let err = anyhow!("No Windows microphone input device found");
                    let _ = ready_tx.send(Err(anyhow!("{err}")));
                    return Err(err);
                };
                let supported = match device.default_input_config() {
                    Ok(cfg) => cfg,
                    Err(e) => {
                        let msg = format!("Failed to read Windows microphone config: {e}");
                        let _ = ready_tx.send(Err(anyhow!("{msg}")));
                        bail!("{msg}");
                    }
                };

                let channels = usize::from(supported.channels()).max(1);
                let sample_rate = supported.sample_rate().max(1);
                let sample_format = supported.sample_format();
                let config: StreamConfig = supported.into();
                let max_samples = sample_rate as usize * MAX_RECORD_SECONDS;
                let samples: Arc<Mutex<Vec<i16>>> =
                    Arc::new(Mutex::new(Vec::with_capacity(sample_rate as usize * 5)));

                fn build_stream<T>(
                    device: &cpal::Device,
                    config: StreamConfig,
                    channels: usize,
                    max_samples: usize,
                    buf: Arc<Mutex<Vec<i16>>>,
                ) -> std::result::Result<cpal::Stream, cpal::Error>
                where
                    T: SizedSample,
                    i16: FromSample<T>,
                {
                    let mut chunk = Vec::new();
                    device.build_input_stream(
                        config,
                        move |data: &[T], _| {
                            mix_interleaved_to_mono_i16(data, channels, &mut chunk, i16::from_sample);
                            if let Ok(mut guard) = buf.lock() {
                                let remaining = max_samples.saturating_sub(guard.len());
                                if remaining > 0 {
                                    let take = chunk.len().min(remaining);
                                    guard.extend_from_slice(&chunk[..take]);
                                }
                            }
                        },
                        |err| {
                            eprintln!("[STT] Microphone stream error: {err}");
                        },
                        None,
                    )
                }

                let stream_res = match sample_format {
                    SampleFormat::F32 => {
                        build_stream::<f32>(&device, config, channels, max_samples, samples.clone())
                    }
                    SampleFormat::F64 => {
                        build_stream::<f64>(&device, config, channels, max_samples, samples.clone())
                    }
                    SampleFormat::I16 => {
                        build_stream::<i16>(&device, config, channels, max_samples, samples.clone())
                    }
                    SampleFormat::U16 => {
                        build_stream::<u16>(&device, config, channels, max_samples, samples.clone())
                    }
                    SampleFormat::I24 => build_stream::<cpal::I24>(
                        &device,
                        config,
                        channels,
                        max_samples,
                        samples.clone(),
                    ),
                    SampleFormat::I32 => {
                        build_stream::<i32>(&device, config, channels, max_samples, samples.clone())
                    }
                    SampleFormat::I64 => {
                        build_stream::<i64>(&device, config, channels, max_samples, samples.clone())
                    }
                    SampleFormat::U8 => {
                        build_stream::<u8>(&device, config, channels, max_samples, samples.clone())
                    }
                    other => {
                        let msg = format!("Unsupported microphone sample format: {other:?}");
                        let _ = ready_tx.send(Err(anyhow!("{msg}")));
                        bail!("{msg}");
                    }
                };

                let stream = match stream_res {
                    Ok(s) => s,
                    Err(e) => {
                        let msg = format!("Failed to open microphone input stream: {e}");
                        let _ = ready_tx.send(Err(anyhow!("{msg}")));
                        bail!("{msg}");
                    }
                };

                if let Err(e) = stream.play() {
                    let msg = format!("Failed to start microphone capture: {e}");
                    let _ = ready_tx.send(Err(anyhow!("{msg}")));
                    bail!("{msg}");
                }

                let _ = ready_tx.send(Ok(()));
                // Block until stop_to_wav() signals or drops the sender.
                let _ = stop_rx.recv();
                drop(stream);

                let captured = samples
                    .lock()
                    .map_err(|_| anyhow!("Audio recording buffer poisoned"))?
                    .clone();
                Ok((sample_rate, captured))
            })
            .context("Failed to spawn STT recording thread")?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop_tx: Some(stop_tx),
                handle: Some(handle),
            }),
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                let _ = handle.join();
                bail!("Microphone recording thread exited before becoming ready")
            }
        }
    }

    #[cfg(not(windows))]
    pub fn start(_device_name: Option<&str>) -> Result<Self> {
        bail!("Built-in voice recording for custom LLM STT is only supported on Windows")
    }

    /// Stop recording, resample captured audio to 16 kHz mono PCM, and encode a WAV payload.
    #[cfg(windows)]
    pub fn stop_to_wav(mut self) -> Result<Vec<u8>> {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        let handle = self
            .handle
            .take()
            .context("Voice recorder already stopped")?;
        let (in_rate, mono) = handle
            .join()
            .map_err(|_| anyhow!("Voice recording thread panicked"))??;
        ensure!(!mono.is_empty(), "No audio samples were captured");
        let resampled = resample_mono_i16(&mono, in_rate, TARGET_SAMPLE_RATE);
        encode_pcm16_wav(&resampled, TARGET_SAMPLE_RATE)
    }

    #[cfg(not(windows))]
    pub fn stop_to_wav(self) -> Result<Vec<u8>> {
        bail!("Built-in voice recording for custom LLM STT is only supported on Windows")
    }
}

#[cfg(windows)]
impl Drop for VoiceRecorder {
    fn drop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Mix interleaved multi-channel samples into mono `i16` samples.
pub(crate) fn mix_interleaved_to_mono_i16<T: Copy>(
    data: &[T],
    channels: usize,
    out: &mut Vec<i16>,
    to_i16: impl Fn(T) -> i16,
) {
    let ch = channels.max(1);
    out.clear();
    out.reserve(data.len() / ch);
    if ch == 1 {
        for &s in data {
            out.push(to_i16(s));
        }
        return;
    }
    for frame in data.chunks_exact(ch) {
        let sum: i64 = frame.iter().map(|&s| i64::from(to_i16(s))).sum();
        let avg = (sum / ch as i64).clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
        out.push(avg);
    }
}

/// Linearly resample mono `i16` PCM from `in_rate` Hz to `out_rate` Hz.
pub(crate) fn resample_mono_i16(samples: &[i16], in_rate: u32, out_rate: u32) -> Vec<i16> {
    if samples.is_empty() || in_rate == 0 || out_rate == 0 || in_rate == out_rate {
        return samples.to_vec();
    }
    let ratio = f64::from(in_rate) / f64::from(out_rate);
    let out_len = ((samples.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    let last_idx = samples.len() - 1;

    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = (pos.floor() as usize).min(last_idx);
        let next = (idx + 1).min(last_idx);
        let frac = pos - (idx as f64);
        let a = f64::from(samples[idx]);
        let b = f64::from(samples[next]);
        let interp = (a + (b - a) * frac)
            .round()
            .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
        out.push(interp);
    }
    out
}

/// Encode mono 16-bit PCM samples as an in-memory WAV byte buffer.
pub(crate) fn encode_pcm16_wav(samples: &[i16], sample_rate: u32) -> Result<Vec<u8>> {
    ensure!(!samples.is_empty(), "Cannot encode empty WAV");
    let spec = WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: HoundSampleFormat::Int,
    };
    let mut buf = Vec::with_capacity(44 + samples.len() * 2);
    {
        let mut writer = WavWriter::new(Cursor::new(&mut buf), spec)
            .context("Failed to initialize WAV writer")?;
        for &sample in samples {
            writer
                .write_sample(sample)
                .context("Failed writing WAV sample")?;
        }
        writer.finalize().context("Failed finalizing WAV buffer")?;
    }
    Ok(buf)
}

pub(crate) fn stt_endpoint(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/audio/transcriptions") {
        trimmed.to_owned()
    } else {
        format!("{trimmed}/audio/transcriptions")
    }
}

/// Upload a WAV buffer to an OpenAI-compatible `/audio/transcriptions` endpoint and return text.
pub async fn transcribe_wav(cfg: &SttConfig, llm: &LlmConfig, wav: Vec<u8>) -> Result<String> {
    ensure!(!wav.is_empty(), "Empty WAV audio buffer");
    cfg.validate()?;

    let api_key = cfg.resolve_api_key(llm);
    if !is_loopback_url(&cfg.base_url) && api_key.is_none() {
        bail!(
            "缺少语音转文字 (STT) API Key：请在设置中配置 STT API Key 或环境变量 {}",
            cfg.api_key_env.trim()
        );
    }

    let url = stt_endpoint(&cfg.base_url);
    let file_part = Part::bytes(wav)
        .file_name("audio.wav")
        .mime_str("audio/wav")
        .context("Failed to create WAV multipart part")?;

    let mut form = Form::new()
        .text("model", cfg.model.trim().to_owned())
        .part("file", file_part);
    let lang = cfg.language.trim();
    if !lang.is_empty() {
        form = form.text("language", lang.to_owned());
    }

    let client = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(STT_TIMEOUT)
        .user_agent(concat!("freefall/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("Failed to build STT HTTP client")?;

    let mut req = client.post(&url).multipart(form);
    if let Some(key) = &api_key {
        req = req.bearer_auth(key);
    }

    let response = req.send().await.map_err(|e| {
        anyhow!(
            "STT network request failed: {}",
            redact_secret(&e.to_string(), api_key.as_deref())
        )
    })?;

    let status = response.status();
    let body = response.text().await.map_err(|e| {
        anyhow!(
            "Failed reading STT response: {}",
            redact_secret(&e.to_string(), api_key.as_deref())
        )
    })?;

    if !status.is_success() {
        let collapsed = body.split_whitespace().collect::<Vec<_>>().join(" ");
        let clean = redact_secret(&collapsed, api_key.as_deref());
        let snippet: String = clean.chars().take(300).collect();
        bail!("STT API error HTTP {status}: {snippet}");
    }

    if let Ok(json_val) = serde_json::from_str::<Value>(&body)
        && let Some(text) = json_val["text"].as_str()
    {
        return Ok(text.trim().to_owned());
    }
    Ok(body.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, http::StatusCode, routing::post};
    use hound::WavReader;
    use serde_json::json;

    #[test]
    fn stereo_mix_resample_and_wav_round_trip() {
        let interleaved = [1000i16, 3000, -1000, -3000, 0, 2000];
        let mut mono = Vec::new();
        mix_interleaved_to_mono_i16(&interleaved, 2, &mut mono, |x| x);
        assert_eq!(mono, [2000, -2000, 1000]);

        // 48kHz -> 16kHz reduces sample count by 3x
        let src: Vec<i16> = (0..480).map(|i| (i * 20) as i16).collect();
        let down = resample_mono_i16(&src, 48_000, 16_000);
        assert_eq!(down.len(), 160);

        let wav = encode_pcm16_wav(&down, TARGET_SAMPLE_RATE).unwrap();
        let mut reader = WavReader::new(Cursor::new(wav)).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, 16_000);
        assert_eq!(spec.bits_per_sample, 16);
        let decoded: Vec<i16> = reader.samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(decoded, down);
    }

    #[tokio::test]
    async fn transcribe_wav_posts_multipart_parses_json_and_redacts_errors() {
        let fake_key = concat!("unit-", "stt-tok-99");
        let app = Router::new()
            .route(
                "/v1/audio/transcriptions",
                post(|body: axum::body::Bytes| async move {
                    let s = String::from_utf8_lossy(&body);
                    assert!(s.contains("whisper-1"), "missing model field");
                    assert!(s.contains("audio.wav"), "missing wav filename");
                    axum::Json(json!({ "text": " 打开记事本 " }))
                }),
            )
            .route(
                "/err/audio/transcriptions",
                post(move || async move {
                    (
                        StatusCode::UNAUTHORIZED,
                        format!("bad stt key {fake_key}"),
                    )
                }),
            );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let wav = encode_pcm16_wav(&[0, 100, -100, 50], 16_000).unwrap();
        let llm = LlmConfig::default();
        let mut cfg = SttConfig {
            enabled: true,
            base_url: format!("http://{addr}/v1"),
            model: "whisper-1".into(),
            api_key: fake_key.into(),
            language: "zh".into(),
            ..SttConfig::default()
        };

        let text = transcribe_wav(&cfg, &llm, wav.clone()).await.unwrap();
        assert_eq!(text, "打开记事本");

        cfg.base_url = format!("http://{addr}/err");
        let err = transcribe_wav(&cfg, &llm, wav).await.unwrap_err().to_string();
        assert!(err.contains("401"), "{err}");
        assert!(!err.contains(fake_key), "leaked stt token: {err}");
        assert!(err.contains("[REDACTED]"), "{err}");

        server.abort();
    }
}
