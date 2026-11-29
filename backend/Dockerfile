FROM ghcr.io/astral-sh/uv:0.11.8 AS uv
FROM python:3.12-slim

WORKDIR /app
COPY --from=uv /uv /usr/local/bin/uv
COPY pyproject.toml uv.lock ./
RUN uv sync --locked --no-dev --no-python-downloads
COPY alembic.ini ./
COPY migrations migrations
COPY maison maison

ENV PYTHONDONTWRITEBYTECODE=1
CMD ["sh", "-ec", "uv run --no-sync alembic upgrade head; exec uv run --no-sync uvicorn maison.main:app --host 0.0.0.0 --port 8000"]
