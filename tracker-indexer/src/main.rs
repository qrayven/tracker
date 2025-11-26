mod api;
mod clickhouse;
mod config;
mod pipeline;
mod subscriptions;

use std::path::PathBuf;

use clap::Parser;
use tokio::sync::broadcast;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use crate::api::AppState;
use crate::clickhouse::ClickhouseClient;
use crate::config::{Config, SubscriptionSeed, SubscriptionTargetSeed};
use crate::pipeline::{Pipeline, PipelineHealthHandle};
use crate::subscriptions::{NewSubscription, SubscriptionStore, SubscriptionTarget};

#[derive(Debug, Parser)]
#[command(author, version, about)]
struct Cli {
    /// Path to the YAML configuration file
    #[arg(long, default_value = "config/indexer.yaml")]
    config: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    let cli = Cli::parse();

    let config = Config::load_from_path(&cli.config)?;
    let clickhouse = ClickhouseClient::new(config.clickhouse.clone())?;
    info!(
        clickhouse_url = %config.clickhouse.url,
        clickhouse_db = %config.clickhouse.database,
        "configured ClickHouse endpoint"
    );

    let subscription_store = bootstrap_subscriptions(&config.subscriptions);

    let health = PipelineHealthHandle::default();

    let pipeline = Pipeline::new(
        config.clone(),
        clickhouse.clone(),
        subscription_store.clone(),
        health.clone(),
    );

    let (shutdown_tx, _shutdown_rx) = broadcast::channel(4);

    let pipeline_handle = tokio::spawn({
        let rx = shutdown_tx.subscribe();
        async move { pipeline.run(rx).await }
    });

    let api_handle = tokio::spawn({
        let api_config = config.api.clone();
        let state = AppState {
            subscriptions: subscription_store.clone(),
            health: health.clone(),
        };
        let api_shutdown = shutdown_tx.subscribe();
        async move { api::serve(api_config, state, api_shutdown).await }
    });

    tokio::signal::ctrl_c().await?;
    info!("shutdown signal received");
    let _ = shutdown_tx.send(());

    if let Err(err) = pipeline_handle.await? {
        error!(?err, "pipeline task ended with error");
    }
    if let Err(err) = api_handle.await? {
        error!(?err, "api task ended with error");
    }

    Ok(())
}

fn init_tracing() {
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,tracker_indexer=debug"));
    tracing_subscriber::fmt().with_env_filter(env_filter).init();
}

fn bootstrap_subscriptions(seeds: &[SubscriptionSeed]) -> SubscriptionStore {
    let store = SubscriptionStore::new(Vec::new());
    for seed in seeds {
        let payload = NewSubscription {
            network: seed.network.clone(),
            package: seed.package.clone(),
            module: seed.module.clone(),
            target: match seed.target {
                SubscriptionTargetSeed::Object => SubscriptionTarget::Object,
                SubscriptionTargetSeed::Event => SubscriptionTarget::Event,
            },
            owners: seed.owners.clone(),
            version: seed.version.clone(),
            enabled: Some(seed.enabled),
            id: None,
        };
        store.create(payload);
    }
    store
}
