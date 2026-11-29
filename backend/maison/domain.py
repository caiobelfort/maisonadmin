from datetime import date, timedelta
from typing import Literal

from maison.models import Group

WEEKDAYS = ("seg", "ter", "qua", "qui", "sex", "sáb", "dom")
LABELS = {
    "recurring": "Recorrente",
    "workshop": "Workshop",
    "private": "Aula particular",
}
PaymentMethod = Literal["PIX", "Cartão de débito", "Cartão de crédito"]
MAX_PROOF = 5 * 1024 * 1024


class RuleViolation(ValueError):
    pass


def require(condition: object, message: str) -> None:
    if not condition:
        raise RuleViolation(message)


def digits(value: str) -> str:
    return "".join(char for char in value if char in "0123456789")


def age_on(birth: date, today: date) -> int:
    return (
        today.year - birth.year - ((today.month, today.day) < (birth.month, birth.day))
    )


def occurs(group: Group, day: date) -> bool:
    if group.kind == "recurring":
        return day.weekday() in group.weekdays
    return bool(
        group.start_date
        and group.end_date
        and group.start_date <= day <= group.end_date
    )


def conflicts(a: Group, b: Group) -> bool:
    if "private" in (a.kind, b.kind):
        return False
    if not (a.starts and a.ends and b.starts and b.ends):
        return False
    if a.starts >= b.ends or b.starts >= a.ends:
        return False
    if a.kind == b.kind == "recurring":
        return bool(set(a.weekdays) & set(b.weekdays))
    if a.kind == "recurring" or b.kind == "recurring":
        recurring, event = (a, b) if a.kind == "recurring" else (b, a)
        assert event.start_date and event.end_date
        span = (event.end_date - event.start_date).days
        return any(
            (day - event.start_date.weekday()) % 7 <= span for day in recurring.weekdays
        )
    assert a.start_date and a.end_date and b.start_date and b.end_date
    return a.start_date <= b.end_date and b.start_date <= a.end_date


def cycle_period(day: date, start_day: int) -> tuple[date, date]:
    boundary = day.replace(day=start_day)
    if day < boundary:
        previous_month = boundary.replace(day=1) - timedelta(days=1)
        return previous_month.replace(day=start_day), boundary - timedelta(days=1)
    next_month = (boundary.replace(day=1) + timedelta(days=32)).replace(day=start_day)
    return boundary, next_month - timedelta(days=1)


def charge_status(due: date, paid: bool, today: date) -> str:
    return "Paga" if paid else "Vencida" if due < today else "Pendente"


def schedule_label(group: Group) -> tuple[str, str]:
    if group.kind == "recurring":
        days = ", ".join(WEEKDAYS[index] for index in group.weekdays)
    else:
        assert group.start_date and group.end_date
        days = f"{group.start_date:%d/%m/%Y} a {group.end_date:%d/%m/%Y}"
    hours = (
        f"{group.starts:%H:%M}–{group.ends:%H:%M}"
        if group.starts and group.ends
        else ""
    )
    return days, hours
