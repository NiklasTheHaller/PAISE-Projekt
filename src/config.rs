use std::fmt;

const DEFAULT_HOST: &str = "0.0.0.0";
const DEFAULT_PORT: u16 = 8000;
const DEFAULT_LOG_LEVEL: &str = "info";
const DEFAULT_MAX_CONCURRENT_REQUESTS: usize = 16;
const DEFAULT_GEMINI_MODEL: &str = "gemini-3.5-flash-lite";
const DEFAULT_GEMINI_API_BASE_URL: &str = "https://generativelanguage.googleapis.com";
const DEFAULT_GEMINI_TIMEOUT_SECS: u64 = 15;

/// Errors raised when loading or validating application configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    InvalidValue {
        key: &'static str,
        value: String,
        reason: &'static str,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue { key, value, reason } => {
                write!(f, "invalid config for {key} ({value:?}): {reason}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// Runtime configuration loaded from environment variables.
#[derive(Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub log_level: String,
    pub max_concurrent_requests: usize,
    pub gemini_api_key: Option<String>,
    pub gemini_model: String,
    pub gemini_api_base_url: String,
    pub gemini_timeout_secs: u64,
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let redacted_key = if self.gemini_api_key.is_some() {
            Some("[REDACTED]")
        } else {
            None
        };
        f.debug_struct("AppConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("log_level", &self.log_level)
            .field("max_concurrent_requests", &self.max_concurrent_requests)
            .field("gemini_api_key", &redacted_key)
            .field("gemini_model", &self.gemini_model)
            .field("gemini_api_base_url", &self.gemini_api_base_url)
            .field("gemini_timeout_secs", &self.gemini_timeout_secs)
            .finish()
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            host: DEFAULT_HOST.to_string(),
            port: DEFAULT_PORT,
            log_level: DEFAULT_LOG_LEVEL.to_string(),
            max_concurrent_requests: DEFAULT_MAX_CONCURRENT_REQUESTS,
            gemini_api_key: None,
            gemini_model: DEFAULT_GEMINI_MODEL.to_string(),
            gemini_api_base_url: DEFAULT_GEMINI_API_BASE_URL.to_string(),
            gemini_timeout_secs: DEFAULT_GEMINI_TIMEOUT_SECS,
        }
    }
}

impl AppConfig {
    /// Loads configuration from process environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Loads configuration using a custom key-lookup function (testable without mutating process env).
    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let mut cfg = Self::default();

        if let Some(host) = non_empty(lookup("HOST")) {
            cfg.host = host;
        }
        if let Some(raw_port) = non_empty(lookup("PORT")) {
            cfg.port = raw_port
                .parse::<u16>()
                .map_err(|_| ConfigError::InvalidValue {
                    key: "PORT",
                    value: raw_port,
                    reason: "must be a valid TCP port (0..=65535)",
                })?;
        }
        if let Some(log_level) = non_empty(lookup("LOG_LEVEL")) {
            cfg.log_level = log_level;
        }
        if let Some(raw_max) = non_empty(lookup("MAX_CONCURRENT_REQUESTS")) {
            let parsed = raw_max
                .parse::<usize>()
                .map_err(|_| ConfigError::InvalidValue {
                    key: "MAX_CONCURRENT_REQUESTS",
                    value: raw_max.clone(),
                    reason: "must be a positive integer",
                })?;
            if parsed < 1 {
                return Err(ConfigError::InvalidValue {
                    key: "MAX_CONCURRENT_REQUESTS",
                    value: raw_max,
                    reason: "must be >= 1",
                });
            }
            cfg.max_concurrent_requests = parsed;
        }
        cfg.gemini_api_key = non_empty(lookup("GEMINI_API_KEY"));
        if let Some(model) = non_empty(lookup("GEMINI_MODEL")) {
            cfg.gemini_model = model;
        }
        if let Some(base_url) = non_empty(lookup("GEMINI_API_BASE_URL")) {
            let trimmed = base_url.trim_end_matches('/').to_string();
            if !trimmed.is_empty() {
                cfg.gemini_api_base_url = trimmed;
            }
        }
        if let Some(raw_timeout) = non_empty(lookup("GEMINI_TIMEOUT_SECS")) {
            let parsed = raw_timeout
                .parse::<u64>()
                .map_err(|_| ConfigError::InvalidValue {
                    key: "GEMINI_TIMEOUT_SECS",
                    value: raw_timeout.clone(),
                    reason: "must be a positive integer",
                })?;
            if parsed < 1 {
                return Err(ConfigError::InvalidValue {
                    key: "GEMINI_TIMEOUT_SECS",
                    value: raw_timeout,
                    reason: "must be >= 1",
                });
            }
            cfg.gemini_timeout_secs = parsed;
        }

        Ok(cfg)
    }

    /// Returns true when a Gemini API key is configured for Stage 2 fallback.
    pub fn llm_fallback_configured(&self) -> bool {
        self.gemini_api_key.is_some()
    }

    /// Returns the socket address string to bind the HTTP listener to.
    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup_from(pairs: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<&'static str, &'static str> = pairs.iter().copied().collect();
        move |key| map.get(key).map(|v| (*v).to_string())
    }

    #[test]
    fn defaults_are_applied_when_env_is_empty() {
        let cfg = AppConfig::from_lookup(lookup_from(&[])).expect("default config should succeed");
        assert_eq!(cfg.host, "0.0.0.0");
        assert_eq!(cfg.port, 8000);
        assert_eq!(cfg.log_level, "info");
        assert_eq!(cfg.max_concurrent_requests, 16);
        assert_eq!(cfg.gemini_api_key, None);
        assert_eq!(cfg.gemini_model, "gemini-3.5-flash-lite");
        assert_eq!(
            cfg.gemini_api_base_url,
            "https://generativelanguage.googleapis.com"
        );
        assert_eq!(cfg.gemini_timeout_secs, 15);
        assert!(!cfg.llm_fallback_configured());
        assert_eq!(cfg.bind_addr(), "0.0.0.0:8000");
    }

    #[test]
    fn custom_env_overrides_defaults() {
        let cfg = AppConfig::from_lookup(lookup_from(&[
            ("HOST", "127.0.0.1"),
            ("PORT", "9090"),
            ("LOG_LEVEL", "debug"),
            ("MAX_CONCURRENT_REQUESTS", "32"),
            ("GEMINI_API_KEY", "  AIza-test-key  "),
            ("GEMINI_MODEL", "gemini-3.8-flash"),
            ("GEMINI_API_BASE_URL", "https://example.invalid/"),
            ("GEMINI_TIMEOUT_SECS", "20"),
        ]))
        .expect("valid overrides should parse");

        assert_eq!(cfg.host, "127.0.0.1");
        assert_eq!(cfg.port, 9090);
        assert_eq!(cfg.log_level, "debug");
        assert_eq!(cfg.max_concurrent_requests, 32);
        assert_eq!(cfg.gemini_api_key.as_deref(), Some("AIza-test-key"));
        assert_eq!(cfg.gemini_model, "gemini-3.8-flash");
        assert_eq!(cfg.gemini_api_base_url, "https://example.invalid");
        assert_eq!(cfg.gemini_timeout_secs, 20);
        assert!(cfg.llm_fallback_configured());
        assert_eq!(cfg.bind_addr(), "127.0.0.1:9090");
    }

    #[test]
    fn whitespace_only_api_key_is_treated_as_none() {
        let cfg = AppConfig::from_lookup(lookup_from(&[("GEMINI_API_KEY", "   \t  ")]))
            .expect("whitespace API key should be ignored");
        assert_eq!(cfg.gemini_api_key, None);
        assert!(!cfg.llm_fallback_configured());
    }

    #[test]
    fn invalid_numeric_values_return_config_error() {
        let bad_port = AppConfig::from_lookup(lookup_from(&[("PORT", "not-a-port")]));
        assert!(matches!(
            bad_port,
            Err(ConfigError::InvalidValue { key: "PORT", .. })
        ));

        let zero_concurrency =
            AppConfig::from_lookup(lookup_from(&[("MAX_CONCURRENT_REQUESTS", "0")]));
        assert!(matches!(
            zero_concurrency,
            Err(ConfigError::InvalidValue {
                key: "MAX_CONCURRENT_REQUESTS",
                ..
            })
        ));

        let zero_timeout = AppConfig::from_lookup(lookup_from(&[("GEMINI_TIMEOUT_SECS", "0")]));
        assert!(matches!(
            zero_timeout,
            Err(ConfigError::InvalidValue {
                key: "GEMINI_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn debug_output_redacts_gemini_api_key() {
        let cfg = AppConfig {
            gemini_api_key: Some("super-secret-api-key-123".to_string()),
            ..AppConfig::default()
        };
        let rendered = format!("{cfg:?}");
        assert!(!rendered.contains("super-secret-api-key-123"));
        assert!(rendered.contains("[REDACTED]"));
    }
}
