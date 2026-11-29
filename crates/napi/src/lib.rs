mod artifacts;
mod background;
mod budget;
mod capture;
mod classify;
mod config;
mod engine;
mod failures;
mod process;
mod state;
mod tools;

pub const API_VERSION: u32 = 5;

#[napi_derive::napi]
pub fn api_version() -> u32 {
    API_VERSION
}

pub use background::{ArtifactPublished, EngineJobHandle, NativeJobOutcome};
pub use classify::{RunnerFailureRule, SandboxAttribution};
pub use engine::{
    Engine, EnvEntry, GlobArgs, GrepArgs, NativeHostOptions, NativeHostRuntime, NativeImage,
    ReadArgs, ToolText,
};
pub use process::{ArtifactInfo, BashArgs, NativeFailure, ProcessArgs, ProcessOutcome};
