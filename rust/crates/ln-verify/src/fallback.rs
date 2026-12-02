use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::crash_recorder::record_crash_fixture;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FallbackMode {
    Strict,
    Off,
}

impl FallbackMode {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "off" => Self::Off,
            _ => Self::Strict,
        }
    }

    pub fn from_env_or_arg(cli_arg: Option<&str>) -> Self {
        if let Some(arg) = cli_arg {
            return Self::from_str(arg);
        }
        if let Ok(env_val) = std::env::var("LN_FALLBACK_MODE") {
            return Self::from_str(&env_val);
        }
        Self::Strict
    }
}

impl std::str::FromStr for FallbackMode {
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::from_str(s))
    }
}

#[derive(Error, Debug)]
pub enum VerifyError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JVM class parse error: {0}")]
    ClassParse(String),

    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Strict fallback blocked. Saved fixture to {0}")]
    StrictFallbackBlocked(PathBuf),

    #[error("{0}")]
    General(String),
}

/// Executes an operation and records a sanitized crash fixture on failure when `mode == FallbackMode::Strict`.
pub fn run_with_fallback<T, F>(
    mode: FallbackMode,
    bde: &str,
    method: &str,
    bde_mode: &str,
    request_xml: &str,
    custom_crash_dir: Option<&Path>,
    operation: F,
) -> Result<T, VerifyError>
where
    F: FnOnce() -> Result<T, String>,
{
    match operation() {
        Ok(val) => Ok(val),
        Err(err_msg) => match mode {
            FallbackMode::Off => Err(VerifyError::General(err_msg)),
            FallbackMode::Strict => {
                let fixture_path = record_crash_fixture(
                    bde,
                    method,
                    bde_mode,
                    request_xml,
                    None,
                    None,
                    "",
                    &err_msg,
                    custom_crash_dir,
                )?;
                Err(VerifyError::StrictFallbackBlocked(fixture_path))
            }
        },
    }
}
