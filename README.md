# Maison Lumière — Administração desktop

Aplicação Rust + GPUI (`gpui-kit`) para o backoffice da secretaria.

## Interface desktop

- Navegação lateral clara com uma lista única e a seção ativa destacada.
- Início na **Agenda**, que abre no dia atual e mostra turmas recorrentes,
  workshops e, separadamente, janelas de aulas particulares (não são reservas).
- A **Agenda** também mostra os totais de cobranças recebidas, a vencer e
  vencidas. Consultar outro dia não altera esses totais.
- **Matrículas** continua com indicadores e listagem.
- Matrículas oferece exportação CSV no cabeçalho e **Inscrever em turma**
  abaixo da lista, à direita.
- **Alunos** lista apenas quem tem inscrição em uma turma, com uma linha por
  aluno. **Inscrever em turma**, abaixo da lista à direita, abre a ficha de inscrição.
- Busca por nome, turma ou contato combinada com filtros de confirmação.
  Os indicadores e a exportação CSV continuam considerando todas as inscrições.
- Áreas independentes: Matrículas, Alunos, Cobranças e pagamentos, Contas de
  cobrança, Pessoas, Professores, Turmas e planos e Mensagens.
- Área de conteúdo redimensionável com rolagem; tabelas têm rolagem horizontal.
- Barra de status com contadores.
- Formulários mantêm o preenchimento ao alternar entre seções.
- Pessoas lista e permite editar cadastros existentes. Para cadastrar, comece em
  **Inscrever em turma** ou **Professores**. Professores também permite vincular uma
  pessoa existente sem criar matrícula.
- Situações de inscrição e cobrança têm rótulos coloridos, sem depender apenas da cor.
- Tipografia de sistema, espaçamento compacto e roxo como cor de destaque.

Veja as [referências e o roteiro de revisão da interface](docs/enterprise-ui.md).
As decisões acordadas estão no [arquivo mestre de regras de negócio](docs/regras-de-negocio.md).
Para comparar com a operação atual, consulte a
[revisão dos fluxos da secretaria](docs/revisao-regras-de-negocio.md).

### Atalhos (Windows)

| Atalho | Ação |
|---|---|
| Ctrl+N | Inscrever em turma |
| Ctrl+1 | Matrículas |
| Ctrl+2 | Cobranças e pagamentos |

## Configuração inicial

No primeiro acesso, escolha a pasta do banco local. O aplicativo sugere
`%APPDATA%\MaisonLumiere` e usa o arquivo `dados.sqlite3` na pasta escolhida.
Você pode cadastrar as primeiras turmas recorrentes no assistente (nome, valor,
categoria, dias e horário) ou cadastrá-las depois em **Turmas e planos**.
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

Em **Turmas e planos**, escolha uma pessoa no campo **Professor (opcional)**
ao cadastrar ou editar uma turma. Se precisar desvincular, selecione **Sem
professor** e salve. Uma pessoa pode lecionar em várias turmas, sem precisar
estar matriculada. Antes de vinculá-la, cadastre-a na seção **Professores**.

O tipo padrão é **Recorrente**, com seleção de dias da semana, horário fixo
de início e término e valor mensal.
Em **Turmas e planos → Ciclo letivo**, a secretaria pode mudar o dia que
inicia o mês letivo das turmas recorrentes (padrão: dia 10). A alteração
é salva na base local e não muda cobranças existentes.
**Workshop** e **Aula particular** têm horário diário fixo de início e término
e datas inicial e final inclusivas. Workshops têm valor por evento. Mutirões
já cadastrados passam a aparecer como workshops. A agenda bloqueia novas
sobreposições entre workshops e turmas recorrentes com grade completa. Para
aulas particulares, informe o preço por dia na turma e a quantidade de dias
na inscrição. O valor da inscrição é calculado automaticamente; a inscrição
registra a quantidade, mas não reserva datas individuais nem gera cobrança.
Turmas antigas que ainda não têm horário fixo continuam funcionando com o
formulário anterior até você preencher a grade em **Turmas e planos**.

A matrícula é o cadastro único da pessoa como aluna. A primeira inscrição cria a
matrícula; as próximas reutilizam o cadastro. Na primeira inscrição por workshop,
a taxa de matrícula fica dispensada. Para as demais matrículas a taxa de
matrícula ainda não gera cobrança automaticamente. Não é possível inscrever o
mesmo aluno duas vezes na mesma turma. Cancelar uma inscrição regular retira-a
da lista de inscrições ativas e preserva a matrícula e as cobranças, mesmo com
valores em aberto.
Para inscrever alguém que já está na base, selecione a pessoa existente no
formulário, mesmo quando ela não tem CPF cadastrado. A inscrição de um menor
exige um responsável pelo aluno com pelo menos 18 anos. Atualize datas de
nascimento em **Pessoas**, se necessário.

Inscrições em workshops geram cobranças vinculadas ao evento com o vencimento
informado na ficha. O aplicativo não oferece lançamento avulso. Para dar baixa,
escolha a cobrança, confira o valor, informe data e
forma de pagamento (Pix, crédito ou débito), anexe o comprovante de até 5 MiB e
confirme. O arquivo fica na base de dados e pode ser salvo novamente pela lista.
Valores financeiros são armazenados em centavos inteiros. Situações pendente,
vencida e paga são calculadas a partir do vencimento e do pagamento.
Em **Inscrever em turma**, escolha um responsável financeiro com CPF, e-mail e
telefone: o próprio aluno (usando os dados da ficha ou do cadastro selecionado),
outra pessoa existente, ou um novo responsável em um formulário separado.
Se quem paga também é o responsável pelo aluno, selecione ou cadastre a pessoa
em **Responsável pelo aluno** e escolha **O mesmo responsável pelo aluno** no
financeiro, sem preencher outro cadastro.
A matrícula mantém a conta atual se ela já tem o responsável escolhido,
reutiliza a conta única desse responsável ou cria uma se ele ainda não tem
nenhuma. O app não cria novas duplicidades. Contas duplicadas legadas não são
mescladas; resolva a titularidade em **Contas de cobrança** antes de criar um
novo vínculo. O vínculo e a inscrição são gravados juntos.
Contas antigas sem CPF no cadastro do responsável continuam acessíveis para
consulta e baixa de pagamentos. Para emitir novas cobranças, informe o CPF em
**Pessoas** ou escolha um responsável que já tenha CPF cadastrado.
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
