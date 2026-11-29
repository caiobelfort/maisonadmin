# Especificações em revisão

Esta pasta detalha as regras do [arquivo mestre](../regras-de-negocio.md) que
ainda não foram implementadas por completo. Cada arquivo tem o ID da regra,
o comportamento esperado, critérios de aceite e decisões em aberto. Propostas
de implementação não substituem as decisões registradas no arquivo mestre.

| Regra | Situação atual | Spec |
| --- | --- | --- |
| MAT-01 | Parcial: primeira inscrição nas modalidades atuais cria matrícula; não há fluxo experimental. | [Primeira inscrição](MAT-01.md) |
| MAT-02 | Implementada: bloqueia novas duplicidades; não altera duplicidades legadas. | — |
| MAT-03 | Parcial: já reutiliza a pessoa nos dois papéis; não exige responsável adulto para menor. | [Responsável de menor](MAT-03.md) |
| MAT-04 | Implementada: ficha indica criação/reuso e orienta quando não há turmas. | — |
| REG-01 | Parcial: aprovação explícita sem verificação de quitação. | [Confirmação da inscrição](REG-01.md) |
| REG-02 | Parcial: anota taxa única no cadastro; não gera nem concilia a cobrança da taxa. | [Taxa única de matrícula](REG-02.md) |
| REG-03 | Parcial: já cancela sem exigir quitação; falta impedir geração futura no financeiro recorrente. | [Cancelamento regular](REG-03.md) |
| REG-04 | Não implementada. | [Desconto automático](REG-04.md) |
| REG-05 | Implementada: virada configurável na base, padrão dia 10. | — |
| WKS-01 | Parcial: já inscreve em workshop; não aplica a dispensa nem gera cobrança do evento. | [Ingresso por workshop](WKS-01.md) |
| EXP-01 | Não implementada. | [Inscrição experimental](EXP-01.md) |
| EXP-02 | Não implementada. | [Cobrança da experimental](EXP-02.md) |
| AGE-01 | Não implementada. | [Agenda única da sala](AGE-01.md) |
| AGE-02 | Não implementada. | [Reserva provisória](AGE-02.md) |
| AGE-03 | Não implementada. | [Confirmação de particular](AGE-03.md) |
| FIN-01 | Parcial: há um vínculo ativo por aluno, mas um responsável ainda pode ter várias contas. | [Conta única por responsável](FIN-01.md) |
| FIN-02 | Implementada para novas responsabilidades e cobranças; bases legadas sem CPF continuam consultáveis. | — |
| FIN-03 | Não implementada: cobranças ainda são lançadas manualmente. | [Geração pela inscrição](FIN-03.md) |
| FIN-04 | Não implementada: o app ainda aceita dinheiro. | [Formas de pagamento](FIN-04.md) |
| FIN-05 | Parcial: registra baixa, mas sem anexo nem confirmação separada. | [Baixa com comprovante](FIN-05.md) |
| FIN-06 | Não implementada. | [Correção de baixa](FIN-06.md) |
| FIN-07 | Não implementada: há desconto na cobrança avulsa, não na inscrição. | [Desconto manual](FIN-07.md) |
| FIS-01 | Parcial: cobrança e pagamento estão separados, mas falta competência estruturada e origem explícita. | [Registros para o fiscal](FIS-01.md) |
| FIS-02 | Limite de escopo respeitado: sem cálculo tributário ou emissão automática de NFS-e. | — |

**Ordem sugerida:** acertar cadastro e origem das cobranças (**MAT-03**,
**FIN-01**, **FIN-03**, **FIS-01**); depois baixa, confirmação e modalidades.
A agenda (**AGE-01/02/03**) pode avançar em paralelo; a confirmação da
particular depende do pagamento registrado. A geração de mensalidades e o
desconto automático dependem das decisões de calendário registradas nas specs.
