import csv
from datetime import date
from io import StringIO

from sqlalchemy.orm import defer
from sqlmodel import Session, select

from maison.domain import charge_status, cycle_period, occurs
from maison.models import (
    Account,
    Charge,
    Correction,
    Enrollment,
    Group,
    Membership,
    Payment,
    Person,
    Registration,
    Settings,
    Teacher,
)
from maison.workflows import get


def active_enrollments(db: Session) -> list[Enrollment]:
    return list(
        db.exec(
            select(Enrollment)
            .where(Enrollment.cancelled_at.is_(None))
            .order_by(Enrollment.created_at.desc())
        )
    )


def workspace(db: Session, day: date, today: date) -> dict:
    groups = list(db.exec(select(Group).order_by(Group.name, Group.id)))
    occurrences = sorted(
        (group for group in groups if group.starts and occurs(group, day)),
        key=lambda group: (group.starts, group.name),
    )
    payments = {
        p.charge_id: p for p in db.exec(select(Payment).options(defer(Payment.proof)))
    }
    corrections: dict[str, list[Correction]] = {}
    for correction in db.exec(select(Correction).order_by(Correction.corrected_at)):
        corrections.setdefault(correction.payment_id, []).append(correction)
    charges = []
    totals = {"Paga": 0, "Pendente": 0, "Vencida": 0}
    for charge in db.exec(select(Charge).order_by(Charge.due, Charge.id)):
        payment = payments.get(charge.id)
        status = charge_status(charge.due, bool(payment), today)
        net = charge.cents - charge.discount
        totals[status] += net
        charges.append(
            dict(
                **charge.model_dump(),
                net=net,
                status=status,
                payment=(
                    dict(
                        **payment.model_dump(exclude={"proof"}),
                        corrections=corrections.get(payment.id, []),
                    )
                    if payment
                    else None
                ),
            )
        )
    settings = get(db, Settings, 1, "Configurações")
    return {
        "today": today,
        "agenda_day": day,
        "agenda": [group for group in occurrences if group.kind != "private"],
        "private_windows": [group for group in occurrences if group.kind == "private"],
        "people": list(db.exec(select(Person).order_by(Person.name, Person.id))),
        "teachers": list(db.exec(select(Teacher))),
        "groups": groups,
        "registrations": list(db.exec(select(Registration))),
        "enrollments": active_enrollments(db),
        "accounts": list(db.exec(select(Account).order_by(Account.name, Account.id))),
        "memberships": list(db.exec(select(Membership))),
        "charges": charges,
        "totals": totals,
        "settings": settings,
        "cycle": cycle_period(today, settings.start_day),
    }


def csv_cell(value: str) -> str:
    # Contatos e nomes são dados editáveis, não fórmulas de planilha.
    return (
        "'" + value
        if value.lstrip().startswith(("=", "+", "-", "@"))
        or value.startswith(("\t", "\r", "\n"))
        else value
    )


def enrollment_csv(db: Session) -> str:
    output = StringIO()
    output.write("\ufeff")
    columns = (
        "nome",
        "nascimento",
        "cpf",
        "whatsapp",
        "email",
        "responsavel",
        "turma",
        "dias",
        "horario",
        "valor",
        "pagamento",
        "status",
        "criado",
        "dias_contratados",
    )
    csv.writer(output, delimiter=";", lineterminator="\n").writerow(columns)
    writer = csv.writer(
        output, delimiter=";", lineterminator="\n", quoting=csv.QUOTE_ALL
    )
    for entry in active_enrollments(db):
        student = get(db, Person, entry.student_id, "Aluno")
        registration = get(db, Registration, entry.student_id, "Matrícula")
        guardian = (
            db.get(Person, registration.guardian_id)
            if registration.guardian_id
            else None
        )
        group = get(db, Group, entry.group_id, "Turma")
        amount = f"{entry.cents // 100}.{entry.cents % 100:02d}"
        writer.writerow(
            map(
                csv_cell,
                (
                    student.name,
                    student.birth_date.strftime("%d/%m/%Y"),
                    student.cpf or "",
                    student.phone or "",
                    student.email or "",
                    guardian.name if guardian else "",
                    group.name,
                    entry.days,
                    entry.hours,
                    amount,
                    entry.payment_method,
                    "Confirmada" if entry.confirmed else "Pendente",
                    entry.created_at.astimezone().strftime("%d/%m/%Y, %H:%M:%S"),
                    str(entry.private_days or ""),
                ),
            )
        )
    return output.getvalue()
