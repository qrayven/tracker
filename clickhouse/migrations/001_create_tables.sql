CREATE DATABASE IF NOT EXISTS tracker;

CREATE TABLE IF NOT EXISTS tracker.packages (
    network String,
    package_name String,
    package_id String,
    version UInt32,
    published_at DateTime64(3),
    ingest_ts DateTime DEFAULT now()
) ENGINE = ReplacingMergeTree
ORDER BY
    (network, package_name, version);

CREATE TABLE IF NOT EXISTS tracker.identities_raw (
    network String,
    package_version UInt32,
    object_id String,
    owner String,
    created_at DateTime64(3),
    updated_at DateTime64(3),
    deleted UInt8,
    deleted_did UInt8,
    legacy_id Nullable(String),
    controller_count UInt16,
    controllers Array(String),
    multi_controller UInt8,
    domain_linkage UInt8,
    also_known UInt16,
    doc_size_bytes UInt32,
    doc_features JSON,
    ingest_ts DateTime DEFAULT now()
) ENGINE = MergeTree PARTITION BY toYYYYMM(created_at)
ORDER BY
    (network, created_at, object_id);

CREATE TABLE IF NOT EXISTS tracker.identities_daily (
    network String,
    package_version UInt32,
    day Date,
    new_identities UInt64,
    deleted_identities UInt64,
    features_domain_linkage UInt64,
    features_multi_controller UInt64,
    features_also_known UInt64
) ENGINE = ReplacingMergeTree
ORDER BY
    (network, package_version, day);

CREATE MATERIALIZED VIEW IF NOT EXISTS tracker.mv_identities_daily TO tracker.identities_daily AS
SELECT
    network,
    package_version,
    toDate(created_at) AS day,
    count() AS new_identities,
    sum(deleted) AS deleted_identities,
    sum(domain_linkage) AS features_domain_linkage,
    sum(multi_controller) AS features_multi_controller,
    sum(if(also_known > 0, 1, 0)) AS features_also_known
FROM
    tracker.identities_raw
GROUP BY
    network,
    package_version,
    day;

CREATE TABLE IF NOT EXISTS tracker.federations_raw (
    network String,
    package_version UInt32,
    federation_id String,
    owner String,
    created_at DateTime64(3),
    root_authority_count UInt16,
    property_count UInt16,
    attester_count UInt32,
    accreditor_count UInt32,
    activity_count UInt64,
    last_activity_at DateTime64(3),
    active UInt8,
    ingest_ts DateTime DEFAULT now()
) ENGINE = MergeTree PARTITION BY toYYYYMM(created_at)
ORDER BY
    (network, created_at, federation_id);

CREATE TABLE IF NOT EXISTS tracker.federations_daily (
    network String,
    package_version UInt32,
    day Date,
    new_federations UInt64,
    total_activity UInt64,
    active UInt64,
    inactive UInt64
) ENGINE = ReplacingMergeTree
ORDER BY
    (network, package_version, day);

CREATE MATERIALIZED VIEW IF NOT EXISTS tracker.mv_federations_daily TO tracker.federations_daily AS
SELECT
    network,
    package_version,
    toDate(created_at) AS day,
    count() AS new_federations,
    sum(activity_count) AS total_activity,
    sum(toUInt64(federations_raw.active)) AS active,
    sum(toUInt64(if(federations_raw.active = 0, 1, 0))) AS inactive
FROM
    tracker.federations_raw AS federations_raw
GROUP BY
    network,
    package_version,
    day;

CREATE TABLE IF NOT EXISTS tracker.notarizations_raw (
    network String,
    package_version UInt32,
    notarization_id String,
    owner String,
    method LowCardinality(String),
    created_at DateTime64(3),
    last_state_change_at DateTime64(3),
    state_version_count UInt32,
    metadata_bytes UInt32,
    state_bytes UInt32,
    destroyed UInt8,
    ingest_ts DateTime DEFAULT now()
) ENGINE = MergeTree PARTITION BY toYYYYMM(created_at)
ORDER BY
    (network, created_at, notarization_id);

CREATE TABLE IF NOT EXISTS tracker.notarizations_daily (
    network String,
    package_version UInt32,
    day Date,
    new_notarizations UInt64,
    destroyed UInt64,
    locked UInt64,
    dynamic UInt64,
    metadata_bytes_total UInt64
) ENGINE = ReplacingMergeTree
ORDER BY
    (network, package_version, day);

CREATE MATERIALIZED VIEW IF NOT EXISTS tracker.mv_notarizations_daily TO tracker.notarizations_daily AS
SELECT
    network,
    package_version,
    toDate(created_at) AS day,
    count() AS new_notarizations,
    sum(destroyed) AS destroyed,
    sum(if(method = 'locked', 1, 0)) AS locked,
    sum(if(method = 'dynamic', 1, 0)) AS dynamic,
    sum(metadata_bytes) AS metadata_bytes_total
FROM
    tracker.notarizations_raw
GROUP BY
    network,
    package_version,
    day;

CREATE TABLE IF NOT EXISTS tracker.address_activity_raw (
    network String,
    address String,
    ts DateTime64(3),
    tx_count UInt32,
    gas_used Float64
) ENGINE = MergeTree PARTITION BY toYYYYMM(ts)
ORDER BY
    (network, address, ts);

CREATE TABLE IF NOT EXISTS tracker.address_activity_daily (
    network String,
    address String,
    day Date,
    tx_count UInt64,
    tx_max UInt64,
    gas_total Float64,
    gas_max Float64
) ENGINE = SummingMergeTree
ORDER BY
    (network, address, day);

CREATE MATERIALIZED VIEW IF NOT EXISTS tracker.mv_address_activity_daily TO tracker.address_activity_daily AS
SELECT
    network,
    address,
    toDate(ts) AS day,
    sum(address_activity_raw.tx_count) AS tx_count,
    max(address_activity_raw.tx_count) AS tx_max,
    sum(address_activity_raw.gas_used) AS gas_total,
    max(address_activity_raw.gas_used) AS gas_max
FROM
    tracker.address_activity_raw AS address_activity_raw
GROUP BY
    network,
    address,
    day;
