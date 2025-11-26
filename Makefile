.PHONY: clickhouse-start clickhouse-stop clickhouse-restart clickhouse-status grafana-start grafana-stop grafana-restart grafana-status

clickhouse-start:
	docker run -d --name tracker-clickhouse -p 8123:8123 -v $(PWD)/clickhouse_data:/var/lib/clickhouse clickhouse/clickhouse-server:25.1.10.10

clickhouse-stop:
	docker stop tracker-clickhouse
	docker rm tracker-clickhouse

clickhouse-restart:
	make clickhouse-stop
	make clickhouse-start

clickhouse-status:
	docker ps | grep tracker-clickhouse

grafana-start:
	docker run -d --name tracker-grafana -p 3000:3000 -v $(PWD)/grafana_data:/var/lib/grafana grafana/grafana:10.2.0

grafana-stop:
	docker stop tracker-grafana
	docker rm tracker-grafana

grafana-restart:
	make grafana-stop
	make grafana-start

grafana-status:
	docker ps | grep tracker-grafana
