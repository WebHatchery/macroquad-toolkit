use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalyticsEventName {
    SessionStarted,
    SessionHeartbeat,
    Milestone,
    DemoCompleted,
    FullGameClicked,
    GameCompleted,
    SessionEnded,
    RunStarted,
    RunEnded,
}

impl AnalyticsEventName {
    pub(super) fn is_retained(self) -> bool {
        !matches!(self, Self::SessionStarted | Self::SessionHeartbeat)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct BuildTags {
    pub version: String,
    pub platform: String,
    pub source: String,
}

#[derive(Serialize, Deserialize)]
pub(super) struct QueuedEvent {
    pub tags: BuildTags,
    pub event: Event,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Event {
    pub event_id: String,
    pub installation_id: String,
    pub session_id: String,
    pub event: AnalyticsEventName,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    pub active_seconds: u64,
    pub session_elapsed_seconds: u64,
}

#[derive(Serialize)]
pub(super) struct EventBatch<'a> {
    pub schema_version: u8,
    pub game: &'a str,
    #[serde(flatten)]
    pub tags: &'a BuildTags,
    pub events: Vec<&'a Event>,
}

#[derive(Deserialize)]
pub(super) struct IngestEnvelope {
    pub success: bool,
}

pub(super) fn identifier(value: &str, limit: usize) -> bool {
    value.len() <= limit
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// Validate a structured run report against the Hatchery Signals v1 intake rules.
/// Reports should use catalogue IDs, numbers and flags.
pub fn validate_run_report(data: &Value) -> Result<(), String> {
    let Some(object) = data.as_object() else {
        return Err("Analytics run report must be an object".into());
    };
    validate_object(object, true)?;
    if data.to_string().len() > 8192 {
        return Err("Analytics run report exceeds 8192 bytes".into());
    }
    Ok(())
}

fn validate_object(object: &Map<String, Value>, allow_nested: bool) -> Result<(), String> {
    if object.len() > 160 {
        return Err("Analytics run report objects may contain up to 160 keys".into());
    }
    for (key, value) in object {
        // PHP decodes canonical integer keys to integers, which intake rejects.
        let integer_key = key
            .parse::<i64>()
            .is_ok_and(|number| number.to_string() == *key);
        if integer_key
            || key.is_empty()
            || key.len() > 64
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err("Analytics run report keys must use snake_case".into());
        }
        match value {
            Value::Object(map) if allow_nested => validate_object(map, false)?,
            Value::Array(list) if allow_nested && list.len() <= 64 => {
                for item in list {
                    validate_scalar(item)?;
                }
            }
            Value::Array(_) if allow_nested => {
                return Err("Analytics run report lists may contain up to 64 items".into());
            }
            _ => validate_scalar(value)?,
        }
    }
    Ok(())
}

fn validate_scalar(value: &Value) -> Result<(), String> {
    match value {
        Value::Bool(_) | Value::Number(_) => Ok(()),
        Value::String(value) if identifier(value, 100) => Ok(()),
        _ => Err("Analytics run report values must be IDs, numbers or flags".into()),
    }
}
