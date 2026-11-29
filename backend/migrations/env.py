from alembic import context
from sqlmodel import SQLModel

from maison import models  # noqa: F401 -- registers the tables
from maison.db import build_engine, database_url

if context.is_offline_mode():
    context.configure(
        url=database_url(), target_metadata=SQLModel.metadata, literal_binds=True
    )
    with context.begin_transaction():
        context.run_migrations()
else:
    with build_engine(database_url()).connect() as connection:
        context.configure(connection=connection, target_metadata=SQLModel.metadata)
        with context.begin_transaction():
            context.run_migrations()
