from datetime import date, datetime, time
from uuid import uuid4

from sqlalchemy import JSON, BigInteger, CheckConstraint, Index, Integer, text
from sqlmodel import Field, SQLModel

MONEY_TYPE = BigInteger().with_variant(Integer(), "sqlite")
ACTIVE_ENROLLMENT = text("cancelled_at IS NULL")


def new_id() -> str:
    return str(uuid4())


class Person(SQLModel, table=True):
    id: str = Field(default_factory=new_id, primary_key=True)
    name: str
    birth_date: date
    cpf: str | None = Field(default=None, unique=True)
    email: str | None = Field(default=None, unique=True)
    phone: str | None = Field(default=None, unique=True)


class Teacher(SQLModel, table=True):
    person_id: str = Field(foreign_key="person.id", primary_key=True)


class Group(SQLModel, table=True):
    id: str = Field(default_factory=new_id, primary_key=True)
    name: str
    category: str
    cents: int = Field(sa_type=MONEY_TYPE)
    kind: str
    teacher_id: str | None = Field(default=None, foreign_key="teacher.person_id")
    weekdays: list[int] = Field(default_factory=list, sa_type=JSON, nullable=False)
    start_date: date | None = None
    end_date: date | None = None
    starts: time | None = None
    ends: time | None = None


class Registration(SQLModel, table=True):
    person_id: str = Field(foreign_key="person.id", primary_key=True)
    guardian_id: str | None = Field(default=None, foreign_key="person.id")
    registered_at: datetime
    fee_cents: int = Field(default=5000, sa_type=MONEY_TYPE)


class Account(SQLModel, table=True):
    id: str = Field(default_factory=new_id, primary_key=True)
    name: str
    responsible_id: str = Field(foreign_key="person.id", unique=True)


class Membership(SQLModel, table=True):
    person_id: str = Field(foreign_key="registration.person_id", primary_key=True)
    account_id: str = Field(foreign_key="account.id", index=True)


class Enrollment(SQLModel, table=True):
    __table_args__ = (
        Index(
            "uq_active_enrollment",
            "student_id",
            "group_id",
            unique=True,
            sqlite_where=ACTIVE_ENROLLMENT,
            postgresql_where=ACTIVE_ENROLLMENT,
        ),
    )

    id: str = Field(default_factory=new_id, primary_key=True)
    student_id: str = Field(foreign_key="registration.person_id")
    group_id: str = Field(foreign_key="group.id", index=True)
    kind: str
    plan: str
    days: str
    hours: str
    cents: int = Field(sa_type=MONEY_TYPE)
    payment_method: str
    accepted_terms: bool
    image_consent: bool
    notes: str
    private_days: int | None = None
    created_at: datetime
    cancelled_at: datetime | None = None
    confirmed: bool = False


class Charge(SQLModel, table=True):
    __table_args__ = (
        CheckConstraint("cents > 0 AND discount >= 0 AND discount < cents"),
    )

    id: str = Field(default_factory=new_id, primary_key=True)
    enrollment_id: str = Field(foreign_key="enrollment.id", unique=True)
    student_id: str = Field(foreign_key="registration.person_id")
    account_id: str = Field(foreign_key="account.id")
    payer_id: str = Field(foreign_key="person.id")
    description: str
    due: date
    cents: int = Field(sa_type=MONEY_TYPE)
    discount: int = Field(sa_type=MONEY_TYPE)
    service_start: date
    service_end: date


class Payment(SQLModel, table=True):
    id: str = Field(default_factory=new_id, primary_key=True)
    charge_id: str = Field(foreign_key="charge.id", unique=True)
    received_on: date
    method: str
    cents: int = Field(sa_type=MONEY_TYPE)
    filename: str
    proof: bytes


class Correction(SQLModel, table=True):
    id: str = Field(default_factory=new_id, primary_key=True)
    payment_id: str = Field(foreign_key="payment.id", index=True)
    from_charge_id: str = Field(foreign_key="charge.id")
    to_charge_id: str = Field(foreign_key="charge.id")
    operator: str
    reason: str
    corrected_at: datetime


class Settings(SQLModel, table=True):
    __table_args__ = (
        CheckConstraint("id = 1 AND start_day BETWEEN 1 AND 28"),
        CheckConstraint("trial_price_cents IS NULL OR trial_price_cents > 0"),
    )

    id: int = Field(default=1, primary_key=True)
    start_day: int = 10
    trial_price_cents: int | None = Field(default=None, sa_type=MONEY_TYPE)
