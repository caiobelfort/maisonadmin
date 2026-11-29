from datetime import date, time
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, field_validator, model_validator

from maison.domain import PaymentMethod, digits

Name = Annotated[str, Field(min_length=1, max_length=200)]
Cents = Annotated[int, Field(ge=0, le=10**12)]


class Input(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)


class PersonInput(Input):
    name: Name
    birth_date: date
    cpf: str | None = None
    email: str | None = None
    phone: str | None = None

    @field_validator("cpf", "phone")
    @classmethod
    def normalize_digits(cls, value, info):
        if not value:
            return None
        normalized = digits(value)
        if info.field_name == "cpf" and len(normalized) != 11:
            raise ValueError("Informe um CPF com 11 dígitos")
        if not normalized:
            raise ValueError("Telefone inválido")
        return normalized

    @field_validator("email")
    @classmethod
    def normalize_email(cls, value: str | None) -> str | None:
        return value.lower() if value else None


class ExistingPerson(Input):
    person_id: str


class NewPerson(Input):
    person: PersonInput


PersonChoice = ExistingPerson | NewPerson


class GroupInput(Input):
    name: Name
    category: Literal["infantil", "adulto"]
    cents: Cents
    kind: Literal["recurring", "workshop", "private"]
    teacher_id: str | None = None
    weekdays: list[Annotated[int, Field(ge=0, le=6)]] = Field(default_factory=list)
    start_date: date | None = None
    end_date: date | None = None
    starts: time
    ends: time

    @model_validator(mode="after")
    def check_schedule(self):
        if self.starts.tzinfo or self.ends.tzinfo or self.starts >= self.ends:
            raise ValueError("O horário de término deve ser posterior ao de início")
        if self.kind == "recurring":
            if not self.weekdays or self.start_date or self.end_date:
                raise ValueError("Selecione os dias da semana da turma recorrente")
            self.weekdays = sorted(set(self.weekdays))
        elif (
            self.weekdays
            or not self.start_date
            or not self.end_date
            or self.start_date > self.end_date
        ):
            raise ValueError("Informe um período válido para a turma")
        return self


class EnrollmentInput(Input):
    student: PersonChoice
    group_id: str
    guardian: PersonChoice | None = None
    payer: Literal["student", "guardian"] | PersonChoice
    payment_method: PaymentMethod
    accepted_terms: bool
    image_consent: bool = False
    notes: str = ""
    private_days: Annotated[int, Field(gt=0)] | None = None
    workshop_due: date | None = None
    workshop_discount: Cents = 0


class Approval(Input):
    confirmed: bool


class AccountInput(Input):
    name: Name
    responsible_id: str


class AccountMember(Input):
    account_id: str


class CorrectionInput(Input):
    target_id: str
    operator: Name
    reason: Annotated[str, Field(min_length=1, max_length=2000)]


class SettingsInput(Input):
    start_day: int = Field(ge=1, le=28)
    trial_price_cents: Annotated[Cents, Field(gt=0)] | None = None
