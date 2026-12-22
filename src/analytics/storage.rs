use super::protocol::QueuedEvent;
use crate::persistence::{delete_json_key, json_key_exists, load_json_key, save_json_key};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

/// Named for the ID it once held; kept so sent milestones carry over.
const MILESTONES_KEY: &str = "analytics_ids";
const LEGACY_ID_KEY: &str = "analytics_installation_id";
const QUEUE_KEY: &str = "analytics_queue_v1";

/// The once-only milestones already sent, kept on this device. No identifier is
/// stored here: the only one ever sent is made fresh for each session.
#[derive(Default, Deserialize)]
struct SavedMilestones {
    /// The permanent ID older builds kept. Read only so it can be erased.
    #[serde(default)]
    id: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    milestones: BTreeSet<String>,
}

#[derive(Deserialize)]
struct SavedQueue {
    endpoint: String,
    events: VecDeque<QueuedEvent>,
}

/// Load the sent milestones, erasing the permanent ID older builds stored.
pub(super) fn load_milestones(game: &str) -> BTreeSet<String> {
    if json_key_exists(game, LEGACY_ID_KEY) {
        if let Err(error) = delete_json_key(game, LEGACY_ID_KEY) {
            macroquad::logging::warn!("Could not erase the old analytics ID: {}", error);
        }
    }
    let saved = load_json_key::<SavedMilestones>(game, MILESTONES_KEY).unwrap_or_default();
    if saved.id.is_some() {
        save_milestones(game, &saved.milestones);
    }
    saved.milestones
}

pub(super) fn save_milestones(game: &str, milestones: &BTreeSet<String>) {
    let saved = serde_json::json!({ "milestones": milestones });
    if let Err(error) = save_json_key(game, MILESTONES_KEY, &saved) {
        macroquad::logging::warn!("Could not save analytics milestones: {}", error);
    }
}

pub(super) fn load_queue(game: &str, endpoint: &str) -> VecDeque<QueuedEvent> {
    load_json_key::<SavedQueue>(game, QUEUE_KEY)
        .ok()
        .filter(|saved| saved.endpoint == endpoint)
        .map(|saved| saved.events)
        .unwrap_or_default()
}

pub(super) fn save_queue(game: &str, endpoint: &str, queue: &VecDeque<QueuedEvent>) {
    #[derive(Serialize)]
    struct RetainedQueue<'a> {
        endpoint: &'a str,
        events: Vec<&'a QueuedEvent>,
    }

    let events: Vec<_> = queue
        .iter()
        .filter(|entry| entry.event.event.is_retained())
        .collect();
    let result = if events.is_empty() {
        delete_json_key(game, QUEUE_KEY)
    } else {
        save_json_key(game, QUEUE_KEY, &RetainedQueue { endpoint, events })
    };
    if let Err(error) = result {
        macroquad::logging::warn!("Could not save analytics queue: {}", error);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn random_id() -> Option<String> {
    let mut bytes = [0; 16];
    getrandom::getrandom(&mut bytes).ok()?;
    Some(format!("{:032x}", u128::from_be_bytes(bytes)))
}

#[cfg(target_arch = "wasm32")]
pub(super) fn random_id() -> Option<String> {
    use sapp_jsutils::JsObject;

    extern "C" {
        fn analytics_random_id() -> JsObject;
    }

    let mut id = String::new();
    unsafe { analytics_random_id() }.to_string(&mut id);
    (id.len() == 32 && super::protocol::identifier(&id, 32)).then_some(id)
}
