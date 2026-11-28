# Integração do SeaORM no Maison Admin

O SeaORM é a camada de acesso aos dados. O banco continua sendo SQLite e o
SQLx continua por baixo do ORM, como driver. A aplicação não depende mais do
SQLx diretamente para montar consultas ou gravar registros.

```text
GUI → Service → contrato Repository
                     ↑
              SqliteRepository → entidades SeaORM → SQLx → SQLite
```

## Onde está cada parte

| Arquivo | Responsabilidade |
| --- | --- |
| [`Cargo.toml`](../Cargo.toml) | Habilita as macros, a integração com SQLite e o runtime Tokio do SeaORM. |
| [`src/storage/entities.rs`](../src/storage/entities.rs) | Mapeia pessoas, telefones, e-mails, professores, turmas, matrículas, inscrições e cobranças para suas tabelas. Os campos Rust são em inglês, mesmo quando a coluna SQL está em português. |
| [`src/storage/sqlite.rs`](../src/storage/sqlite.rs) | Configura a conexão, abre transações e converte entre entidades de persistência e modelos de negócio. |
| [`src/storage/schema.sql`](../src/storage/schema.sql) | Cria as tabelas, restrições e turmas de referência somente em um banco vazio. Não é uma migração. |
| [`src/business/mod.rs`](../src/business/mod.rs) | Mantém o contrato `Repository` e os casos de uso, sem importar SeaORM. |

## Como os dados passam pelo ORM

**Leitura:** `load` abre uma transação e chama `read_store`. Cada tabela é lida
com `Entity::find()`, ordenada e carregada com `.all()`. O repositório converte
as linhas em `Store` e valida o conjunto. A tela não dispara consultas ao
renderizar; continua lendo o estado em memória do `Service`.

**Gravação:** o serviço valida o próximo estado e chama `Repository::save`.
`write_store` usa `Entity::delete_many()` para remover os registros anteriores,
começando pelos dependentes, e `Entity::insert()` para inserir o novo estado,
começando pelas pessoas. Todas as operações usam a mesma transação. Se uma
inserção falhar, as exclusões e inserções anteriores também são desfeitas.
O serviço só publica o novo estado após a gravação ter sido confirmada.

**Formato e regras:** nenhuma tabela foi renomeada. Datas e os JSONs de detalhes
da inscrição e de baixa continuam nos mesmos formatos. As chaves estrangeiras
são aplicadas pelo SQLite; mapear uma relação no SeaORM facilita consultas,
mas não substitui as restrições do esquema.

## O que ficou fora desta mudança

- O SQL direto ficou restrito à consulta do catálogo SQLite e ao bootstrap
  com `schema.sql`. As consultas e gravações dos dados de negócio usam as
  entidades do SeaORM.
- O repositório ainda carrega e grava o estado completo. O ORM não converte
  esse fluxo automaticamente em atualizações por linha.
- Não há migrações, backup ou PostgreSQL nesta etapa. Um adaptador PostgreSQL
  pode reutilizar o contrato `Repository`, mas o bootstrap e a ordenação por
  `rowid` são específicos do SQLite, e um banco compartilhado exige uma
  estratégia de concorrência própria.

## Verificação

```sh
cargo test --locked
```

Os testes do adaptador usam arquivos temporários para verificar criação,
reabertura, relações, persistência de inscrição e pagamento e rollback quando
o SQLite rejeita uma inserção. Para praticar com um exemplo executável, veja
o [tutorial de SeaORM](seaorm-tutorial.md).
