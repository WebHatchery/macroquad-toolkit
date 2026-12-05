use super::protocol::{identifier, QueuedEvent};
use crate::persistence::{delete_json_key, load_json_key, load_string_key, save_json_key};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

const IDS_KEY: &str = "analytics_ids";
const LEGACY_ID_KEY: &str = "analytics_installation_id";
const QUEUE_KEY: &str = "analytics_queue_v1";

#[derive(Serialize, Deserialize)]
pub(super) struct Installation {
    pub id: String,
    pub milestones: BTreeSet<String>,
}

#[derive(Deserialize)]
struct SavedQueue {
    endpoint: String,
    events: VecDeque<QueuedEvent>,
}

pub(super) fn installation(game: &str) -> Option<Installation> {
    if let Ok(saved) = load_json_key::<Installation>(game, IDS_KEY) {
        if valid_id(&saved.id) {
            return Some(saved);
        }
    }
    let id = load_string_key(game, LEGACY_ID_KEY)
        .ok()
        .filter(|value| valid_id(value))
        .or_else(random_id)?;
    let installation = Installation {
        id,
        milestones: BTreeSet::new(),
    };
    save_installation(game, &installation);
    Some(installation)
}

fn valid_id(value: &str) -> bool {
    !value.is_empty() && identifier(value, 64)
}

pub(super) fn save_installation(game: &str, installation: &Installation) {
    if let Err(error) = save_json_key(game, IDS_KEY, installation) {
        macroquad::logging::warn!("Could not save analytics installation: {}", error);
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
    (id.len() == 32 && valid_id(&id)).then_some(id)
}
