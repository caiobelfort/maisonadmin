import os
from collections.abc import Iterator
from pathlib import Path

from sqlalchemy import Engine, event, make_url, text
from sqlmodel import Session, create_engine


def database_url() -> str:
    default = Path(__file__).resolve().parents[1] / "maison.sqlite3"
    return os.environ.get("MAISON_DATABASE_URL", f"sqlite:///{default.as_posix()}")


def build_engine(url: str) -> Engine:
    driver = make_url(url).drivername
    if driver == "postgresql+psycopg":
        return create_engine(url, pool_pre_ping=True)
    if driver != "sqlite":
        raise ValueError("Use uma URL sqlite ou postgresql+psycopg.")
    engine = create_engine(url, connect_args={"check_same_thread": False})

    @event.listens_for(engine, "connect")
    def set_foreign_keys(connection, _) -> None:
        connection.execute("PRAGMA foreign_keys=ON")

    return engine


def session_scope(engine: Engine, *, write: bool) -> Iterator[Session]:
    with Session(engine, expire_on_commit=False) as session:
        # Serializa as operações que leem antes de gravar (agenda, vínculo e baixa).
        if engine.dialect.name == "sqlite":
            session.execute(text("BEGIN IMMEDIATE" if write else "BEGIN"))
        elif write:
            # Em READ COMMITTED, as consultas seguintes já enxergam a gravação
            # anterior após adquirir o lock; o PostgreSQL o libera no commit/rollback.
            session.execute(text("SELECT pg_advisory_xact_lock(71425001)"))
        else:
            session.execute(
                text("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            )
        yield session
        if write:
            session.commit()
