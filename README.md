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

## Configuração inicial

No primeiro acesso, escolha a pasta do banco local. O aplicativo sugere
`%APPDATA%\MaisonLumiere` e usa o arquivo `dados.sqlite3` na pasta escolhida.
Você pode cadastrar as primeiras turmas no assistente (nome, valor e
categoria) ou deixar a lista vazia e cadastrá-las depois em **Turmas e planos**.
Para usar um banco compatível que já tem turmas, escolha a pasta dele e deixe
a lista vazia; o assistente não substitui as turmas existentes.

Depois de concluir, o app grava a pasta escolhida em
`%APPDATA%\MaisonLumiere\settings.json` e abre o mesmo banco nas próximas
execuções. Se o banco configurado estiver indisponível, o app exibe um erro
em vez de criar outro banco.

## Dados e financeiro

O app aplica as migrações do SeaORM ao abrir o banco. Não há turmas
pré-cadastradas: só são criadas as que você informar no assistente ou no app.
A base de desenvolvimento anterior não é migrada. Se precisar recriá-la,
feche o aplicativo, mova `dados.sqlite3` e, se existir, `settings.json` para
outro local. Depois abra o app e conclua a configuração inicial.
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
Em **Financeiro → Cadastro e contatos**, cadastre ou atualize uma pessoa.
Cada pessoa pode ter um e-mail e um telefone, ambos únicos na base. Um
responsável por cobrança precisa ter os dois. Em **Contas de cobrança**,
crie a conta, escolha seu responsável e vincule os participantes. A matrícula
cria uma conta individual apenas se a pessoa já tem os dois contatos e ainda
não tem conta. Alunos sem conta podem se matricular, mas precisam de vínculo
antes da primeira cobrança.
O responsável pela conta pode ser diferente do responsável pelo aluno na
matrícula. Cada cobrança guarda o aluno, a conta e o responsável na emissão;
mover o aluno ou mudar o responsável só afeta novas cobranças.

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
