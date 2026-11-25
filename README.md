# Maison Lumière — Administração desktop

Aplicação Rust + GPUI (`gpui-kit`) para o backoffice da secretaria.

## Interface desktop

- Janela com navegação lateral persistente e seção ativa destacada.
- Início em **Matrículas**, com indicadores e listagem.
- Cabeçalho de trabalho com ações de nova matrícula e exportação CSV.
- Áreas independentes: Matrículas, Financeiro, Turmas e planos, Mensagens, Dados e backups.
- Área de conteúdo redimensionável com rolagem; tabelas têm rolagem horizontal.
- Barra de status com contadores e situação do backup local.
- Formulários mantêm o preenchimento ao alternar entre seções.
- Tipografia de sistema, espaçamento compacto e roxo como cor de destaque.

### Atalhos (Windows)

| Atalho | Ação |
|---|---|
| Ctrl+N | Nova matrícula |
| Ctrl+1 | Matrículas |
| Ctrl+2 | Financeiro |
| Ctrl+, | Dados e backups |

## Dados e financeiro

A base principal é `%APPDATA%\MaisonLumiere\dados.sqlite3`. Se houver um
`dados.json` antigo, a primeira inicialização válida importa matrículas e turmas
em uma transação, atribui identificadores estáveis e mantém o JSON original intacto.
Erros de leitura interrompem a inicialização em vez de substituir os dados.

O financeiro permite cadastrar cobranças com descrição/competência, vencimento,
valor e desconto, e registrar baixa integral com data e forma de pagamento.
Valores financeiros são armazenados em centavos inteiros. Situações pendente,
vencida e paga são calculadas a partir do vencimento e do pagamento.
Matrículas com cobranças não podem ser excluídas.

Não há emissão bancária, envio automático de WhatsApp ou sincronização entre
computadores. A base continua local; esta versão não implementa uma base central online.

## Backup no Google Drive

1. Instale o [Google Drive para desktop](https://www.google.com/drive/download/) e entre na conta.
2. Acesse **Dados e backups → Escolher pasta de backup**.
3. Escolha uma pasta sincronizada pelo Drive, por exemplo `G:\Meu Drive\Maison`.

O app grava `maison-backup-latest.json` e uma cópia por dia,
`maison-backup-AAAA-MM-DD.json`, mantendo as últimas 30 cópias diárias.
Os arquivos são snapshots lógicos completos do estado salvo, incluindo financeiro,
não cópias do arquivo SQLite aberto. O app confirma a gravação local, não o upload
na nuvem: confira a sincronização no Google Drive.

Não coloque o banco SQLite ativo na pasta do Drive nem o abra simultaneamente
em vários computadores.

Em **Dados e backups** também é possível exportar e restaurar JSON.
A restauração pede confirmação e preserva o estado anterior em
`%APPDATA%\MaisonLumiere\antes-restauracao\<identificador>`.
Backups da versão web continuam aceitos, mas não contêm financeiro; restaurá-los
substitui o conjunto atual, inclusive as cobranças.

## Desenvolvimento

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
