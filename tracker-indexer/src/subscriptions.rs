use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionTarget {
    Object,
    Event,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Subscription {
    pub id: Uuid,
    pub network: String,
    pub package: String,
    pub module: String,
    pub target: SubscriptionTarget,
    pub owners: Vec<String>,
    pub version: Option<String>,
    pub enabled: bool,
    pub created_ms: u64,
    pub updated_ms: u64,
}

impl Subscription {
    fn new(payload: NewSubscription) -> Self {
        let now = current_millis();
        Self {
            id: payload.id.unwrap_or_else(Uuid::new_v4),
            network: payload.network,
            package: payload.package,
            module: payload.module,
            target: payload.target,
            owners: payload.owners,
            version: payload.version,
            enabled: payload.enabled.unwrap_or(true),
            created_ms: now,
            updated_ms: now,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct NewSubscription {
    pub network: String,
    pub package: String,
    pub module: String,
    #[serde(default = "default_target")]
    pub target: SubscriptionTarget,
    #[serde(default)]
    pub owners: Vec<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(skip)]
    pub id: Option<Uuid>,
}

fn default_target() -> SubscriptionTarget {
    SubscriptionTarget::Object
}

#[derive(Clone, Debug, Deserialize)]
pub struct SubscriptionChanges {
    pub owners: Option<Vec<String>>,
    pub enabled: Option<bool>,
    pub version: Option<Option<String>>,
}

#[derive(Clone, Default)]
pub struct SubscriptionStore {
    inner: Arc<RwLock<HashMap<Uuid, Subscription>>>,
}

impl SubscriptionStore {
    pub fn new(initial: impl IntoIterator<Item = Subscription>) -> Self {
        let map = initial
            .into_iter()
            .map(|sub| (sub.id, sub))
            .collect::<HashMap<_, _>>();
        Self {
            inner: Arc::new(RwLock::new(map)),
        }
    }

    pub fn list(&self) -> Vec<Subscription> {
        self.inner.read().values().cloned().collect()
    }

    pub fn create(&self, payload: NewSubscription) -> Subscription {
        let subscription = Subscription::new(payload);
        self.inner
            .write()
            .insert(subscription.id, subscription.clone());
        subscription
    }

    pub fn update(&self, id: Uuid, changes: SubscriptionChanges) -> Option<Subscription> {
        let mut map = self.inner.write();
        let subscription = map.get_mut(&id)?;
        if let Some(owners) = changes.owners {
            subscription.owners = owners;
        }
        if let Some(enabled) = changes.enabled {
            subscription.enabled = enabled;
        }
        if let Some(version) = changes.version {
            subscription.version = version;
        }
        subscription.updated_ms = current_millis();
        Some(subscription.clone())
    }

    pub fn delete(&self, id: Uuid) -> Option<Subscription> {
        self.inner.write().remove(&id)
    }
}

fn current_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

