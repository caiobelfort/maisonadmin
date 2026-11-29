# Regras de negócio da Maison Lumière

Este é o **arquivo mestre** das regras acordadas para a Maison. Ele descreve
como a operação deve funcionar, não o que o aplicativo já implementa. Para
comparar com o comportamento atual e consultar os diagramas, veja a
[revisão dos fluxos da secretaria](revisao-regras-de-negocio.md).

Registre novas decisões aqui e atualize os fluxos afetados. Os pontos em
aberto no fim do documento não são regras aprovadas.
Para acompanhar as lacunas do aplicativo e os critérios de aceite, consulte
as [especificações em revisão](revisao/README.md).

## 1. Pessoas, matrículas e inscrições

| ID | Regra |
| --- | --- |
| **MAT-01** | A primeira inscrição de uma pessoa na Maison cria sua matrícula, seja em turma regular, workshop, aula particular ou experimental. Inscrições posteriores reutilizam a matrícula. Criar a matrícula e cobrar a taxa de matrícula são operações diferentes. |
| **MAT-02** | A matrícula identifica a pessoa como aluna da Maison. A inscrição identifica a participação em uma turma ou atividade. O mesmo aluno não pode ter duas inscrições na mesma turma ao mesmo tempo. |
| **MAT-03** | Aluno menor de idade deve ter um responsável maior de idade. O responsável pelo aluno e o responsável financeiro podem ser pessoas diferentes. Se forem a mesma pessoa, os dois papéis devem usar o mesmo cadastro. |
| **MAT-04** | Na ficha **Inscrever em turma**, a secretaria deve saber se será criada uma matrícula ou reutilizada uma existente. Se não houver turma cadastrada, a ficha deve orientar a secretaria a abrir **Turmas e planos**. |

## 2. Turmas regulares

| ID | Regra |
| --- | --- |
| **REG-01** | A inscrição só é confirmada com a aprovação da secretaria e, quando devida, a quitação da taxa de matrícula. A baixa da taxa, sozinha, não confirma a inscrição. A tela deve mostrar o que falta: quitação, aprovação ou ambas. |
| **REG-02** | A taxa de matrícula, quando devida, é única por aluno, não por turma. Quem já a quitou não paga novamente ao se inscrever em outra turma. A secretaria reconhece taxas antigas por baixa manual com comprovante. Quem entrou pela primeira vez por workshop segue a dispensa da regra **WKS-01**. |
| **REG-03** | O pedido de cancelamento desfaz a inscrição regular sem aguardar a quitação e interrompe novas mensalidades daquela inscrição. A matrícula é mantida. Cobranças já lançadas não são canceladas nem perdoadas: as que estiverem em aberto continuam devidas. |
| **REG-04** | As mensalidades de turmas recorrentes são pagas antecipadamente. Quando a inscrição cai na janela do desconto automático, o sistema aplica **50% diretamente na primeira mensalidade**. O desconto automático não se repete nem afeta a taxa de matrícula. O corte exato da janela precisa ser confirmado. |
| **REG-05** | O mês letivo das turmas recorrentes usa um dia de virada configurável, com padrão no **dia 10**. O dia da virada inicia o novo ciclo e não pertence ao anterior. A configuração é única para a base da Maison e fica em **Turmas e planos**. São aceitos dias de 1 a 28 para que exista uma virada em todos os meses. Alterar o ciclo não altera cobranças existentes. |

## 3. Workshops e aulas experimentais

| ID | Regra |
| --- | --- |
| **WKS-01** | A inscrição no workshop coleta os dados da pessoa e serve como matrícula se for sua primeira inscrição. Cobra-se a inscrição no evento, sem taxa de matrícula separada. Se a pessoa entrar depois numa turma regular, a taxa de matrícula também é dispensada. |
| **EXP-01** | A aula experimental tem fluxo próprio de inscrição. O sistema registra a inscrição mesmo em caso de cortesia. |
| **EXP-02** | A experimental tem preço fixo, definido pela secretaria em **Configurações**, e é paga por padrão, inclusive para alunos já matriculados em outras turmas. A secretaria só pode conceder desconto ou cortesia com aval do professor. Com desconto, o sistema gera a cobrança pelo valor reduzido; com cortesia, registra a exceção na inscrição sem gerar cobrança. |

## 4. Aulas particulares e agenda

| ID | Regra |
| --- | --- |
| **AGE-01** | A Maison tem uma única sala. O conflito é verificado na agenda da escola inteira, não apenas na agenda do professor. Um horário ocupado ou reservado não está disponível para outro agendamento. |
| **AGE-02** | A secretaria registra datas e horários específicos para a particular e reserva provisoriamente o horário livre enquanto aguarda a confirmação do professor ou o pagamento. A reserva bloqueia a sala, mas não confirma a aula. Se o dia cadastrado passar sem confirmação, a reserva expira. |
| **AGE-03** | A secretaria consulta a disponibilidade pessoal do professor. Só confirma a particular quando o professor confirma a disponibilidade e o pagamento antecipado está registrado no financeiro. |

## 5. Contas, cobranças e baixas

| ID | Regra |
| --- | --- |
| **FIN-01** | Cada responsável financeiro pode ter no máximo uma conta de cobrança, que pode reunir vários alunos. Cada aluno tem no máximo um vínculo de conta ativo. A inscrição reutiliza a conta do responsável escolhido ou cria uma se ainda não existir. |
| **FIN-02** | O responsável financeiro deve ter CPF, e-mail e telefone no cadastro. Mudar a conta do aluno ou o responsável não reatribui cobranças já geradas: elas preservam o aluno, a conta e o responsável da emissão. |
| **FIN-03** | Não há cobrança manual avulsa. O sistema gera as cobranças e as vincula à inscrição de origem. Só as mensalidades de turmas regulares são recorrentes. Taxa de matrícula quando devida, inscrição de workshop, particular e experimental não isenta por cortesia são cobranças pontuais. |
| **FIN-04** | A Maison aceita Pix, cartão de crédito e cartão de débito. Não aceita dinheiro físico. |
| **FIN-05** | Para dar baixa, a secretaria seleciona a cobrança, confere aluno, competência e valor, informa data e forma do recebimento, confere e anexa o arquivo do comprovante e confirma a operação. Sem anexo ou sem confirmação, a cobrança não é marcada como paga. A referência da transação não substitui o arquivo. |
| **FIN-06** | Se a baixa cair na cobrança errada, a correção deve preservar a data original do recebimento e registrar quem corrigiu, quando e por quê. Corrigir o vínculo não devolve dinheiro nem cancela nota fiscal. |
| **FIN-07** | A secretaria pode conceder, a seu critério, um desconto manual vinculado a uma inscrição em turma regular ou workshop. Cadastrar um desconto não é criar uma cobrança avulsa. Se os dois descontos se aplicarem à mesma cobrança, o manual substitui o automático; eles não se somam. |

## 6. Escopo fiscal

| ID | Regra |
| --- | --- |
| **FIS-01** | Inscrição, cobrança, recebimento e documento fiscal são registros distintos. O período ou a data do serviço deve ser mantido separadamente da data do recebimento. |
| **FIS-02** | A definição do regime tributário fica para uma etapa posterior, com orientação do Sebrae. O app não deve presumir um regime, calcular tributos ou automatizar a emissão de NFS-e antes da validação das exigências aplicáveis. |

## 7. Decisões pendentes

- **Taxa de matrícula:** definir o vencimento das novas cobranças da taxa.
- **Mensalidade:** definir se a virada do ciclo também é o vencimento
  e quando começa a geração recorrente.
- **Descontos:** confirmar se “após a metade do mês” substitui a janela
  anteriormente registrada, do dia 25 ao dia 10 do mês seguinte. Definir
  quais mensalidades um desconto manual pode abranger.
- **Experimental:** confirmar se existe crédito na primeira mensalidade
  em até 5 dias. Se existir, definir o início da
  contagem e como o desconto na experimental afeta o valor do crédito.
- **Cancelamentos:** definir se a secretaria precisa consultar o histórico
  das inscrições regulares canceladas. As regras para cancelar workshops
  e particulares ainda não foram definidas.
- **Agenda:** definir como a secretaria registra a confirmação do professor
  e se pode liberar uma reserva antes da expiração, por exemplo em caso de recusa.
- **Fiscal:** definir, depois da validação fiscal, quais dados serão
  exportados e como a NFS-e será vinculada ou emitida.
