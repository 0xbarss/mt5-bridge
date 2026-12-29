//! Pipe secret resolution and non-revealing warnings.

use crate::error::{Mt5Error, Result};
use std::fs;

pub(crate) const PIPE_SECRET_ENV: &str = "MT5_PIPE_SECRET";
pub(crate) const PIPE_SECRET_FILE_ENV: &str = "MT5_PIPE_SECRET_FILE";
pub(crate) const MIN_PIPE_SECRET_CHARS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SecretSource {
    Explicit,
    Environment,
    File,
    Missing,
}

impl SecretSource {
    fn label(self) -> &'static str {
        match self {
            SecretSource::Explicit => "explicit argument",
            SecretSource::Environment => PIPE_SECRET_ENV,
            SecretSource::File => PIPE_SECRET_FILE_ENV,
            SecretSource::Missing => "environment",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ResolvedSecret {
    pub(crate) value: String,
    pub(crate) source: SecretSource,
}

impl std::fmt::Debug for ResolvedSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolvedSecret")
            .field("value", &"<redacted>")
            .field("source", &self.source)
            .finish()
    }
}

/// Resolve the pipe secret using precedence: explicit argument, environment
/// variable, then secret file path. Warnings never include secret material.
pub(crate) fn resolve_pipe_secret(
    explicit: &str,
    env_secret: Option<&str>,
    env_file: Option<&str>,
) -> Result<ResolvedSecret> {
    let resolved = if !explicit.is_empty() {
        ResolvedSecret {
            value: explicit.to_string(),
            source: SecretSource::Explicit,
        }
    } else if let Some(secret) = env_secret.filter(|value| !value.is_empty()) {
        ResolvedSecret {
            value: secret.to_string(),
            source: SecretSource::Environment,
        }
    } else if let Some(path) = env_file.filter(|path| !path.is_empty()) {
        ResolvedSecret {
            value: read_secret_file(path)?,
            source: SecretSource::File,
        }
    } else {
        ResolvedSecret {
            value: String::new(),
            source: SecretSource::Missing,
        }
    };

    if let Some(warning) = secret_warning(resolved.source, &resolved.value) {
        tracing::warn!("{warning}");
    }
    Ok(resolved)
}

fn read_secret_file(path: &str) -> Result<String> {
    let contents = fs::read_to_string(path).map_err(|err| {
        Mt5Error::ConfigError(format!("failed to read pipe secret file {path:?}: {err}"))
    })?;
    let trimmed = contents.trim();
    if trimmed.contains(['\r', '\n']) {
        return Err(Mt5Error::ConfigError(format!(
            "pipe secret file {path:?} must contain a single secret token"
        )));
    }
    Ok(trimmed.to_string())
}

/// Return a warning for empty or short secrets without including the value.
pub(crate) fn secret_warning(source: SecretSource, secret: &str) -> Option<String> {
    if secret.is_empty() {
        return Some(match source {
            SecretSource::Missing => format!(
                "no pipe secret configured; set {PIPE_SECRET_ENV} or {PIPE_SECRET_FILE_ENV}, or pass a secret explicitly"
            ),
            other => format!(
                "pipe secret from {} is empty; authentication will fail while InpRequireSecret=true",
                other.label()
            ),
        });
    }
    if secret.chars().count() < MIN_PIPE_SECRET_CHARS {
        return Some(format!(
            "pipe secret from {} is shorter than the recommended {MIN_PIPE_SECRET_CHARS} characters; use at least 256 bits of entropy",
            source.label()
        ));
    }
    None
}
