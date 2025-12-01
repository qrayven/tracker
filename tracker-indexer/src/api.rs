use std::net::SocketAddr;

use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode};
use axum::routing::{get, patch};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, Any, CorsLayer};
use tracing::info;
use uuid::Uuid;

use crate::config::ApiConfig;
use crate::pipeline::{NetworkHealth, PipelineHealthHandle};
use crate::subscriptions::{NewSubscription, Subscription, SubscriptionChanges, SubscriptionStore};

#[derive(Clone)]
pub struct AppState {
    pub subscriptions: SubscriptionStore,
    pub health: PipelineHealthHandle,
}

pub async fn serve(
    api_config: ApiConfig,
    state: AppState,
    mut shutdown: broadcast::Receiver<()>,
) -> anyhow::Result<()> {
    let cors_layer = if api_config.cors_origins.iter().any(|origin| origin == "*") {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any)
    } else {
        let header_values = api_config
            .cors_origins
            .iter()
            .filter_map(|origin| HeaderValue::from_str(origin).ok())
            .collect::<Vec<_>>();
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(header_values))
            .allow_methods(AllowMethods::any())
            .allow_headers(AllowHeaders::any())
    };

    let router = Router::new()
        .route("/healthz", get(get_health))
        .route("/subscriptions", get(list_subscriptions).post(create_subscription))
        .route(
            "/subscriptions/:id",
            patch(update_subscription).delete(delete_subscription),
        )
        .with_state(state.clone())
        .layer(cors_layer);

    let listener = tokio::net::TcpListener::bind(api_config.bind).await?;
    info!("api server listening on {}", api_config.bind);
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = shutdown.recv().await;
    })
    .await?;
    Ok(())
}

async fn get_health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        networks: state.health.snapshot(),
    })
}

async fn list_subscriptions(State(state): State<AppState>) -> Json<Vec<Subscription>> {
    Json(state.subscriptions.list())
}

async fn create_subscription(
    State(state): State<AppState>,
    Json(payload): Json<CreateSubscriptionRequest>,
) -> Json<Subscription> {
    let subscription = state.subscriptions.create(payload.into());
    Json(subscription)
}

async fn update_subscription(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateSubscriptionRequest>,
) -> Result<Json<Subscription>, StatusCode> {
    let UpdateSubscriptionRequest {
        owners,
        owners_csv,
        enabled,
        version,
    } = payload;
    let owners_payload = owners.or_else(|| {
        owners_csv.and_then(|csv| {
            let parsed = parse_csv(&csv);
            if parsed.is_empty() {
                None
            } else {
                Some(parsed)
            }
        })
    });
    let version_payload = version.map(|value| normalize_optional_string(Some(value)));
    state
        .subscriptions
        .update(
            id,
            SubscriptionChanges {
                owners: owners_payload,
                enabled,
                version: version_payload,
            },
        )
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn delete_subscription(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Subscription>, StatusCode> {
    state
        .subscriptions
        .delete(id)
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub networks: Vec<NetworkHealth>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSubscriptionRequest {
    pub network: String,
    pub package: String,
    pub module: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub owners: Vec<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub owners_csv: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl From<CreateSubscriptionRequest> for NewSubscription {
    fn from(value: CreateSubscriptionRequest) -> Self {
        let owners = if !value.owners.is_empty() {
            value.owners
        } else if let Some(csv) = value.owners_csv {
            parse_csv(&csv)
        } else {
            Vec::new()
        };
        NewSubscription {
            network: value.network,
            package: value.package,
            module: value.module,
            target: value
                .target
                .and_then(|raw| match raw.as_str() {
                    "object" => Some(crate::subscriptions::SubscriptionTarget::Object),
                    "event" => Some(crate::subscriptions::SubscriptionTarget::Event),
                    _ => None,
                })
                .unwrap_or(crate::subscriptions::SubscriptionTarget::Object),
            owners,
            version: normalize_optional_string(value.version),
            enabled: value.enabled,
            id: None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateSubscriptionRequest {
    #[serde(default)]
    pub owners: Option<Vec<String>>,
    #[serde(default)]
    pub owners_csv: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub version: Option<String>,
}

fn parse_csv(input: &str) -> Vec<String> {
    input
        .split(',')
        .filter_map(|value| {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        })
        .collect()
}

fn normalize_optional_string(input: Option<String>) -> Option<String> {
    input.and_then(|value| {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

