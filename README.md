# Maison Lumière — Administração desktop

Aplicação Rust + GPUI (`gpui-kit`) para o backoffice da secretaria.

## Interface desktop

- Janela com navegação lateral persistente e seção ativa destacada.
- Início em **Matrículas**, com indicadores e listagem.
- Cabeçalho de trabalho com ações de nova matrícula e exportação CSV.
- Áreas independentes: Matrículas, Financeiro, Turmas e planos, Mensagens.
- Área de conteúdo redimensionável com rolagem; tabelas têm rolagem horizontal.
- Barra de status com contadores.
- Formulários mantêm o preenchimento ao alternar entre seções.
- Tipografia de sistema, espaçamento compacto e roxo como cor de destaque.

### Atalhos (Windows)

| Atalho | Ação |
|---|---|
| Ctrl+N | Nova matrícula |
| Ctrl+1 | Matrículas |
| Ctrl+2 | Financeiro |

## Dados e financeiro

A base é `%APPDATA%\MaisonLumiere\dados.sqlite3`. O app cria o esquema e as
turmas de referência ao abrir um banco vazio. Não há migrações nesta fase.
A tela de Matrículas permite exportar a listagem em CSV.

A matrícula é o cadastro único da pessoa como aluna. A taxa é registrada nesse
cadastro, sem gerar uma cobrança no financeiro. As inscrições vinculam o aluno
às turmas; excluir uma inscrição não exclui a matrícula nem as cobranças.
Para inscrever alguém que já está na base, selecione a pessoa existente no
formulário, mesmo quando ela não tem CPF cadastrado.

O financeiro permite cadastrar cobranças com descrição/competência, vencimento,
valor e desconto, e registrar baixa integral com data e forma de pagamento.
Valores financeiros são armazenados em centavos inteiros. Situações pendente,
vencida e paga são calculadas a partir do vencimento e do pagamento.
Cada cobrança guarda o aluno e a pessoa responsável por ela. A troca de
responsável financeiro não altera cobranças já registradas.

Não há emissão bancária, envio automático de WhatsApp ou sincronização entre
computadores. A base continua local; esta versão não implementa uma base central online.

## Desenvolvimento

A persistência usa SeaORM. Veja o [guia da implementação](docs/seaorm-implementation.md)
e o [tutorial com exemplos do projeto](docs/seaorm-tutorial.md).

```sh
cargo run
cargo build
cargo test
cargo build --release
```

Feche o executável em execução antes de recompilar no Windows.
O binário de distribuição fica em `target/release/maison-admin.exe`.

## Instalador Windows

Requer [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
```

Gera `dist\MaisonLumiere-Setup-<versão>.exe`. Instala por usuário, cria atalhos
e não apaga `%APPDATA%\MaisonLumiere` na desinstalação.
Para atualizar, aumente a versão no `Cargo.toml` e gere novamente.
