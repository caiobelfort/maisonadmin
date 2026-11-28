//! Mapeamento do esquema SQLite. O domínio não depende destas entidades.

pub(super) mod person {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "pessoa")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        #[sea_orm(column_name = "nome")]
        pub name: String,
        #[sea_orm(column_name = "nascimento")]
        pub birth_date: String,
        pub cpf: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod person_phone {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "pessoa_telefone")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        #[sea_orm(column_name = "pessoa_id")]
        pub person_id: String,
        #[sea_orm(column_name = "numero")]
        pub number: String,
        #[sea_orm(column_name = "tem_whatsapp")]
        pub has_whatsapp: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {
        #[sea_orm(
            belongs_to = "super::person::Entity",
            from = "Column::PersonId",
            to = "super::person::Column::Id"
        )]
        Person,
    }

    impl Related<super::person::Entity> for Entity {
        fn to() -> RelationDef {
            Relation::Person.def()
        }
    }

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod person_email {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "pessoa_email")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        #[sea_orm(column_name = "pessoa_id")]
        pub person_id: String,
        #[sea_orm(column_name = "endereco")]
        pub address: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod teacher {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "professor")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false, column_name = "pessoa_id")]
        pub person_id: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod class {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "turma")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        #[sea_orm(column_name = "professor_id")]
        pub teacher_id: Option<String>,
        #[sea_orm(column_name = "nome")]
        pub name: String,
        #[sea_orm(column_name = "valor")]
        pub amount: f64,
        #[sea_orm(column_name = "categoria")]
        pub category: String,
        #[sea_orm(column_name = "posicao")]
        pub position: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod student_registration {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "matricula")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false, column_name = "pessoa_id")]
        pub person_id: String,
        #[sea_orm(column_name = "responsavel_id")]
        pub guardian_id: Option<String>,
        #[sea_orm(column_name = "responsavel_financeiro_id")]
        pub payer_id: Option<String>,
        #[sea_orm(column_name = "cadastrada_em")]
        pub registered_at: String,
        #[sea_orm(column_name = "taxa_centavos")]
        pub fee_cents: Option<i64>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod class_enrollment {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "inscricao_turma")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        #[sea_orm(column_name = "aluno_id")]
        pub student_id: String,
        #[sea_orm(column_name = "turma_id")]
        pub class_id: String,
        #[sea_orm(column_name = "posicao")]
        pub position: i64,
        #[sea_orm(column_name = "detalhes")]
        pub details: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod charge {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "cobranca")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        #[sea_orm(column_name = "aluno_id")]
        pub student_id: String,
        #[sea_orm(column_name = "responsavel_financeiro_id")]
        pub payer_id: String,
        #[sea_orm(column_name = "descricao")]
        pub description: String,
        #[sea_orm(column_name = "vencimento")]
        pub due: String,
        #[sea_orm(column_name = "valor_centavos")]
        pub cents: i64,
        #[sea_orm(column_name = "desconto_centavos")]
        pub discount: i64,
        #[sea_orm(column_name = "pagamento")]
        pub payment: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
