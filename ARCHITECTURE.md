# Camadas do Maison Admin

Tudo continua local. O SQLite é acessado via SeaORM, com SQLx como driver e
Tokio restrito ao adaptador; GUI e negócio mantêm a interface síncrona.

```text
src/
  main.rs                 composição: escolhe e conecta os adaptadores
  lib.rs                  núcleo reutilizável, sem inicializar GPUI
  gui/
    mod.rs                telas, navegação, campos e notificações
  business/
    mod.rs                casos de uso e contrato Repository
    models.rs             pessoas, matrículas, inscrições e turmas
    finance.rs            cobranças, centavos, vencimento e baixa
    tests.rs              testes dos casos de uso com storage em memória
  storage/
    mod.rs                diretório padrão da instalação
    sqlite.rs             acesso transacional ao SQLite via SeaORM
    entities/             mapeamento SeaORM, um arquivo por entidade
    migration.rs          esquema via SeaORM Migration
```

## Direção das dependências

```text
GUI ───────────────> Negócio <────────────── Storage
                         ^
                         |
                 main conecta tudo
```

- **GUI** conhece os modelos e chama `Service`. Não conhece SQL, SeaORM
  nem o arquivo do banco. A exportação CSV e o clipboard ficam na GUI.
- **Negócio** valida as operações e depende apenas dos contratos de storage.
  Não importa GPUI, SeaORM, `dirs`, `std::fs` ou implementações de storage.
- **Storage** implementa os contratos definidos pelo negócio. Não decide se uma
  matrícula pode ser excluída ou se um pagamento pode ser registrado; aplica
  a gravação e propaga falhas.
- **main** escolhe entre abrir o app, mostrar a configuração inicial ou
  apresentar um erro. `startup.rs` guarda a configuração local e conecta o
  `SqliteRepository` à camada de negócio.

## Estado e falhas

`Service` é o dono do estado. A GUI recebe somente uma referência imutável.
Uma operação trabalha numa cópia, valida o conjunto, pede uma gravação
transacional e só então publica o novo estado.

Se a gravação falhar, o estado anterior permanece tanto no serviço quanto na
interface. O formulário não é limpo para aparentar sucesso.

Erros ao abrir o banco não são convertidos silenciosamente em dados padrão.

## Modelo de dados

- `person` guarda um e-mail e um telefone opcionais, ambos únicos na base.
  O app normaliza os contatos antes de gravar.
- `student_registration.person_id` é PK e FK. A matrícula representa a primeira
  entrada como aluno e registra a taxa única; não cria linha em `charge`.
  `class_enrollment` referencia a matrícula e a turma por ID, sem criar taxa.
- `teacher.person_id` também é PK e FK. Cada turma pode ter um professor;
  um professor pode lecionar em várias turmas. O papel não exige matrícula.
- `billing_account` tem um responsável. `billing_account_member` permite várias
  pessoas na conta e limita cada pessoa a uma conta ativa. O responsável pela
  conta não precisa ser participante nem ser o responsável geral na matrícula.
  Precisa ter e-mail e telefone cadastrados; novos vínculos de responsabilidade
  também exigem CPF. O modelo admite matrícula sem conta, mas a ficha desktop
  **Nova matrícula** exige responsável financeiro e grava o vínculo com a
  conta ao salvar. Uma nova cobrança exige vínculo ativo e CPF do responsável.
  `charge` guarda o aluno, a conta e o responsável na emissão, preservando o
  histórico quando o responsável ou o vínculo ativo muda.

## Inicialização do SQLite

O app aplica migrações pendentes com `sea-orm-migration`, numa única transação
com o registro de versão. Todas as tabelas e colunas novas usam nomes em inglês.
Bancos novos não recebem dados iniciais. O esquema anterior não é migrado
nem sobrescrito pelo app.

O assistente só aparece se `settings.json` não existir. As turmas informadas
pela pessoa são gravadas em uma única transação. O arquivo de configuração
só é publicado depois que o banco abre e as turmas são gravadas com sucesso.

## Contratos de storage

`Repository` carrega/grava o dataset completo. Esse contrato é intencionalmente
pequeno para a versão local; `save` precisa ser atômico. O SeaORM fica
no adaptador, sem reescrever as telas ou duplicar validações.

**Não confundir substituição de driver com sincronização:** um PostgreSQL
compartilhado por vários clientes exigirá autenticação, transações por operação
e uma política de concorrência. O contrato atual de substituição do snapshot
não deve ser usado como sincronização multiusuário. Esse passo é futuro.

As chamadas continuam síncronas nesta refatoração. Separar a execução em uma
tarefa de background é uma mudança posterior de coordenação da interface,
não uma razão para acoplar SQL novamente às telas.

## Testes

```sh
cargo test --lib   # negócio em memória + adaptadores locais, sem abrir janela
cargo test
cargo build
cargo fmt --all -- --check
```

Os testes em memória cobrem cadastro, taxa única, inscrição separada, papéis,
validação de preço/contrato, preservação de cobranças ao excluir inscrições,
baixa duplicada, resumo financeiro e falhas de persistência.

Os testes de storage usam diretórios temporários e cobrem a criação da base,
reabertura, chaves estrangeiras e preservação de arquivos corrompidos.
