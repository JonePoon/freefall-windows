//! Mechanically enforceable documentation & repository governance contracts
//! (derived from poteto-engineering-governance Job 1: replace prose claims with executable tests).

use clap::Parser;
use landdive::{
    config::ConfigFile,
    llm::{PROVIDER_PRESETS, STT_PRESETS, config::{find_preset, find_stt_preset}},
    options::Options,
};

#[test]
fn readme_preset_table_matches_code_presets_exactly() {
    let readme = include_str!("../README.md");
    for preset in PROVIDER_PRESETS {
        let needle = format!("| `{}` |", preset.id);
        assert!(
            readme.contains(&needle),
            "README.md is missing documented preset row for `{}`",
            preset.id
        );
        if !preset.base_url.is_empty() {
            assert!(
                readme.contains(preset.base_url),
                "README.md preset `{}` base_url drifted from code `{}`",
                preset.id,
                preset.base_url
            );
        }
        if !preset.default_model.is_empty() {
            assert!(
                readme.contains(preset.default_model),
                "README.md preset `{}` default_model drifted from code `{}`",
                preset.id,
                preset.default_model
            );
        }
        if !preset.api_key_env.is_empty() {
            assert!(
                readme.contains(preset.api_key_env),
                "README.md preset `{}` api_key_env drifted from code `{}`",
                preset.id,
                preset.api_key_env
            );
        }
        assert!(find_preset(preset.id).is_some());
    }
}

#[test]
fn readme_toml_config_example_parses_and_validates_cleanly() {
    let readme = include_str!("../README.md");
    let start = readme
        .find("```toml\n")
        .or_else(|| readme.find("```toml\r\n"))
        .expect("README.md must contain a ```toml config example");
    let after = &readme[start + "```toml".len()..];
    let body_start = after.find('\n').expect("toml fence newline") + 1;
    let body = &after[body_start..];
    let end = body.find("```").expect("closing toml fence");
    let toml_block = &body[..end];

    let parsed = ConfigFile::parse_str(toml_block, std::path::Path::new("config.toml"))
        .unwrap_or_else(|e| panic!("README.md TOML example failed to parse: {e:#}\n{toml_block}"));
    parsed
        .validate()
        .unwrap_or_else(|e| panic!("README.md TOML example failed validate(): {e:#}"));
    assert!(parsed.llm.is_some(), "README TOML example must include [llm]");
    assert!(parsed.stt.is_some(), "README TOML example must include [stt]");
}

#[test]
fn documented_cli_flags_are_all_accepted_by_options_parser() {
    let cases: &[&[&str]] = &[
        &["landdive", "--provider", "openai-compatible"],
        &["landdive", "--provider", "anthropic"],
        &["landdive", "--provider", "gemini"],
        &["landdive", "--provider", "skydive"],
        &["landdive", "--llm-preset", "qwen"],
        &["landdive", "--llm-preset", "ollama"],
        &[
            "landdive",
            "--llm-base-url",
            "http://127.0.0.1:11434/v1",
            "--llm-model",
            "qwen2.5vl:7b",
            "--llm-api-key-env",
            "LANDDIVE_LLM_API_KEY",
            "--agent-mode",
            "guide",
            "--no-uia",
            "--no-instant",
            "--max-steps",
            "15",
            "--no-confirm-dangerous",
            "--grounder-base-url",
            "http://127.0.0.1:11434/v1",
            "--grounder-model",
            "qwen2.5vl:7b",
        ],
        &[
            "landdive",
            "--stt-backend",
            "windows-native",
            "--stt-preset",
            "windows-native",
        ],
        &[
            "landdive",
            "--stt-preset",
            "whisper-local",
            "--stt-base-url",
            "http://127.0.0.1:8178/v1",
            "--stt-model",
            "whisper-1",
            "--stt-language",
            "zh",
        ],
        &["landdive", "--probe"],
        &["landdive", "--doctor"],
        &["landdive", "--demo"],
    ];
    for args in cases {
        let opts = Options::try_parse_from(*args)
            .unwrap_or_else(|e| panic!("Documented CLI args {args:?} failed to parse: {e}"));
        opts.validate()
            .unwrap_or_else(|e| panic!("Documented CLI args {args:?} failed validate(): {e:#}"));
    }
}

#[test]
fn stt_presets_all_resolve_and_validate() {
    assert!(STT_PRESETS.len() >= 5);
    for preset in STT_PRESETS {
        assert!(find_stt_preset(preset.id).is_some());
        let mut cfg = landdive::llm::SttConfig::default();
        cfg.apply_preset(preset.id);
        cfg.validate()
            .unwrap_or_else(|e| panic!("STT preset `{}` failed validate: {e:#}", preset.id));
    }
}

#[test]
fn repository_docs_contain_no_leaked_live_api_keys() {
    let docs = [
        ("README.md", include_str!("../README.md")),
        ("CHANGELOG.md", include_str!("../CHANGELOG.md")),
        ("docs/architecture.md", include_str!("../docs/architecture.md")),
        ("docs/providers.md", include_str!("../docs/providers.md")),
        ("docs/windows-guide.md", include_str!("../docs/windows-guide.md")),
    ];
    for (name, content) in docs {
        for word in content.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))) {
            let looks_like_live_secret = (word.starts_with("nvapi-") && word.len() >= 24)
                || (word.starts_with("sk-proj-") && word.len() >= 24)
                || (word.starts_with("sk-ant-") && word.len() >= 24);
            assert!(
                !looks_like_live_secret,
                "Possible live API key leaked in {name}: prefix={}",
                &word[..word.len().min(10)]
            );
        }
    }
}
