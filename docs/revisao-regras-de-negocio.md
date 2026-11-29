# Maison Lumière — como a secretaria opera hoje

As seções 1 a 6 descrevem a versão desktop a partir do código e apontam
melhorias. A seção 7 apresenta diagramas e detalhes da operação pretendida,
que ainda não está totalmente implementada. A referência para as decisões
vigentes é o [arquivo mestre de regras de negócio](regras-de-negocio.md).
Hoje, o aluno, o responsável e o professor não têm acesso próprio: a
secretaria executa os fluxos no app, com dados em uma base SQLite local.

## 1. Começar a operar

```mermaid
flowchart TD
    A["Abrir o app"] --> B{"Existe configuração local?"}
    B -->|Não| C["Escolher a pasta do banco"]
    C --> D["Adicionar turmas recorrentes iniciais ou deixar a lista vazia"]
    D --> E["Concluir configuração"]
    E -->|Sucesso| G["Abrir Matrículas"]
    E -->|Erro| H["Corrigir os dados no assistente e tentar de novo"]
    B -->|Sim| F{"Banco configurado disponível e legível?"}
    F -->|Sim| G
    F -->|Não| I["Exibir erro sem substituir o banco"]
```

Se a pasta já contiver uma base compatível com turmas, deixe a lista inicial
vazia para reutilizá-las. Sem nenhuma turma, a secretaria pode entrar no app,
mas precisa cadastrar uma em **Turmas e planos** antes de inscrever alguém.
O app não sincroniza dados entre computadores.

Fontes: [inicialização](../src/startup.rs#L37-L95) e [assistente](../src/gui/setup.rs#L98-L171).

## 2. Pessoa, matrícula, inscrição e cobrança não são a mesma coisa

```mermaid
erDiagram
    PESSOA ||--o| MATRICULA : "pode se tornar aluna"
    PESSOA o|--o{ MATRICULA : "pode ser responsável pelo aluno"
    PESSOA ||--o| PROFESSOR : "pode lecionar"
    PROFESSOR o|--o{ TURMA : "leciona em"
    MATRICULA ||--o{ INSCRICAO : "pode ter"
    TURMA ||--o{ INSCRICAO : "recebe"
    PESSOA ||--o{ CONTA : "responde financeiramente por"
    CONTA o|--o{ PESSOA : "reúne participantes"
    MATRICULA ||--o{ COBRANCA : "pode receber"
    CONTA ||--o{ COBRANCA : "é registrada na emissão"
    PESSOA ||--o{ COBRANCA : "é responsável na emissão"
    COBRANCA ||--o| PAGAMENTO : "recebe baixa integral"
```

- **Matrícula** é um registro único por aluno. Na primeira matrícula, o app
  registra a taxa de **R$ 50**, mas não gera cobrança nem registra recebimento.
- **Inscrição** vincula um aluno a uma turma. Tem valor, grade/plano,
  forma de pagamento informada, aceite do contrato e situação próprios.
- **Responsável pelo aluno** e **responsável financeiro** são vínculos
  independentes. Cada pessoa pode participar de uma só conta ativa; ser
  responsável por uma conta não exige participar dela.
- **Cobrança** é um lançamento separado. Guarda os IDs do aluno, da conta e
  do responsável na emissão, não os dados cadastrais congelados. Mover o aluno
  ou trocar o responsável não reatribui cobranças já lançadas.

Fontes: [modelos e vínculos](../src/business/models.rs#L235-L312),
[taxa da primeira matrícula](../src/business/mod.rs#L131-L168) e
[registro da cobrança](../src/business/mod.rs#L581-L606).

## 3. Matricular e inscrever em uma turma

```mermaid
flowchart TD
    A["Matrículas ou Alunos → Inscrever em turma"] --> B["Selecionar pessoa existente ou preencher novo cadastro"]
    B --> R["Se aplicável, escolher ou cadastrar o responsável pelo aluno"]
    R --> C["Escolher quem paga; é possível usar o mesmo responsável"]
    C --> D["Selecionar turma e forma de pagamento; aceitar contrato"]
    D --> E["Salvar inscrição"]
    E --> F{"Dados, conta e inscrição válidos?"}
    F -->|Não| G["Mostrar erro e manter a ficha preenchida"]
    G --> E
    F -->|Sim| H["Salvar matrícula se for a primeira, vínculo financeiro e inscrição em uma operação"]
    H --> I["Limpar ficha e mostrar sucesso; inscrição fica aguardando"]
```

**Como o app resolve a conta:** precisa de CPF, e-mail e telefone no cadastro
do responsável escolhido. Mantém a conta atual se o responsável for o mesmo;
senão, reutiliza a única conta dele ou cria uma se ele não tiver nenhuma. Se
houver várias e a conta atual não resolver, bloqueia o salvamento e orienta
vincular a pessoa antes em **Contas de cobrança**. Para pessoas já cadastradas,
use o seletor, inclusive quando não têm CPF. A autorização de imagem é opcional.
Se não houver turmas, a ficha oferece um atalho para **Turmas e planos**.

Se a mesma pessoa cuida do aluno e responde pela cobrança, selecione ou
cadastre-a em **Responsável pelo aluno** e escolha **O mesmo responsável pelo
aluno** no financeiro. O app usa a mesma pessoa para os dois vínculos.

**O que muda por turma:**

| Turma | Na inscrição |
| --- | --- |
| Recorrente | Mostra dias da semana e horário fixos; usa o valor mensal da turma. |
| Workshop | Mostra período com datas inclusivas e horário diário; usa o valor por evento. |
| Aula particular | Solicita quantidade de dias de 1 até o total do período inclusivo. Multiplica quantidade pelo preço por dia; não agenda datas individuais. |
| Legada sem grade fixa | Solicita plano e dias; o horário/observação é livre. O valor vem do plano escolhido. |

**Depois de salvar:** volte à lista pelo botão do cabeçalho. Na seção
**Matrículas**, a lista é de *inscrições*: pesquise por nome, turma ou
telefone e filtre por confirmação. **Aprovar inscrição** confirma
manualmente; **Voltar para análise** reabre a análise. O app ainda não
verifica a quitação da taxa para confirmar. **Forma prevista** indica o que
foi informado na ficha, não um pagamento recebido.
O app bloqueia novas inscrições repetidas do mesmo aluno na turma.
**Cancelar inscrição** nas turmas regulares avisa que cobranças em aberto
continuam devidas e, após confirmação, remove só a inscrição. Nas outras
modalidades, a ação continua sendo **Excluir inscrição**. **Alunos** lista
quem ainda tem alguma inscrição, inclusive pendente, uma vez por pessoa. Remover a última inscrição
tira a pessoa dessa lista, mas mantém a matrícula e não a remove de **Nova
cobrança**. Os indicadores de inscrições e o CSV não seguem os filtros; o CSV
inclui dados pessoais, como CPF e contatos.

Fontes: [ficha desktop](../src/gui/mod.rs#L1549-L1670),
[regras de vínculo e inscrição](../src/business/mod.rs#L296-L553),
[listagem e ações](../src/gui/mod.rs#L1705-L1789) e
[colunas do CSV](../src/business/models.rs#L576-L617).

## 4. Lançar cobrança e registrar recebimento

```mermaid
flowchart TD
    A["Nova cobrança → selecionar aluno matriculado"] --> B{"Tem conta ativa e responsável com CPF?"}
    B -->|Não| C["Vincular conta ou corrigir o cadastro em Pessoas"]
    C --> A
    B -->|Sim| D["Informar descrição ou competência, vencimento, valor e desconto opcional"]
    D --> E["Cadastrar cobrança local"]
    E --> F["Cobranças e pagamentos → preencher data e forma recebida"]
    F --> G["Na linha da cobrança, clicar em Registrar pagamento"]
    G --> H["Registrar baixa integral e marcar cobrança como paga"]
```

- O valor deve ser positivo e o desconto não pode atingir nem ultrapassar
  o valor. O app não exige inscrição confirmada ou mesmo atual para cobrar.
- Uma cobrança sem baixa está **Pendente** até o dia do vencimento, inclusive,
  e **Vencida** a partir do dia seguinte. Com baixa, fica **Paga**. A baixa
  só aceita data igual ou anterior a hoje, quita o líquido de uma vez e não
  pode ser repetida.
- Confirmar a inscrição não cria nem quita cobrança. Dar baixa não
  confirma inscrição. Contas legadas com responsável sem CPF podem consultar
  e dar baixa em cobranças existentes, mas não lançar novas.
- Não há emissão bancária nem geração automática de mensalidades. A seção
  **Mensagens** oferece modelos editáveis para copiar e colar no WhatsApp
  manualmente; ela não escolhe destinatário nem envia mensagens.

Fontes: [telas financeiras](../src/gui/mod.rs#L1300-L1507),
[regras de cobrança e baixa](../src/business/finance.rs#L27-L81) e
[modelos de mensagens](../src/gui/mod.rs#L1763-L1795).

## 5. Outros percursos da secretaria

| Objetivo | Caminho atual |
| --- | --- |
| Corrigir um cadastro | **Pessoas** → Buscar → **Editar** → alterar nome, CPF, e-mail ou telefone → **Salvar pessoa**. A tela não cria cadastros avulsos nem edita data de nascimento. CPF, e-mail e telefone, quando informados, são únicos na base após normalização. |
| Cadastrar professor e alocar numa turma | **Professores** → selecionar pessoa existente ou preencher novo cadastro → **Cadastrar professor**. Em **Turmas e planos**, criar ou editar turma → selecionar professor → salvar. A mesma pessoa pode lecionar em várias turmas sem ser aluna. |
| Manter a grade | **Turmas e planos** → nome, categoria, tipo, valor e grade → salvar. O término tem que ser posterior ao início; o sistema impede excluir turma com inscrição, inclusive pendente. Alterar a turma afeta os preços e horários de novas inscrições; as antigas preservam seus valores e horários cadastrados, mas mostram o nome atual da turma. |
| Gerenciar uma conta familiar | **Contas de cobrança** → criar conta com responsável cadastrado ou selecionar uma existente. Selecionar pessoa → **Vincular ou mover participante** ou **Definir como responsável**. A troca vale para novas cobranças. |

Fontes: [Pessoas](../src/gui/mod.rs#L1065-L1178),
[Contas](../src/gui/mod.rs#L1180-L1298),
[Professores e Turmas](../src/gui/mod.rs#L1798-L1945) e
[validação dos cadastros](../src/business/models.rs#L457-L549).

## 6. O que vale revisar

Os pontos abaixo foram identificados por leitura do código; aparência,
rolagem e navegação por teclado ainda precisam de conferência na janela nativa.

| Prioridade sugerida | O que acontece hoje | Recomendação |
| --- | --- | --- |
| Alta — financeiro | A ficha anuncia experimental de R$ 30 com crédito integral em até 5 dias e vencimento no dia 10. Não há registro da experimental, cálculo de crédito ou aplicação desse vencimento na cobrança. A taxa de matrícula fica registrada, mas fora dos recebíveis. | Registrar a experimental em um fluxo próprio. Gerar as cobranças a partir das inscrições, sem lançamento manual avulso. Confirmar as regras de preço, crédito e vencimento antes de aplicá-las. [Ficha](../src/gui/mod.rs#L1560-L1584) · [Lançamento](../src/gui/mod.rs#L1300-L1321) |
| Alta — baixa errada | Data e forma da baixa são campos globais, preenchidos antes de escolher a cobrança. O botão da linha grava direto e não limpa os campos; não há ação de estorno na tela. | Começar pela cobrança, mostrar aluno, competência e valor líquido, exigir conferência e anexo do comprovante e confirmar a baixa antes de gravar. Corrigir erros sem apagar histórico. [Registro e tela](../src/gui/mod.rs#L1346-L1506) |
| Alta — conta ambígua | Quando o responsável tem várias contas, a ficha manda fazer o vínculo antes. Se o aluno é uma pessoa nova, ele ainda não existe em **Contas de cobrança** e a tentativa que falha não o cadastra. | Limitar a uma conta por responsável financeiro. A ficha deve reutilizá-la ou criá-la se ainda não existir, sem exigir a escolha de conta. Mostrar quando a inscrição moverá o aluno para outra conta. [Vínculo](../src/business/mod.rs#L298-L405) |
| Família — resolvido na ficha | O campo de texto livre foi substituído por seleção ou cadastro de uma pessoa. A opção **O mesmo responsável pelo aluno** reutiliza o cadastro nos dois papéis. | Cadastros duplicados anteriores não são mesclados automaticamente. [Responsáveis](../src/business/mod.rs#L340-L379) · [Unicidade](../src/business/models.rs#L457-L479) |
| Alta — situação da inscrição | A lista mostra **Forma prevista** e oferece **Aprovar inscrição** ou **Voltar para análise**. A confirmação ainda é manual, independente da baixa. | Vincular a cobrança da taxa à matrícula para identificar se falta a quitação (quando devida) ou a aprovação. [Situação](../src/business/mod.rs#L531-L545) |
| Dupla inscrição e cancelamento — aplicado | Novas inscrições duplicadas são bloqueadas. **Cancelar inscrição** na turma regular mantém a matrícula e as cobranças, sem exigir a quitação. | Duplicidades antigas não são removidas automaticamente. A exclusão atual não mantém histórico da inscrição. [Inclusão e exclusão](../src/business/mod.rs#L459-L553) |
| Nomes e descoberta — aplicado | **Inscrever em turma** abre a mesma ficha em **Matrículas** e **Alunos**. A ficha indica se será criada uma matrícula e oferece atalho para **Turmas e planos** quando não há turma cadastrada. | Não há cadastro avulso em **Pessoas**. [Ficha](../src/gui/mod.rs#L1549-L1605) |

## 7. Fluxos acordados — implementação parcial

### Inscrição e financeiro

```mermaid
flowchart TD
    A["Secretaria solicita inscrição na turma"] --> B{"O aluno já tem inscrição na turma?"}
    B -->|Sim| C["Bloquear inscrição duplicada"]
    B -->|Não| D{"É menor de idade e está sem responsável maior de idade?"}
    D -->|Sim| E["Solicitar responsável maior de idade"]
    E --> D
    D -->|Não| F{"Workshop ou turma regular?"}
    F -->|Workshop| G["Coletar dados e matricular pela inscrição, sem taxa de matrícula"]
    F -->|Turma regular| H{"Taxa quitada ou dispensada por matrícula via workshop?"}
    H -->|Não| I["Aguardar pagamento da taxa"]
    I --> H
    H -->|Sim| J{"Secretaria aprovou?"}
    J -->|Não| K["Manter inscrição sem confirmação"]
    J -->|Sim| L["Confirmar inscrição na turma regular"]
```

- **Turma regular:** a confirmação exige aprovação da secretaria e quitação
  da taxa de matrícula quando devida. A baixa, sozinha, não confirma.
- **Workshop:** a inscrição já serve como matrícula e coleta os dados da
  pessoa. O valor da inscrição no evento é separado da taxa de matrícula.
  Quem entrou por workshop não paga taxa de matrícula se depois passar a
  frequentar uma turma regular.
- **Financeiro:** não há criação manual de cobranças. O sistema gera cada
  cobrança a partir da inscrição que lhe deu origem. Só as mensalidades de
  turmas regulares são recorrentes; taxa de matrícula (quando devida),
  workshop, particular e experimental (salvo cortesia) geram cobranças
  pontuais nos respectivos fluxos de inscrição. Gerar a cobrança e registrar
  o recebimento são operações distintas.
- **Conta de cobrança:** cada responsável financeiro pode ter no máximo uma
  conta, que pode reunir vários alunos. Ao inscrever, o sistema reutiliza
  a conta do responsável escolhido ou cria uma se ainda não existir.
  Cada aluno mantém um único vínculo de conta ativo. Mudar esse vínculo
  não reatribui cobranças já geradas.
- **Menores** devem ter um responsável pelo aluno que seja maior de idade.
- **Turma** não pode ter duas inscrições do mesmo aluno.

### Confirmar o recebimento e dar baixa

1. A secretaria seleciona a cobrança e confere aluno, competência e valor.
2. Informa a data e a forma do pagamento recebido: **Pix**, **cartão de
   crédito** ou **cartão de débito**. A Maison não aceita dinheiro físico.
3. Confere o comprovante da transação e anexa o arquivo ao recebimento da
   cobrança. A referência da transação, sozinha, não substitui o anexo.
4. Confirma a baixa. Sem anexo ou sem confirmação, a cobrança não é marcada
   como paga.

Confirmar a baixa não substitui a aprovação da inscrição pela secretaria
nem equivale à emissão de uma nota fiscal.

### Inscrição em aula experimental

```mermaid
flowchart TD
    A["Secretaria inicia inscrição em aula experimental"] --> B["Identificar a pessoa e a aula"]
    B --> C["Registrar a inscrição experimental no sistema"]
    C --> D{"Há cortesia ou desconto com aval do professor?"}
    D -->|Não| E["Gerar cobrança integral vinculada à inscrição experimental"]
    D -->|Desconto| F["Gerar cobrança com desconto vinculada à inscrição experimental"]
    D -->|Cortesia| G["Registrar a cortesia na inscrição, sem gerar cobrança"]
```

A experimental tem fluxo próprio e é paga por padrão, inclusive para alunos
já matriculados em outras turmas. A secretaria só pode conceder desconto ou
cortesia com aval do professor. Mesmo com cortesia, a inscrição fica
registrada no sistema. O valor e a regra de eventual crédito na primeira
mensalidade ainda precisam ser confirmados.

### Cancelamento de frequência em turma regular

```mermaid
flowchart TD
    A["Aluno solicita cancelamento na turma regular"] --> B["Desfazer a inscrição sem esperar a quitação"]
    B --> C["Interromper novas mensalidades dessa inscrição"]
    B --> D["Manter as cobranças já lançadas e continuar cobrando as que estiverem em aberto"]
```

O cancelamento é feito no momento do pedido, mesmo se houver cobranças em
aberto. Ele interrompe novas mensalidades da inscrição, mas não cancela nem
perdoa o que já foi lançado. Esta regra vale apenas para turmas regulares.
As regras de cancelamento para workshops e aulas particulares serão
definidas depois.

### Agenda de aula particular

```mermaid
flowchart TD
    A["Secretaria consulta a agenda única da Maison"] --> B{"O horário está ocupado ou reservado?"}
    B -->|Sim| C["Bloquear a opção e procurar outro horário"]
    C --> A
    B -->|Não| D["Reservar provisoriamente o horário na agenda da Maison"]
    D --> E{"Professor confirmou e pagamento antecipado foi registrado?"}
    E -->|Ainda falta algum| F["Manter reserva provisória sem confirmar a aula"]
    F --> E
    E -->|Sim| G["Converter a reserva em agendamento confirmado"]
```

A Maison tem uma única sala: o conflito é na agenda da escola inteira, mesmo
quando o professor é outro. A reserva provisória bloqueia o horário para
outros agendamentos enquanto a secretaria aguarda a confirmação do professor
ou o pagamento antecipado. Ela só confirma a particular quando os dois
requisitos forem cumpridos. A inscrição da particular dá origem a uma
cobrança pontual, cujo pagamento antecipado deve constar no financeiro.
Hoje o app registra apenas a quantidade de dias contratados.

### Escopo fiscal do sistema

A escolha do regime tributário da Maison será tratada posteriormente com
orientação do Sebrae. O app não deve presumir um regime, calcular tributos
nem automatizar a emissão de NFS-e antes da validação das regras aplicáveis.

No financeiro, manter separados a inscrição, a cobrança gerada pelo sistema
e o recebimento. Guardar o período ou a data do serviço e a data do
recebimento, que podem ser diferentes. Se uma baixa for registrada na
cobrança errada, corrigir o vínculo preservando a data original do
recebimento e registrando quem corrigiu, quando e por quê. Essa correção
não devolve dinheiro nem cancela nota fiscal.

Quando as exigências fiscais forem definidas, o sistema poderá vincular as
referências das NFS-e e exportar os dados necessários para a contabilidade
sem confundir emissão fiscal com cobrança ou baixa.

### Pontos ainda em aberto

1. **Mensalidades e experimental:** o vencimento continua no dia 10? Se o
   valor de R$ 30 e o crédito em até 5 dias continuarem valendo, o prazo conta
   da aula ou do pagamento? Em caso de desconto na experimental, o crédito
   corresponde ao valor efetivamente pago?
2. **Cancelamento regular:** precisamos manter histórico consultável da
   inscrição desfeita?
3. **Agenda:** por quanto tempo a reserva provisória bloqueia a sala e quando
   deve ser liberada? Como a secretaria registra a confirmação do professor?
4. **Confirmação da inscrição regular:** qual vencimento usar para a taxa de
   matrícula quando ela passar a gerar cobrança? Como identificar taxas já
   pagas nos cadastros antigos, que não têm vínculo com uma cobrança?
