//! Native multi-LLM visual desktop agent, protocol clients, safety guardrails, and STT.
pub mod agent;
pub mod client;
pub mod config;
pub mod prompt;
pub mod safety;
pub mod stt;

pub use config::{
    AgentMode, LlmConfig, LlmProviderKind, PROVIDER_PRESETS, ProviderPreset, SttConfig,
};
