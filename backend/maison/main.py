import os
from datetime import date
from typing import Annotated
from urllib.parse import quote

from fastapi import Depends, FastAPI, File, Form, Request, UploadFile
from fastapi.encoders import jsonable_encoder
from fastapi.exceptions import RequestValidationError
from fastapi.responses import JSONResponse, Response
from sqlalchemy.exc import IntegrityError
from sqlmodel import Session, select
from starlette.middleware.trustedhost import TrustedHostMiddleware

from maison import schemas, views, workflows
from maison.db import build_engine, database_url, session_scope
from maison.domain import MAX_PROOF, PaymentMethod, RuleViolation, require
from maison.models import (
    Account,
    Charge,
    Enrollment,
    Group,
    Person,
    Registration,
    Settings,
    Teacher,
)


def create_app(url: str | None = None) -> FastAPI:
    app = FastAPI(title="Maison Lumière")
    hosts = ["localhost", "127.0.0.1", "[::1]"]
    internal_host = os.getenv("MAISON_INTERNAL_HOST")
    if internal_host:
        hosts.append(internal_host)
    app.add_middleware(TrustedHostMiddleware, allowed_hosts=hosts)
    engine = build_engine(url or database_url())

    @app.middleware("http")
    async def protect_local_data(request: Request, call_next):
        if request.method not in ("GET", "HEAD", "OPTIONS") and (
            request.headers.get("origin")
            or request.headers.get("sec-fetch-site") == "cross-site"
        ):
            return JSONResponse(
                {"detail": "Use a interface local da Maison."}, status_code=403
            )
        response = await call_next(request)
        response.headers["Cache-Control"] = "no-store"
        return response

    def read():
        yield from session_scope(engine, write=False)

    def write():
        try:
            yield from session_scope(engine, write=True)
        except IntegrityError as exc:
            raise RuleViolation(
                "CPF, e-mail, telefone ou vínculo já cadastrado."
            ) from exc

    Read = Annotated[Session, Depends(read, scope="function")]
    Write = Annotated[Session, Depends(write, scope="function")]

    @app.exception_handler(RuleViolation)
    async def handle_rule(_request: Request, exc: RuleViolation):
        return JSONResponse({"detail": str(exc)}, status_code=409)

    @app.exception_handler(RequestValidationError)
    async def handle_invalid(_request: Request, exc: RequestValidationError):
        errors = [
            {key: error[key] for key in ("loc", "msg", "type")}
            for error in exc.errors()
        ]
        return JSONResponse({"detail": jsonable_encoder(errors)}, status_code=422)

    @app.get("/health", include_in_schema=False)
    def health(db: Read):
        workflows.get(db, Settings, 1, "Configurações")
        return {"status": "ok"}

    @app.get("/api/workspace")
    def workspace(db: Read, day: date | None = None):
        today = date.today()
        return views.workspace(db, day or today, today)

    @app.get("/api/enrollments.csv")
    def enrollment_csv(db: Read):
        return Response(
            views.enrollment_csv(db),
            media_type="text/csv",
            headers={"Content-Disposition": 'attachment; filename="matriculas.csv"'},
        )

    @app.put("/api/people/{person_id}")
    def edit_person(db: Write, person_id: str, data: schemas.PersonInput):
        person = workflows.get(db, Person, person_id, "Pessoa")
        return workflows.edit_person(db, person, data)

    @app.post("/api/teachers", status_code=201)
    def create_teacher(db: Write, data: schemas.PersonChoice):
        person = workflows.person_choice(db, data)
        require(
            db.get(Teacher, person.id) is None,
            "Esta pessoa já está cadastrada como professora.",
        )
        db.add(Teacher(person_id=person.id))
        return {"person_id": person.id}

    @app.post("/api/groups", status_code=201)
    def create_group(db: Write, data: schemas.GroupInput):
        return workflows.save_group(db, data)

    @app.put("/api/groups/{group_id}")
    def edit_group(db: Write, group_id: str, data: schemas.GroupInput):
        return workflows.save_group(
            db, data, workflows.get(db, Group, group_id, "Turma")
        )

    @app.delete("/api/groups/{group_id}", status_code=204)
    def delete_group(db: Write, group_id: str):
        group = workflows.get(db, Group, group_id, "Turma")
        require(
            db.exec(
                select(Enrollment.id).where(Enrollment.group_id == group.id)
            ).first()
            is None,
            "A turma possui inscrições.",
        )
        db.delete(group)

    @app.post("/api/enrollments", status_code=201)
    def enroll(db: Write, data: schemas.EnrollmentInput):
        return workflows.enroll(db, data, date.today())

    @app.put("/api/enrollments/{entry_id}/approval")
    def approve(db: Write, entry_id: str, data: schemas.Approval):
        entry = workflows.get(db, Enrollment, entry_id, "Inscrição")
        require(entry.cancelled_at is None, "Inscrição cancelada.")
        entry.confirmed = data.confirmed
        return entry

    @app.delete("/api/enrollments/{entry_id}", status_code=204)
    def cancel(db: Write, entry_id: str):
        workflows.cancel(db, workflows.get(db, Enrollment, entry_id, "Inscrição"))

    @app.post("/api/accounts", status_code=201)
    def create_account(db: Write, data: schemas.AccountInput):
        return workflows.save_account(db, data)

    @app.put("/api/accounts/{account_id}")
    def edit_account(db: Write, account_id: str, data: schemas.AccountInput):
        return workflows.save_account(
            db, data, workflows.get(db, Account, account_id, "Conta")
        )

    @app.put("/api/students/{person_id}/account", status_code=204)
    def assign_account(db: Write, person_id: str, data: schemas.AccountMember):
        workflows.get(db, Registration, person_id, "Matrícula")
        account = workflows.get(db, Account, data.account_id, "Conta")
        workflows.assign_account(db, person_id, account.id)

    @app.post("/api/charges/{charge_id}/payment", status_code=204)
    def settle(
        db: Write,
        charge_id: str,
        received_on: Annotated[date, Form()],
        method: Annotated[PaymentMethod, Form()],
        confirmed: Annotated[bool, Form()],
        proof: Annotated[UploadFile, File()],
    ):
        require(confirmed, "Confirme a revisão antes de registrar a baixa.")
        filename = (proof.filename or "").replace("\\", "/").rsplit("/", 1)[-1].strip()
        workflows.settle(
            db,
            workflows.get(db, Charge, charge_id, "Cobrança"),
            received_on,
            method,
            filename,
            proof.file.read(MAX_PROOF + 1),
            date.today(),
        )

    @app.get("/api/charges/{charge_id}/proof")
    def download_proof(db: Read, charge_id: str):
        payment = workflows.payment_for(db, charge_id, with_proof=True)
        require(payment, "Comprovante indisponível.")
        assert payment is not None
        return Response(
            payment.proof,
            media_type="application/octet-stream",
            headers={
                "Content-Disposition": f"attachment; filename*=UTF-8''{quote(payment.filename, safe='')}",
                "X-Content-Type-Options": "nosniff",
            },
        )

    @app.post("/api/charges/{charge_id}/correction", status_code=204)
    def correct(db: Write, charge_id: str, data: schemas.CorrectionInput):
        workflows.correct(db, workflows.get(db, Charge, charge_id, "Cobrança"), data)

    @app.put("/api/settings")
    def update_settings(db: Write, data: schemas.SettingsInput):
        return workflows.get(db, Settings, 1, "Configurações").sqlmodel_update(
            data.model_dump()
        )

    return app


app = create_app()
