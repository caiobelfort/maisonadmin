import os
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from datetime import date, timedelta
from pathlib import Path
from uuid import uuid4

import pytest
from alembic import command
from alembic.config import Config
from fastapi.testclient import TestClient
from sqlalchemy import make_url
from sqlalchemy.schema import CreateSchema, DropSchema

from maison.db import build_engine
from maison.domain import MAX_PROOF, cycle_period
from maison.main import create_app


@contextmanager
def isolated_database(tmp_path):
    url = os.getenv("MAISON_TEST_DATABASE_URL")
    if not url:
        yield f"sqlite:///{(tmp_path / 'test.sqlite3').as_posix()}"
        return

    schema = f"test_{uuid4().hex}"
    target = make_url(url).update_query_dict({"options": f"-csearch_path={schema}"})
    engine = build_engine(url)
    try:
        with engine.begin() as connection:
            connection.execute(CreateSchema(schema))
        try:
            yield target.render_as_string(hide_password=False)
        finally:
            with engine.begin() as connection:
                connection.execute(DropSchema(schema, cascade=True))
    finally:
        engine.dispose()


@pytest.fixture
def client(tmp_path, monkeypatch):
    with isolated_database(tmp_path) as database:
        monkeypatch.setenv("MAISON_DATABASE_URL", database)
        command.upgrade(
            Config(Path(__file__).resolve().parents[1] / "alembic.ini"), "head"
        )
        with TestClient(create_app(database), base_url="http://localhost") as api:
            yield api


def write(client, path, data):
    response = client.post(f"/api/{path}", json=data)
    assert response.status_code == 201, response.text
    return response.json()


def workspace(client, day=None):
    response = client.get("/api/workspace", params={"day": day} if day else {})
    assert response.status_code == 200, response.text
    return response.json()


def person(number=1, *, minor=False):
    return {
        "person": {
            "name": f"Pessoa {number}",
            "birth_date": date.today()
            .replace(day=1)
            .replace(year=date.today().year - 10)
            .isoformat()
            if minor
            else "1990-06-20",
            "cpf": f"{number:011}",
            "phone": f"(11) 5555-{number:04}",
            "email": f" P{number}@example.com ",
        }
    }


def group_data(kind="recurring", **overrides):
    schedule = (
        {"weekdays": [0]}
        if kind == "recurring"
        else {"start_date": "2026-10-05", "end_date": "2026-10-05"}
    )
    return {
        "kind": kind,
        "name": kind,
        "category": "adulto",
        "cents": 15000,
        "starts": "10:00",
        "ends": "11:00",
        **schedule,
        **overrides,
    }


def enrollment(group, **overrides):
    return {
        "group_id": group["id"],
        "student": person(),
        "accepted_terms": True,
        "payer": "student",
        "payment_method": "PIX",
        **overrides,
    }


def test_concurrent_schedule_writes(client):
    def create_group(name):
        return client.post(
            "/api/groups", json=group_data(name=name, cents=3_000_000_000)
        ).status_code

    with ThreadPoolExecutor(2) as pool:
        assert sorted(pool.map(create_group, ["Turma A", "Turma B"])) == [201, 409]
    assert workspace(client)["groups"][0]["cents"] == 3_000_000_000


def test_schedule_and_cycle(client):
    teacher = write(client, "teachers", person())
    write(client, "groups", group_data(teacher_id=teacher["person_id"]))
    response = client.post("/api/groups", json=group_data("workshop"))
    assert response.status_code == 409
    assert "a sala" in response.json()["detail"].lower()
    write(client, "groups", group_data("workshop", starts="11:00", ends="12:00"))
    write(client, "groups", group_data("private"))
    state = workspace(client, "2026-10-05")
    assert [row["kind"] for row in state["agenda"]] == ["recurring", "workshop"]
    assert [row["kind"] for row in state["private_windows"]] == ["private"]
    assert not workspace(client, "2026-10-06")["agenda"]
    assert len(state["people"]) == 1 and not state["registrations"]
    assert state["settings"]["start_day"] == 10
    assert (
        client.put(
            "/api/settings", json={"start_day": 28, "trial_price_cents": 3900}
        ).status_code
        == 200
    )
    assert workspace(client)["settings"]["trial_price_cents"] == 3900
    assert cycle_period(date(2027, 1, 9), 10) == (date(2026, 12, 10), date(2027, 1, 9))
    assert cycle_period(date(2027, 1, 10), 10) == (date(2027, 1, 10), date(2027, 2, 9))


def test_minor_shared_payer_cancellation_and_export(client):
    group = write(client, "groups", group_data())
    form = enrollment(group, student=person(1, minor=True))
    assert client.post("/api/enrollments", json=form).status_code == 409
    assert not workspace(client)["people"]  # the whole transaction rolled back
    entry = write(
        client, "enrollments", dict(form, guardian=person(2), payer="guardian")
    )
    state = workspace(client)
    guardian_id = state["accounts"][0]["responsible_id"]
    assert guardian_id == state["registrations"][0]["guardian_id"]
    assert state["registrations"][0]["fee_cents"] == 5000
    assert state["people"][1]["email"] == "p2@example.com"
    assert not state["charges"]
    existing = dict(form, student={"person_id": entry["student_id"]}, payer="guardian")
    assert client.post("/api/enrollments", json=existing).status_code == 409
    approval = client.put(
        f"/api/enrollments/{entry['id']}/approval", json={"confirmed": True}
    )
    assert approval.status_code == 200
    exported = client.get("/api/enrollments.csv")
    assert exported.content.startswith(b"\xef\xbb\xbf")
    assert "Confirmada" in exported.text and "Pessoa 2" in exported.text
    assert client.delete(f"/api/enrollments/{entry['id']}").status_code == 204
    assert not workspace(client)["enrollments"]
    assert client.delete(f"/api/groups/{group['id']}").status_code == 409
    next_entry = write(client, "enrollments", existing)
    assert next_entry["id"] != entry["id"]
    assert (
        len(workspace(client)["registrations"])
        == len(workspace(client)["accounts"])
        == 1
    )


def test_workshop_waiver_issue_payment_and_audit(client):
    first = write(client, "groups", group_data("workshop"))
    second = write(
        client,
        "groups",
        group_data("workshop", name="Segundo", starts="12:00", ends="13:00"),
    )
    today = date.today().isoformat()
    past = (date.today() - timedelta(days=1)).isoformat()
    entry = write(
        client,
        "enrollments",
        enrollment(first, workshop_due=past, workshop_discount=2500),
    )
    write(
        client,
        "enrollments",
        enrollment(
            second,
            student={"person_id": entry["student_id"]},
            workshop_due=today,
            workshop_discount=2500,
        ),
    )
    state = workspace(client)
    assert state["registrations"][0]["fee_cents"] == 0
    assert len(state["accounts"]) == 1
    assert state["totals"] == {"Paga": 0, "Pendente": 12500, "Vencida": 12500}
    assert workspace(client, "2020-01-01")["totals"] == state["totals"]
    source, target = state["charges"]

    other = write(client, "teachers", person(2))
    account_id = state["accounts"][0]["id"]
    assert (
        client.put(
            f"/api/accounts/{account_id}",
            json={"name": "Novo titular", "responsible_id": other["person_id"]},
        ).status_code
        == 200
    )
    assert workspace(client)["charges"][0]["payer_id"] == source["payer_id"]
    assert client.delete(f"/api/enrollments/{entry['id']}").status_code == 409

    url = f"/api/charges/{source['id']}/payment"
    payment = {"received_on": past, "method": "PIX", "confirmed": "true"}
    proof = {"proof": ("recibo-á.txt", b"recebimento", "text/plain")}
    assert client.post(url, data=payment).status_code == 422
    assert (
        client.post(
            url, data={**payment, "confirmed": "false"}, files=proof
        ).status_code
        == 409
    )
    assert (
        client.post(
            url, data={**payment, "method": "Dinheiro"}, files=proof
        ).status_code
        == 422
    )
    assert (
        client.post(
            url, data=payment, files={"proof": ("grande.bin", b"x" * (MAX_PROOF + 1))}
        ).status_code
        == 409
    )
    assert client.post(url, data=payment, files=proof).status_code == 204
    assert client.post(url, data=payment, files=proof).status_code == 409
    assert (
        client.post(
            f"/api/charges/{source['id']}/correction",
            json={
                "target_id": target["id"],
                "operator": "Secretaria",
                "reason": "Turma errada",
            },
        ).status_code
        == 204
    )
    old, new = workspace(client)["charges"]
    assert old["status"] == "Vencida" and new["status"] == "Paga"
    assert new["payment"]["received_on"] == past
    assert new["payment"]["corrections"][0]["operator"] == "Secretaria"
    assert "proof" not in new["payment"]
    downloaded = client.get(f"/api/charges/{target['id']}/proof")
    assert downloaded.content == b"recebimento"
    assert downloaded.headers["content-disposition"].startswith("attachment;")


def test_private_days_and_browser_origin(client):
    group = write(client, "groups", group_data("private", end_date="2026-10-06"))
    assert (
        client.post(
            "/api/enrollments", json=enrollment(group, private_days=3)
        ).status_code
        == 409
    )
    entry = write(client, "enrollments", enrollment(group, private_days=2))
    assert entry["cents"] == 30000
    assert not workspace(client)["charges"]
    assert (
        client.put(
            "/api/settings",
            headers={"Origin": "https://example.com"},
            json={"start_day": 19},
        ).status_code
        == 403
    )
    assert (
        client.get("/api/workspace", headers={"Host": "example.com"}).status_code == 400
    )
