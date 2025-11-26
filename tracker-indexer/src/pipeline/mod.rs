use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Context;
use parking_lot::RwLock;
use serde::Serialize;
use tokio::sync::broadcast;
use tokio::time::sleep;
use tracing::{debug, info};

use crate::clickhouse::ClickhouseClient;
use crate::config::Config;
use crate::subscriptions::SubscriptionStore;

#[derive(Clone, Default)]
pub struct PipelineHealthHandle {
    inner: Arc<RwLock<Vec<NetworkHealth>>>,
}

impl PipelineHealthHandle {
    pub fn snapshot(&self) -> Vec<NetworkHealth> {
        self.inner.read().clone()
    }

    fn update(&self, mut status: Vec<NetworkHealth>) {
        *self.inner.write() = status.drain(..).collect();
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct NetworkHealth {
    pub network: String,
    pub last_checkpoint: u64,
    pub lag_ms: u64,
    pub updated_ms: u64,
}

pub struct Pipeline {
    config: Config,
    clickhouse: ClickhouseClient,
    subscriptions: SubscriptionStore,
    health: PipelineHealthHandle,
}

impl Pipeline {
    pub fn new(
        config: Config,
        clickhouse: ClickhouseClient,
        subscriptions: SubscriptionStore,
        health: PipelineHealthHandle,
    ) -> Self {
        for network in &config.networks {
            for package in &network.package_versions {
                info!(
                    network = %network.name,
                    package = %package.package,
                    version = package.version,
                    ?package.address,
                    "registered package version"
                );
            }
        }
        Self {
            config,
            clickhouse,
            subscriptions,
            health,
        }
    }

    pub async fn run(mut self, mut shutdown: broadcast::Receiver<()>) -> anyhow::Result<()> {
        info!("pipeline starting with {} networks", self.config.networks.len());
        loop {
            tokio::select! {
                _ = shutdown.recv() => {
                    info!("pipeline received shutdown signal");
                    break;
                }
                result = self.poll_once() => {
                    if let Err(error) = result {
                        tracing::error!(?error, "pipeline tick failed");
                    }
                }
            }
        }
        Ok(())
    }

    async fn poll_once(&mut self) -> anyhow::Result<()> {
        let mut statuses = Vec::with_capacity(self.config.networks.len());
        let subscriptions = self.subscriptions.list();
        for network in &self.config.networks {
            // Placeholder: the actual implementation would stream checkpoints, decode Move objects,
            // and flush ClickHouse batches here. We keep the asynchronous structure ready so
            // plugging the real indexer logic later does not require API changes.
            let checkpoint = current_millis() / 1000;
            let lag_ms = 0;
            let active_subscriptions = subscriptions
                .iter()
                .filter(|subscription| {
                    subscription.enabled && subscription.network == network.name
                })
                .count();
            debug!(
                network = %network.name,
                checkpoint_url = %network.checkpoint_url,
                package_versions = network.package_versions.len(),
                active_subscriptions,
                "pipeline tick heartbeat"
            );
            statuses.push(NetworkHealth {
                network: network.name.clone(),
                last_checkpoint: checkpoint,
                lag_ms,
                updated_ms: current_millis(),
            });
        }

        self.health.update(statuses);

        // ping clickhouse once per cycle to confirm reachability
        self.clickhouse
            .ping()
            .await
            .context("ClickHouse ping failed")?;

        sleep(Duration::from_secs(5)).await;
        Ok(())
    }
}

fn current_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

