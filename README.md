# Tracker Stack

Custom IOTA (Sui fork) tracking stack collecting DID identities, federations (hierarchies), notarizations, and owner-level gas statistics into ClickHouse, with Grafana dashboards and a Rust indexer/REST API for live configuration.

## Components

- `tracker-indexer/`: Rust binary that replays checkpoints, normalizes Move data, ships metrics to ClickHouse, and exposes a REST API for health and subscription management.
- `clickhouse/`: Initialization scripts creating raw tables and daily materialized views for every metric family.
- `grafana/`: Provisioned data sources (`clickhouse`, `indexer_api`) and dashboards (`tracker-overview`, `indexer-configuration`).
- Docker Compose + Makefile helpers for local ClickHouse/Grafana environments.

## Quick Start

1. **Dependencies**: Docker (for ClickHouse & Grafana), Rust toolchain (for the indexer), yarn optional if you extend dashboards manually.
2. **ClickHouse & Grafana**:
   ```bash
   docker compose up -d clickhouse grafana
   # or:
   make clickhouse-start
   make grafana-start
   ```
   The ClickHouse container mounts `clickhouse/migrations` into `/docker-entrypoint-initdb.d`, so the tracker schema is created automatically on first run (wipe `clickhouse_data/` to re-apply migrations).
3. **Indexer**:
   ```bash
   cd tracker-indexer
   cargo run -- --config config/indexer.yaml
   ```
   - The default config expects ClickHouse at `http://localhost:8123` (overridden in YAML).
   - REST API listens on `0.0.0.0:8080` by default for Grafana to call via `host.docker.internal`.
4. **Grafana**:
   - Browse to `http://localhost:3000` (admin/admin).
   - Dashboards appear under folder `Tracker` (`Tracker Overview`, `Indexer Configuration`).

## Grafana Dashboards

### Tracker Overview

Panels driven by ClickHouse, scoped by template vars:
- `Network` (multi select, defaults to All).
- `Owners` (comma separated addresses).
- Package versions for identity, hierarchies, and notarization (populated from `tracker.packages`).

Metrics:
- Total / deleted identities, total federations & notarizations.
- New identities/federations/notarizations per day (time series).
- Identity feature flags (domain linkage, multi-controller, alsoKnownAs, DID deletions).
- Federation activity table + Active vs Inactive pie + average attesters/accreditors.
- Notarizations by method, average metadata size.
- Owner gas & transaction table (totals, averages, max per day).

Daily aggregates come from materialized views, but queries can drop down to raw tables for finer resolution—expect heavier scans when doing so.

### Indexer Configuration

Uses the Infinity data source to hit the indexer REST API:
- `Pipeline Health`: `/healthz` snapshot with checkpoint & lag.
- `Active Subscriptions`: `/subscriptions` table with network/module/target filters.
- `Create Subscription`: POST form (fill in dashboard variables and click “Run Query”). Accepts CSV owner lists.
- `Update Subscription`: PATCH form for toggling owners/version/enabled by UUID.

Pause dashboard refresh before issuing write requests to avoid double submissions.

## REST API

Exposed by `tracker-indexer` (default `0.0.0.0:8080`):

- `GET /healthz` → `{ networks: [{ network, last_checkpoint, lag_ms, updated_ms }] }`
- `GET /subscriptions` → list of subscriptions (each has `id`, `network`, `package`, `module`, `target`, `owners`, `version`, `enabled`, timestamps).
- `POST /subscriptions` → create new filter. Body fields:
  ```json
  {
    "network": "devnet",
    "package": "identity",
    "module": "identity",
    "target": "object",
    "owners": ["0xabc..."],
    "owners_csv": "0xabc...,0xdef...",
    "version": "0",
    "enabled": true
  }
  ```
- `PATCH /subscriptions/{uuid}` → update `owners` (array or CSV), `version`, and/or `enabled`.
- `DELETE /subscriptions/{uuid}` → remove subscription.

## ClickHouse Schema Summary

- `tracker.identities_raw`: per identity object, includes metadata flags, controller lists, and DID feature detection.
- `tracker.identities_daily`: daily aggregates keyed by network & package version.
- `tracker.federations_raw/daily`: federation lifecycle, accreditation counts, activity counters.
- `tracker.notarizations_raw/daily`: locked vs dynamic counts, metadata sizes, destruction tracking.
- `tracker.address_activity_raw/daily`: address-level tx/gas metrics for owner filtering.
- `tracker.packages`: package id/version catalog for Grafana dropdowns.

All tables partition by `toYYYYMM(...)` for cheaper retention management; adjust partitions if you need longer history.

## Development Tips

- `cargo check` from `tracker-indexer/` while editing Rust code.
- `docker compose logs -f clickhouse grafana` to inspect service health.
- Use `tracker-indexer/config/indexer.example.yaml` as a template for production config (pointing at mainnet/devnet/testnet checkpoint endpoints).
- When adding new metrics, extend both the ClickHouse schema (new raw table columns or separate tables) and the Grafana JSON. Provisioned dashboards auto-load changes on startup—run `docker compose restart grafana` to pick up edits.

## Roadmap Ideas

- Plug the actual Move decoding/ClickHouse inserts into `Pipeline::poll_once`.
- Bundle the indexer into Docker Compose with the right networking for the Infinity data source.
- Add integration tests that replay known checkpoints to validate ClickHouse inserts and Grafana panels.

Open PRs welcome! Use issues to discuss schema/dashboard changes before large overhauls. Happy tracking. 🎯


