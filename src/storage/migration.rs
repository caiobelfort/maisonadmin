use sea_orm_migration::prelude::*;

pub(super) struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(InitialSchema),
            Box::new(ClassSchedule),
            Box::new(AcademicCycleSettings),
            Box::new(ChargeOrigin),
            Box::new(TrialPrice),
        ]
    }
}

struct InitialSchema;

impl MigrationName for InitialSchema {
    fn name(&self) -> &str {
        "m0001_initial_schema"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for InitialSchema {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.has_table("pessoa").await? || manager.has_table("person").await? {
            return Err(DbErr::Migration(
                "Esquema anterior não suportado. Mova dados.sqlite3 para outro local e reabra o aplicativo para criar uma base nova.".into(),
            ));
        }

        manager
            .create_table(
                table("person")
                    .col(id("id"))
                    .col(text("name").not_null())
                    .col(text("birth_date").not_null())
                    .col(text("cpf").unique_key())
                    .col(text("email").unique_key())
                    .col(text("phone").unique_key())
                    .check(col("email").ne(""))
                    .check(col("email").eq(Func::lower(col("email"))))
                    .check(col("email").eq(Func::cust(Alias::new("trim")).arg(col("email"))))
                    .check(col("phone").ne(""))
                    .check(
                        Expr::expr(
                            Func::cust(Alias::new("glob"))
                                .arg("*[^0-9]*")
                                .arg(col("phone")),
                        )
                        .eq(0),
                    )
                    .take(),
            )
            .await?;
        manager
            .create_table(
                table("teacher")
                    .col(id("person_id"))
                    .foreign_key(&mut person_fk("teacher", "person_id"))
                    .take(),
            )
            .await?;
        manager
            .create_table(
                table("class")
                    .col(id("id"))
                    .col(text("teacher_id"))
                    .col(text("name").not_null())
                    .col(ColumnDef::new(Alias::new("amount")).double().not_null())
                    .col(text("category").not_null())
                    .col(integer("position").not_null().unique_key())
                    .check(col("amount").gte(0))
                    .foreign_key(&mut fk("class", "teacher_id", "teacher", "person_id"))
                    .take(),
            )
            .await?;
        manager
            .create_table(
                table("student_registration")
                    .col(id("person_id"))
                    .col(text("guardian_id"))
                    .col(text("registered_at").not_null())
                    .col(integer("fee_cents"))
                    .check(col("fee_cents").gte(0))
                    .foreign_key(&mut person_fk("student_registration", "person_id"))
                    .foreign_key(&mut person_fk("student_registration", "guardian_id"))
                    .take(),
            )
            .await?;
        manager
            .create_table(
                table("class_enrollment")
                    .col(id("id"))
                    .col(text("student_id").not_null())
                    .col(text("class_id").not_null())
                    .col(integer("position").not_null().unique_key())
                    .col(text("details").not_null())
                    .foreign_key(&mut fk(
                        "class_enrollment",
                        "student_id",
                        "student_registration",
                        "person_id",
                    ))
                    .foreign_key(&mut fk("class_enrollment", "class_id", "class", "id"))
                    .take(),
            )
            .await?;
        manager
            .create_table(
                table("billing_account")
                    .col(id("id"))
                    .col(text("name").not_null())
                    .col(text("responsible_id").not_null())
                    .foreign_key(&mut person_fk("billing_account", "responsible_id"))
                    .take(),
            )
            .await?;
        manager
            .create_table(
                table("billing_account_member")
                    .col(id("person_id"))
                    .col(text("account_id").not_null())
                    .foreign_key(&mut person_fk("billing_account_member", "person_id"))
                    .foreign_key(&mut fk(
                        "billing_account_member",
                        "account_id",
                        "billing_account",
                        "id",
                    ))
                    .take(),
            )
            .await?;
        manager
            .create_table(
                table("charge")
                    .col(id("id"))
                    .col(text("student_id").not_null())
                    .col(text("billing_account_id").not_null())
                    .col(text("issued_to_id").not_null())
                    .col(text("description").not_null())
                    .col(text("due").not_null())
                    .col(integer("cents").not_null())
                    .col(integer("discount").not_null())
                    .col(text("payment"))
                    .check(col("cents").gt(0))
                    .check(col("discount").gte(0))
                    .check(col("discount").lt(col("cents")))
                    .foreign_key(&mut person_fk("charge", "student_id"))
                    .foreign_key(&mut fk(
                        "charge",
                        "billing_account_id",
                        "billing_account",
                        "id",
                    ))
                    .foreign_key(&mut person_fk("charge", "issued_to_id"))
                    .take(),
            )
            .await
    }

    async fn down(&self, _: &SchemaManager) -> Result<(), DbErr> {
        Err(DbErr::Migration("This migration cannot be reversed".into()))
    }
}

struct ClassSchedule;

impl MigrationName for ClassSchedule {
    fn name(&self) -> &str {
        "m0002_class_schedule"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for ClassSchedule {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("class"))
                    .add_column(text("schedule"))
                    .take(),
            )
            .await
    }

    async fn down(&self, _: &SchemaManager) -> Result<(), DbErr> {
        Err(DbErr::Migration("This migration cannot be reversed".into()))
    }
}

struct AcademicCycleSettings;

impl MigrationName for AcademicCycleSettings {
    fn name(&self) -> &str {
        "m0003_academic_cycle"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AcademicCycleSettings {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table_name = Alias::new("academic_cycle_settings");
        manager
            .create_table(
                Table::create()
                    .table(table_name.clone())
                    .col(integer("id").not_null().primary_key())
                    .col(integer("start_day").not_null())
                    .check(col("id").eq(1))
                    .check(col("start_day").between(1, 28))
                    .take(),
            )
            .await?;
        manager
            .exec_stmt(
                Query::insert()
                    .into_table(table_name)
                    .columns([Alias::new("id"), Alias::new("start_day")])
                    .values_panic([
                        1.into(),
                        crate::business::models::AcademicCycle::default()
                            .start_day()
                            .into(),
                    ])
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, _: &SchemaManager) -> Result<(), DbErr> {
        Err(DbErr::Migration("This migration cannot be reversed".into()))
    }
}

struct ChargeOrigin;

impl MigrationName for ChargeOrigin {
    fn name(&self) -> &str {
        "m0004_charge_origin"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for ChargeOrigin {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("charge"))
                    .add_column(text("origin"))
                    .take(),
            )
            .await
    }

    async fn down(&self, _: &SchemaManager) -> Result<(), DbErr> {
        Err(DbErr::Migration("This migration cannot be reversed".into()))
    }
}

struct TrialPrice;

impl MigrationName for TrialPrice {
    fn name(&self) -> &str {
        "m0005_trial_price"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for TrialPrice {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("academic_cycle_settings"))
                    .add_column(integer("trial_price_cents"))
                    .take(),
            )
            .await
    }

    async fn down(&self, _: &SchemaManager) -> Result<(), DbErr> {
        Err(DbErr::Migration("This migration cannot be reversed".into()))
    }
}

fn id(name: &str) -> ColumnDef {
    text(name).not_null().primary_key().take()
}

fn text(name: &str) -> ColumnDef {
    ColumnDef::new(Alias::new(name)).text().take()
}

fn integer(name: &str) -> ColumnDef {
    ColumnDef::new(Alias::new(name)).big_integer().take()
}

fn col(name: &str) -> Expr {
    Expr::col(Alias::new(name))
}

fn table(name: &str) -> TableCreateStatement {
    Table::create().table(Alias::new(name)).take()
}

fn person_fk(table: &str, column: &str) -> ForeignKeyCreateStatement {
    fk(table, column, "person", "id")
}

fn fk(table: &str, column: &str, parent: &str, key: &str) -> ForeignKeyCreateStatement {
    ForeignKey::create()
        .from(Alias::new(table), Alias::new(column))
        .to(Alias::new(parent), Alias::new(key))
        .take()
}
