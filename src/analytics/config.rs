use super::{protocol::identifier, SCHEMA_VERSION};
use serde::Deserialize;

#[derive(Clone)]
pub struct AnalyticsConfig {
    pub endpoint: String,
    pub write_key: String,
    pub game: String,
    pub version: String,
    pub platform: String,
    pub source: String,
    pub heartbeat_seconds: f32,
    pub flush_seconds: f32,
}

impl std::fmt::Debug for AnalyticsConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AnalyticsConfig")
            .field("game", &self.game)
            .field("version", &self.version)
            .field("platform", &self.platform)
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

impl AnalyticsConfig {
    /// Build settings from a single game's Godot-style analytics.json.
    /// Use the endpoint, slug and intake key from the Rust analytics registry.
    pub fn from_json(json: &str, version: &str, source: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Settings {
            schema_version: u8,
            endpoint: String,
            game: String,
            write_key: String,
        }
        let settings: Settings = crate::data_loader::parse_json_labeled("analytics.json", json)?;
        if settings.schema_version != SCHEMA_VERSION {
            return Err("Unsupported analytics.json schema version".into());
        }

        let mut config = Self::web(
            settings.endpoint,
            settings.write_key,
            settings.game,
            version,
            source,
        );
        if !cfg!(target_arch = "wasm32") {
            config.platform = std::env::consts::OS.to_owned();
        }
        config.validate()?;
        if !config.endpoint.starts_with("https://") {
            return Err("analytics.json endpoint must use HTTPS".into());
        }
        Ok(config)
    }

    pub fn web(
        endpoint: impl Into<String>,
        write_key: impl Into<String>,
        game: impl Into<String>,
        version: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        Self {
            endpoint: endpoint.into(),
            write_key: write_key.into(),
            game: game.into(),
            version: version.into(),
            platform: "web".to_owned(),
            source: source.into(),
            heartbeat_seconds: 60.0,
            flush_seconds: 30.0,
        }
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        for (name, value, limit) in [
            ("game", self.game.as_str(), 80),
            ("version", self.version.as_str(), 40),
            ("platform", self.platform.as_str(), 24),
            ("source", self.source.as_str(), 40),
        ] {
            if value.is_empty() || !identifier(value, limit) || matches!(value, "." | "..") {
                return Err(format!("Invalid analytics {name}"));
            }
        }
        if self.write_key.is_empty() || !self.write_key.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err("Invalid analytics intake key".into());
        }
        let Some((scheme, target)) = self.endpoint.split_once("://") else {
            return Err("Invalid analytics endpoint".into());
        };
        if !matches!(scheme, "http" | "https")
            || target.split(['/', '?', '#']).next() == Some("")
            || self.endpoint.bytes().any(|byte| byte.is_ascii_whitespace())
        {
            return Err("Invalid analytics endpoint".into());
        }
        Ok(())
    }
}
