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
| [`src/storage/entities/`](../src/storage/entities/) | Um arquivo por entidade SeaORM, com tabelas e colunas em inglês. |
| [`src/storage/sqlite.rs`](../src/storage/sqlite.rs) | Configura a conexão, abre transações e converte entre entidades de persistência e modelos de negócio. |
| [`src/storage/migration.rs`](../src/storage/migration.rs) | Define o esquema com `sea-orm-migration`, sem arquivos SQL nem dados iniciais. |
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

**Formato e regras:** datas e JSONs de inscrição e baixa mantêm os formatos
anteriores. As chaves estrangeiras são aplicadas pelo SQLite; mapear uma relação
no SeaORM facilita consultas, mas não substitui as restrições do esquema.
O esquema exige e-mail em minúsculas e telefone sem formatação, quando
preenchidos. Ambos têm restrições `UNIQUE` na tabela `person`.

## O que ficou fora desta mudança

- O repositório ainda carrega e grava o estado completo. O ORM não converte
  esse fluxo automaticamente em atualizações por linha.
- Não há backup automático nem PostgreSQL nesta etapa. Um adaptador PostgreSQL
  pode reutilizar o contrato `Repository`, mas a ordenação por
  `rowid` é específica do SQLite, e um banco compartilhado exige uma
  estratégia de concorrência própria.

## Verificação

```sh
cargo test --locked
```

Os testes do adaptador usam arquivos temporários para verificar criação,
reabertura, relações, persistência de inscrição e pagamento e rollback quando
o SQLite rejeita uma inserção. Para praticar com um exemplo executável, veja
o [tutorial de SeaORM](seaorm-tutorial.md).
