# Tutorial: SeaORM no código do Maison Admin

Você vai percorrer o CRUD de uma pessoa e consultar a relação entre um
telefone e seu titular. Os exemplos rodam em um banco temporário, sem usar o
banco do aplicativo.

```sh
cargo test --locked seaorm_tutorial_crud
cargo test --locked real_sqlite_enforces_references_and_persists_person_roles
```

Abra os testes em [`src/storage/sqlite.rs`](../src/storage/sqlite.rs) e o
mapeamento em [`src/storage/entities/person.rs`](../src/storage/entities/person.rs).

## 1. Comece pelo mapeamento

No módulo `person`, o `#[derive(DeriveEntityModel)]` liga o `Model` à tabela
`pessoa`. `#[sea_orm(column_name = "nome")]` diz que o campo Rust `name` lê e
grava a coluna SQL `nome`. O `id` é chave primária sem incremento automático:
o app fornece seu valor.

| Tipo | Para que serve |
| --- | --- |
| `person::Entity` | Inicia operações contra a tabela, como `find` e `delete_by_id`. |
| `person::Model` | Representa uma linha lida, com valores Rust comuns. |
| `person::ActiveModel` | Representa os valores que você quer inserir ou modificar. |
| `person::Column` | Referencia colunas em filtros e ordenações sem escrever seus nomes SQL. |

## 2. Insira e consulte

No teste `seaorm_tutorial_crud`, `db.begin()` abre uma transação e `&tx` indica
onde executar cada operação. O trecho abaixo usa `ActiveModelTrait`,
`EntityTrait`, `QueryFilter` e `ColumnTrait`.

```rust
let created = person::ActiveModel {
    id: Set("tutorial-person".into()),
    name: Set("Ana".into()),
    birth_date: Set(String::new()),
    cpf: Set(None),
    email: Set(None),
    phone: Set(None),
}
.insert(&tx)
.await?;

let found = person::Entity::find()
    .filter(person::Column::Name.eq("Ana"))
    .one(&tx)
    .await?;
```

`Set(None)` grava `NULL`; `NotSet` deixa o campo fora da operação. `find()` só
monta a consulta. `.one(&tx).await` é que a executa e retorna `Option<Model>`.
Para procurar pela chave primária, prefira `find_by_id(created.id.clone())`;
para retornar uma lista, use `.all(&tx)`.

No código de produção, `read_store` carrega as turmas com
`class::Entity::find().order_by_asc(class::Column::Position).all(db)`.

## 3. Atualize e exclua

Com um `Model` em mãos, `IntoActiveModel` prepara a linha para atualização.
Os campos lidos começam como `Unchanged`; marque com `Set` apenas o que
deseja alterar. No teste, você pode acompanhar:

```rust
let mut changes = model.into_active_model();
changes.name = Set("Ana Silva".into());
let updated = changes.update(&tx).await?;

let result = person::Entity::delete_by_id(updated.id)
    .exec(&tx)
    .await?;
assert_eq!(result.rows_affected, 1);
```

O teste usa CRUD por linha para ensinar a API. Já `write_store`, no app, usa
o contrato de gravação do estado completo e insere com `exec_without_returning`
porque não precisa reler cada linha. O teste chama `rollback()` ao final;
no fluxo de produção, `commit()` confirma a gravação.

## 4. Valide contatos e referências

O teste `real_sqlite_enforces_references_and_persists_person_roles` insere
linhas pelo SeaORM para verificar que o SQLite rejeita contatos duplicados e
um professor cujo `person_id` não corresponde a uma pessoa.

**Exercício:** no teste de CRUD, experimente trocar `.eq("Ana")` por um nome
que não existe e verifique `is_none()`. Em seguida, use `find_by_id` para
recuperar a pessoa pelo ID, sem depender do nome.
