# Camadas do Maison Admin

Tudo continua local. Esta organização não introduz API, nuvem, runtime async
ou mudança de driver. O banco e o formato dos backups existentes são preservados.

```text
src/
  main.rs                 composição: escolhe e conecta os adaptadores
  lib.rs                  núcleo reutilizável, sem inicializar GPUI
  gui/
    mod.rs                telas, navegação, campos e notificações
  business/
    mod.rs                casos de uso e contratos Repository / Files
    models.rs             matrículas, turmas, preços e snapshot portável
    finance.rs            cobranças, centavos, vencimento e baixa
    tests.rs              testes dos casos de uso com storage em memória
  storage/
    mod.rs                diretório padrão da instalação
    sqlite.rs             SQLite, transações e migração do JSON legado
    local.rs              configuração, importação, exportação e backups
```

## Direção das dependências

```text
GUI ───────────────> Negócio <────────────── Storage
                         ^
                         |
                 main conecta tudo
```

- **GUI** conhece os modelos e chama `Service`. Não conhece SQL, `rusqlite`,
  o nome do arquivo do banco ou como gravar os dados. Diálogos de arquivo e
  clipboard continuam aqui porque são interação com o usuário.
- **Negócio** valida as operações e depende apenas dos contratos de storage.
  Não importa GPUI, `rusqlite`, `dirs`, `std::fs` ou implementações de storage.
  A serialização JSON do snapshot portável está nos modelos, não no driver SQL.
- **Storage** implementa os contratos definidos pelo negócio. Não decide se uma
  matrícula pode ser excluída ou se um pagamento pode ser registrado; aplica
  a gravação e propaga falhas.
- **main** é o único ponto que escolhe `SqliteRepository` e `LocalFiles`.

## Estado e falhas

`Service` é o dono do estado. A GUI recebe somente uma referência imutável.
Uma operação trabalha numa cópia, valida o conjunto, pede uma gravação
transacional e só então publica o novo estado.

Se a gravação falhar, o estado anterior permanece tanto no serviço quanto na
interface. O formulário não é limpo para aparentar sucesso.

Depois de um commit, o serviço tenta o backup automático. Se o Drive/pasta
estiver indisponível, a operação continua salva e a falha do backup é exposta
separadamente. Falhas de configuração não substituem a pasta ativa.

A restauração valida o snapshot, exige uma cópia de segurança dos dados atuais
e só então substitui o conjunto. Erros ao abrir banco ou configuração não são
convertidos silenciosamente em dados padrão.

## Contratos de storage

`Repository` carrega/grava o dataset completo. Esse contrato é intencionalmente
pequeno para a versão local; `save` precisa ser atômico. Trocar `rusqlite` por
`sqlx` com SQLite exige implementar esse contrato e mudar a composição em main,
não reescrever as telas ou duplicar validações.

`Files` cuida da configuração e dos arquivos auxiliares. O destino de backup
pode mudar sem alterar o repositório principal.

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

Os testes em memória cobrem cadastro, validação de preço/contrato,
exclusão bloqueada por cobranças, baixa duplicada, resumo financeiro,
falhas de persistência, falhas de backup/configuração e restauração segura.

Os testes de storage usam diretórios temporários e cobrem migração uma única vez,
reabertura do SQLite, backup/restauração, rotação de cópias, configuração inválida
e preservação de arquivos corrompidos.
