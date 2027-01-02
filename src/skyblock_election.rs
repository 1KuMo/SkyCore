//! Public Hypixel election data, refreshed outside the client thread.
use serde_json::Value;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const REFRESH: Duration = Duration::from_secs(300);
const RETRY: Duration = Duration::from_secs(30);
static CACHE: Mutex<Cache> = Mutex::new(Cache {
    response: None,
    requested: None,
});

struct Cache {
    response: Option<(Instant, Arc<Value>)>,
    requested: Option<Instant>,
}

pub(super) fn cached() -> Option<Arc<Value>> {
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, response)) = &cache.response
        && at.elapsed() < REFRESH
    {
        return Some(response.clone());
    }
    if cache.requested.is_none_or(|at| at.elapsed() >= RETRY) {
        cache.requested = Some(Instant::now());
        let _ = std::thread::Builder::new()
            .name("skycore-election".into())
            .spawn(|| {
                if let Ok(response) = crate::party_finder::get_json(
                    "https://api.hypixel.net/v2/resources/skyblock/election",
                    256 * 1024,
                ) && response["success"] == true
                    && response["mayor"]["name"].is_string()
                {
                    CACHE.lock().unwrap().response = Some((Instant::now(), Arc::new(response)));
                }
            });
    }
    cache
        .response
        .as_ref()
        .filter(|(at, _)| at.elapsed() < 2 * REFRESH)
        .map(|(_, response)| response.clone())
}
