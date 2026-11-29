"""Usar centavos de 64 bits e índice parcial no PostgreSQL."""

import sqlalchemy as sa
from alembic import op

revision = "0002"
down_revision = "0001"
branch_labels = None
depends_on = None

COLUMNS = {
    "group": ("cents",),
    "registration": ("fee_cents",),
    "enrollment": ("cents",),
    "charge": ("cents", "discount"),
    "payment": ("cents",),
    "settings": ("trial_price_cents",),
}


def change_postgresql(column_type, *, partial: bool) -> None:
    if op.get_context().dialect.name != "postgresql":
        return
    for table, columns in COLUMNS.items():
        for column in columns:
            op.alter_column(table, column, type_=column_type)
    op.drop_index("uq_active_enrollment", table_name="enrollment")
    op.create_index(
        "uq_active_enrollment",
        "enrollment",
        ["student_id", "group_id"],
        unique=True,
        postgresql_where=sa.text("cancelled_at IS NULL") if partial else None,
    )


def upgrade() -> None:
    change_postgresql(sa.BigInteger(), partial=True)


def downgrade() -> None:
    change_postgresql(sa.Integer(), partial=False)
