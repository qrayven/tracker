use std::time::Duration;

use anyhow::Context;
use base64::Engine;
use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::{Client, StatusCode};
use serde::Serialize;

use crate::config::ClickhouseConfig;

#[derive(Clone)]
pub struct ClickhouseClient {
    http: Client,
    config: ClickhouseConfig,
}

impl ClickhouseClient {
    pub fn new(config: ClickhouseConfig) -> anyhow::Result<Self> {
        let mut default_headers = HeaderMap::new();
        if let Some(username) = &config.username {
            if let Some(password) = &config.password {
                let auth = format!("{username}:{password}");
                let encoded = base64::engine::general_purpose::STANDARD.encode(auth);
                let mut value = HeaderValue::from_str(&format!("Basic {encoded}"))?;
                value.set_sensitive(true);
                default_headers.insert(reqwest::header::AUTHORIZATION, value);
            }
        }

        let http = Client::builder()
            .default_headers(default_headers)
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()?;

        Ok(Self { http, config })
    }

    #[allow(dead_code)]
    pub async fn insert_json_rows<T: Serialize>(
        &self,
        table: &str,
        rows: &[T],
    ) -> anyhow::Result<()> {
        if rows.is_empty() {
            return Ok(());
        }

        let url = format!(
            "{}/?database={}&query={}",
            self.config.url,
            self.config.database,
            urlencoding::encode(&format!("INSERT INTO {table} FORMAT JSONEachRow"))
        );

        let body = rows
            .iter()
            .map(|row| serde_json::to_string(row))
            .collect::<Result<Vec<_>, _>>()?
            .join("\n");

        let response = self
            .http
            .post(&url)
            .body(body)
            .send()
            .await
            .context("failed to send data to ClickHouse")?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            anyhow::bail!("ClickHouse returned {status}: {text}");
        }

        Ok(())
    }

    pub async fn ping(&self) -> anyhow::Result<()> {
        let url = format!("{}/ping", self.config.url);
        let response = self
            .http
            .get(url)
            .send()
            .await
            .context("failed to ping ClickHouse")?;

        match response.status() {
            StatusCode::OK => Ok(()),
            status => anyhow::bail!("ClickHouse ping failed with status {status}"),
        }
    }

    #[allow(dead_code)]
    pub fn config(&self) -> &ClickhouseConfig {
        &self.config
    }
}

