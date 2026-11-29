from datetime import UTC, date, datetime

from sqlalchemy.orm import defer
from sqlmodel import Session, SQLModel, select

from maison import schemas
from maison.domain import LABELS, MAX_PROOF, age_on, conflicts, require, schedule_label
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
    Teacher,
)


def get[T: SQLModel](db: Session, model: type[T], key: str | int, label: str) -> T:
    row = db.get(model, key)
    require(row is not None, f"{label}: registro indisponível.")
    assert row is not None
    return row


def by_cpf(db: Session, cpf: str | None) -> Person | None:
    return db.exec(select(Person).where(Person.cpf == cpf)).first() if cpf else None


def person_choice(
    db: Session, choice: schemas.PersonChoice, *, reuse_student=False
) -> Person:
    if isinstance(choice, schemas.ExistingPerson):
        return get(db, Person, choice.person_id, "Pessoa")
    person = choice.person
    require(
        person.birth_date <= date.today(), "A data de nascimento não pode ser futura."
    )
    existing = by_cpf(db, person.cpf) if reuse_student else None
    if existing:
        require(
            existing.birth_date == person.birth_date,
            "CPF já cadastrado com outra data de nascimento.",
        )
        existing.email = person.email or existing.email
        existing.phone = person.phone or existing.phone
        return existing
    new = Person(**person.model_dump())
    db.add(new)
    db.flush()
    return new


def edit_person(db: Session, person: Person, data: schemas.PersonInput) -> Person:
    require(
        data.birth_date <= date.today(), "A data de nascimento não pode ser futura."
    )
    if db.exec(select(Account.id).where(Account.responsible_id == person.id)).first():
        require(
            data.email and data.phone,
            "O responsável financeiro precisa ter e-mail e telefone.",
        )
    return person.sqlmodel_update(data.model_dump())


def save_group(
    db: Session, data: schemas.GroupInput, current: Group | None = None
) -> Group:
    if data.teacher_id:
        get(db, Teacher, data.teacher_id, "Professor")
    group = Group(**data.model_dump())
    schedule_fields = ("kind", "weekdays", "starts", "ends", "start_date", "end_date")
    if current is None or any(
        getattr(current, k) != getattr(group, k) for k in schedule_fields
    ):
        for other in db.exec(select(Group)):
            if (current is None or current.id != other.id) and conflicts(group, other):
                require(
                    False, f"A sala já está ocupada por {other.name} neste horário."
                )
    if current:
        return current.sqlmodel_update(data.model_dump())
    db.add(group)
    return group


def require_payer(payer: Person) -> None:
    require(
        payer.cpf and payer.email and payer.phone,
        "O responsável financeiro precisa ter CPF, e-mail e telefone.",
    )


def save_account(
    db: Session, data: schemas.AccountInput, current: Account | None = None
) -> Account:
    payer = get(db, Person, data.responsible_id, "Responsável financeiro")
    if not current or current.responsible_id != payer.id:
        require_payer(payer)
        require(
            db.exec(
                select(Account.id).where(Account.responsible_id == payer.id)
            ).first()
            is None,
            "O responsável financeiro já tem uma conta.",
        )
    if current:
        return current.sqlmodel_update(data.model_dump())
    account = Account(**data.model_dump())
    db.add(account)
    db.flush()
    return account


def assign_account(db: Session, student_id: str, account_id: str) -> None:
    membership = db.get(Membership, student_id)
    if membership:
        membership.account_id = account_id
    else:
        db.add(Membership(person_id=student_id, account_id=account_id))


def enrollment_price(group: Group, form: schemas.EnrollmentInput) -> int:
    if group.kind == "private":
        assert group.end_date and group.start_date
        limit = (group.end_date - group.start_date).days + 1
        require(
            form.private_days is not None and form.private_days <= limit,
            f"Informe de 1 a {limit} dias para a aula particular.",
        )
        assert form.private_days is not None
        return group.cents * form.private_days
    require(
        form.private_days is None, "Somente aulas particulares são contratadas por dia."
    )
    return group.cents


def enroll(db: Session, form: schemas.EnrollmentInput, today: date) -> Enrollment:
    group = get(db, Group, form.group_id, "Turma")
    require(form.accepted_terms, "É necessário aceitar o contrato.")
    is_workshop = group.kind == "workshop"
    require(
        is_workshop == (form.workshop_due is not None),
        "Informe o vencimento somente para workshops.",
    )
    require(
        is_workshop or not form.workshop_discount,
        "Desconto de workshop só se aplica a workshops.",
    )
    cents = enrollment_price(group, form)
    if is_workshop:
        require(
            cents > form.workshop_discount,
            "O valor deve ser positivo e o desconto menor que o valor.",
        )

    student = person_choice(db, form.student, reuse_student=True)
    require(
        db.exec(
            select(Enrollment.id).where(
                Enrollment.student_id == student.id,
                Enrollment.group_id == group.id,
                Enrollment.cancelled_at.is_(None),
            )
        ).first()
        is None,
        "O aluno já tem uma inscrição nesta turma.",
    )
    now = datetime.now(UTC)
    registration = db.get(Registration, student.id)
    if registration is None:
        registration = Registration(
            person_id=student.id,
            registered_at=now,
            fee_cents=0 if is_workshop else 5000,
        )
        db.add(registration)
    if form.guardian:
        guardian = person_choice(db, form.guardian)
        require(
            guardian.id != student.id, "O responsável pelo aluno deve ser outra pessoa."
        )
        registration.guardian_id = guardian.id
    guardian = (
        db.get(Person, registration.guardian_id) if registration.guardian_id else None
    )
    if age_on(student.birth_date, today) < 18:
        require(
            guardian is not None and age_on(guardian.birth_date, today) >= 18,
            "Selecione ou cadastre um responsável adulto pelo aluno menor de idade.",
        )
    db.flush()

    if form.payer == "student":
        payer = student
    elif form.payer == "guardian":
        require(guardian, "Selecione ou cadastre o responsável pelo aluno primeiro.")
        assert guardian is not None
        payer = guardian
    else:
        payer = person_choice(db, form.payer)
    require_payer(payer)
    account = db.exec(select(Account).where(Account.responsible_id == payer.id)).first()
    if account is None:
        account = save_account(
            db, schemas.AccountInput(name=payer.name, responsible_id=payer.id)
        )
    assign_account(db, student.id, account.id)
    days, hours = schedule_label(group)
    entry = Enrollment(
        student_id=student.id,
        group_id=group.id,
        kind=group.kind,
        plan=LABELS[group.kind],
        days=days,
        hours=hours,
        cents=cents,
        payment_method=form.payment_method,
        accepted_terms=form.accepted_terms,
        image_consent=form.image_consent,
        notes=form.notes,
        private_days=form.private_days,
        created_at=now,
    )
    db.add(entry)
    db.flush()
    if is_workshop:
        db.add(
            Charge(
                enrollment_id=entry.id,
                student_id=student.id,
                account_id=account.id,
                payer_id=payer.id,
                description=f"Workshop — {group.name}",
                due=form.workshop_due,
                cents=cents,
                discount=form.workshop_discount,
                service_start=group.start_date,
                service_end=group.end_date,
            )
        )
    return entry


def cancel(db: Session, entry: Enrollment) -> None:
    require(not entry.cancelled_at, "A inscrição já foi cancelada.")
    if entry.kind == "recurring":
        entry.cancelled_at = datetime.now(UTC)
    else:
        require(
            db.exec(select(Charge.id).where(Charge.enrollment_id == entry.id)).first()
            is None,
            "Não é possível excluir uma inscrição de workshop com cobrança emitida.",
        )
        db.delete(entry)


def payment_for(db: Session, charge_id: str, *, with_proof=False) -> Payment | None:
    query = select(Payment).where(Payment.charge_id == charge_id)
    return db.exec(query if with_proof else query.options(defer(Payment.proof))).first()


def settle(
    db: Session,
    charge: Charge,
    received: date,
    method: str,
    filename: str,
    proof: bytes,
    today: date,
) -> None:
    require(payment_for(db, charge.id) is None, "Cobrança já paga.")
    require(received <= today, "Pagamento não pode ter data futura.")
    require(
        filename and 0 < len(proof) <= MAX_PROOF,
        "Anexe um comprovante de 1 byte a 5 MiB.",
    )
    db.add(
        Payment(
            charge_id=charge.id,
            received_on=received,
            method=method,
            cents=charge.cents - charge.discount,
            filename=filename,
            proof=proof,
        )
    )


def correct(db: Session, source: Charge, data: schemas.CorrectionInput) -> None:
    target = get(db, Charge, data.target_id, "Cobrança de destino")
    payment = payment_for(db, source.id)
    require(
        payment
        and source.id != target.id
        and source.payer_id == target.payer_id
        and source.cents - source.discount == target.cents - target.discount
        and payment_for(db, target.id) is None,
        "Selecione outra cobrança em aberto, do mesmo pagador e valor líquido.",
    )
    assert payment is not None
    payment.charge_id = target.id
    db.add(
        Correction(
            payment_id=payment.id,
            from_charge_id=source.id,
            to_charge_id=target.id,
            operator=data.operator,
            reason=data.reason,
            corrected_at=datetime.now(UTC),
        )
    )
