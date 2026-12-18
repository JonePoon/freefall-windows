//! Optional local speech for labels only. App text is never read aloud.
use std::{
    process::Stdio,
    time::{Duration, Instant},
};

use anyhow::{Result, ensure};
use tokio::{io::AsyncWriteExt, sync::broadcast, task::JoinHandle, time::timeout};

use crate::process::command;

async fn pipe(program: &str, args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
    let mut cmd = command(program);
    cmd.args(args).stdin(Stdio::piped()).stdout(Stdio::piped());
    #[cfg(windows)]
    {
        // Always suppress console window flashing for background speech synthesis.
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut proc = cmd.spawn()?;
    let mut stdin = proc.stdin.take().unwrap();
    let (output, ()) = tokio::try_join!(proc.wait_with_output(), async move {
        stdin.write_all(input).await?;
        stdin.shutdown().await
    })?;
    ensure!(
        output.status.success(),
        "{program} exited with {}",
        output.status
    );
    Ok(output.stdout)
}

#[cfg(not(windows))]
async fn speak(text: &str, speaker_device: Option<&str>) -> Result<()> {
    let wav = pipe("espeak-ng", &["--stdin", "--stdout"], text.as_bytes()).await?;
    let reader = hound::WavReader::new(std::io::Cursor::new(&wav))?;
    let spec = reader.spec();
    ensure!(
        spec.channels == 1 && spec.bits_per_sample == 16,
        "Unexpected speech audio format"
    );
    let offset = reader.into_inner().position() as usize;
    let rate_arg = format!("--rate={}", spec.sample_rate);
    let resolved = crate::audio_devices::resolve_linux_output_device(speaker_device);
    if let crate::audio_devices::ResolvedDevice::FallbackToDefault { requested } = &resolved {
        eprintln!(
            "[LOCAL SPEECH] Saved speaker \"{requested}\" unavailable; falling back to system default"
        );
    }
    let device_arg = resolved.device_arg().map(|dev| format!("--device={dev}"));
    let mut args = vec![
        "--playback",
        "--raw",
        "--format=s16le",
        "--channels=1",
        rate_arg.as_str(),
        "--latency-msec=75",
        "--client-name=freefall-readback",
    ];
    if let Some(dev) = device_arg.as_deref() {
        args.push(dev);
    }
    pipe("pacat", &args, &wav[offset..]).await?;
    Ok(())
}

#[cfg(any(windows, test))]
const WINDOWS_SPEAK_SCRIPT: &str = concat!(
    "[Console]::InputEncoding = [System.Text.Encoding]::UTF8; ",
    "Add-Type -AssemblyName System.Speech; ",
    "$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; ",
    "try { ",
    "$t = [Console]::In.ReadToEnd(); ",
    "if ($t) { ",
    "$s.Rate = 1; ",
    "if ($t -match '[\\u4e00-\\u9fff]') { ",
    "$voices = $s.GetInstalledVoices() | Where-Object { $_.Enabled } | ForEach-Object { $_.VoiceInfo }; ",
    "$pick = $voices | Where-Object { $_.Culture.Name -eq 'zh-CN' -and $_.Name -match 'Yaoyao|Huihui|Kangkang' } | Select-Object -First 1; ",
    "if (-not $pick) { $pick = $voices | Where-Object { $_.Culture.Name -like 'zh-CN*' } | Select-Object -First 1 }; ",
    "if (-not $pick) { $pick = $voices | Where-Object { $_.Name -match 'Yaoyao|Huihui|Kangkang' -or $_.Culture.Name -like 'zh*' } | Select-Object -First 1 }; ",
    "if ($pick) { try { $s.SelectVoice($pick.Name) } catch {} } ",
    "}; ",
    "$s.Speak($t) ",
    "} ",
    "} finally { $s.Dispose() }"
);

/// Speak a short preview utterance immediately using the local system TTS engine.
pub async fn preview_speak(text: &str) -> Result<()> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let clipped: String = trimmed.chars().take(1000).collect();
    match timeout(Duration::from_secs(30), speak(&clipped, None)).await {
        Ok(res) => res,
        Err(_) => anyhow::bail!("语音试听播报超时"),
    }
}

#[cfg(windows)]
async fn speak(text: &str, _speaker_device: Option<&str>) -> Result<()> {
    // Use Windows' built-in SAPI speech synthesizer via PowerShell, passing
    // UTF-8 label text over stdin so Chinese/Unicode never mojibakes and shell
    // escaping is never needed.
    let shell = crate::options::executable("powershell")
        .or_else(|| crate::options::executable("pwsh"))
        .ok_or_else(|| anyhow::anyhow!("PowerShell required for local speech on Windows"))?;
    let shell_str = shell.to_string_lossy();
    pipe(
        &shell_str,
        &[
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            WINDOWS_SPEAK_SCRIPT,
        ],
        text.as_bytes(),
    )
    .await?;
    Ok(())
}

#[derive(Default)]
struct Labels(Option<(String, Instant)>);

impl Labels {
    fn accept(&mut self, text: &str, now: Instant) -> bool {
        let normalized = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if normalized.is_empty() {
            return false;
        }
        let redraw = self.0.as_ref().is_some_and(|(last, t)| {
            last == &normalized && now.duration_since(*t) < Duration::from_secs(4)
        });
        self.0 = Some((normalized, now));
        !redraw
    }
}

pub struct Readback {
    labels: Labels,
    queue: broadcast::Sender<String>,
    job: JoinHandle<()>,
}

impl Readback {
    pub fn start(speaker_device: Option<String>) -> Self {
        let (queue, mut rx) = broadcast::channel::<String>(4);
        let job = tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(text) => {
                        println!("[LOCAL SPEECH] Reading ink label");
                        match timeout(
                            Duration::from_secs(120),
                            speak(&text, speaker_device.as_deref()),
                        )
                        .await
                        {
                            Ok(Ok(())) => {}
                            Ok(Err(e)) => eprintln!("[LOCAL SPEECH] {e:#}"),
                            Err(_) => eprintln!("[LOCAL SPEECH] Playback timeout"),
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        Self {
            labels: Labels::default(),
            queue,
            job,
        }
    }

    pub fn add(&mut self, text: &str) {
        if self.labels.accept(text, Instant::now()) {
            let _ = self.queue.send(text.chars().take(1000).collect());
        }
    }
}

impl Drop for Readback {
    fn drop(&mut self) {
        self.job.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redraws_extend_the_deduplication_window() {
        let mut labels = Labels::default();
        let start = Instant::now();
        let accepted: Vec<_> = [
            (0, "Farewell"),
            (1, "  farewell "),
            (3, "FAREWELL"),
            (8, "Farewell"),
            (9, "Done"),
        ]
        .into_iter()
        .filter(|(t, s)| labels.accept(s, start + Duration::from_secs(*t)))
        .map(|(_, s)| s)
        .collect();
        assert_eq!(accepted, ["Farewell", "Farewell", "Done"]);
    }

    #[test]
    fn windows_sapi_script_sets_utf8_stdin_encoding_first() {
        assert!(WINDOWS_SPEAK_SCRIPT.starts_with(
            "[Console]::InputEncoding = [System.Text.Encoding]::UTF8;"
        ));
        assert!(WINDOWS_SPEAK_SCRIPT.contains("System.Speech.Synthesis.SpeechSynthesizer"));
        assert!(WINDOWS_SPEAK_SCRIPT.contains("$s.Rate = 1;"));
        assert!(WINDOWS_SPEAK_SCRIPT.contains("zh-CN"));
        assert!(WINDOWS_SPEAK_SCRIPT.contains("Huihui"));
        assert!(WINDOWS_SPEAK_SCRIPT.contains("Yaoyao"));
        assert!(WINDOWS_SPEAK_SCRIPT.contains("Kangkang"));
    }

    #[tokio::test]
    async fn preview_speak_empty_text_is_noop() {
        preview_speak("   ").await.unwrap();
    }
}
