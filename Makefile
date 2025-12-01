.PHONY: clickhouse-start clickhouse-stop clickhouse-restart clickhouse-status grafana-start grafana-stop grafana-restart grafana-status

clickhouse-start:
	docker run -d --name tracker-clickhouse -p 8123:8123 \
		-v $(PWD)/clickhouse_data:/var/lib/clickhouse \
		-v $(PWD)/clickhouse/migrations:/docker-entrypoint-initdb.d:ro \
		clickhouse/clickhouse-server:25.9

clickhouse-stop:
	docker stop tracker-clickhouse
	docker rm tracker-clickhouse

clickhouse-restart:
	make clickhouse-stop
	make clickhouse-start

clickhouse-status:
	docker ps | grep tracker-clickhouse

grafana-start:
	docker run -d --name tracker-grafana -p 3000:3000 \
		-e GF_INSTALL_PLUGINS=grafana-clickhouse-datasource,yesoreyeram-infinity-datasource \
		-e GF_SECURITY_ADMIN_PASSWORD=admin \
		-v $(PWD)/grafana/provisioning/datasources:/etc/grafana/provisioning/datasources:ro \
		-v $(PWD)/grafana/provisioning/dashboards:/etc/grafana/provisioning/dashboards:ro \
		-v $(PWD)/grafana/dashboards:/etc/grafana/dashboards \
		-v $(PWD)/grafana_data:/var/lib/grafana \
		grafana/grafana:10.2.0

grafana-stop:
	docker stop tracker-grafana
	docker rm tracker-grafana

grafana-restart:
	make grafana-stop
	make grafana-start

grafana-status:
	docker ps | grep tracker-grafana
