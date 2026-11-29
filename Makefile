.DEFAULT_GOAL := up

COMPOSE = docker compose --env-file .env.local

.PHONY: up down logs status db

up: .env.local
	$(COMPOSE) up --build --wait --wait-timeout 120

down:
	$(COMPOSE) down

logs:
	$(COMPOSE) logs --follow

status:
	$(COMPOSE) ps

db: .env.local
	$(COMPOSE) up --wait --wait-timeout 120 db

.env.local:
	uv run --no-project python scripts/init_local_env.py
