# Especificações em revisão

Esta pasta detalha as regras do [arquivo mestre](../regras-de-negocio.md) que
ainda não foram implementadas por completo. Cada arquivo tem o ID da regra,
o comportamento esperado, critérios de aceite e decisões em aberto. Propostas
de implementação não substituem as decisões registradas no arquivo mestre.

| Regra | Situação atual | Spec |
| --- | --- | --- |
| MAT-01 | Parcial: primeira inscrição nas modalidades atuais cria matrícula; não há fluxo experimental. | [Primeira inscrição](MAT-01.md) |
| MAT-02 | Implementada: bloqueia novas duplicidades; não altera duplicidades legadas. | — |
| MAT-03 | Implementada: valida a idade na data local da inscrição. Datas legadas podem ser corrigidas em Pessoas. | [Responsável de menor](MAT-03.md) |
| MAT-04 | Implementada: ficha indica criação/reuso e orienta quando não há turmas. | — |
| REG-01 | Parcial: aprovação explícita sem verificação de quitação. | [Confirmação da inscrição](REG-01.md) |
| REG-02 | Parcial: anota taxa no cadastro e registra a dispensa por primeiro ingresso em workshop; não gera nem concilia a cobrança da taxa. | [Taxa única de matrícula](REG-02.md) |
| REG-03 | Parcial: cancela sem exigir quitação, preserva a inscrição inativa e permite novo ingresso; a geração recorrente ainda não existe. | [Cancelamento regular](REG-03.md) |
| REG-04 | Não implementada. | [Desconto automático](REG-04.md) |
| REG-05 | Implementada: virada configurável na base, padrão dia 10. | — |
| WKS-01 | Implementada para novas inscrições: a ficha solicita o vencimento, gera a cobrança do evento e registra a dispensa no primeiro ingresso. | [Ingresso por workshop](WKS-01.md) |
| EXP-01 | Não implementada. | [Inscrição experimental](EXP-01.md) |
| EXP-02 | Parcial: preço fixo configurável na aba Configurações. Falta usá-lo na inscrição e no financeiro. | [Cobrança da experimental](EXP-02.md) |
| AGE-01 | Parcial: valida conflito de sala entre grades completas de workshops e turmas recorrentes. Horários contíguos não conflitam; janelas de particulares não são reservas. | [Agenda única da sala](AGE-01.md) |
| AGE-02 | Não implementada. | [Reserva provisória](AGE-02.md) |
| AGE-03 | Não implementada. | [Confirmação de particular](AGE-03.md) |
| FIN-01 | Implementada para novas contas e trocas de titularidade: o app impede novas duplicidades e preserva contas legadas sem mesclar o histórico. | [Conta única por responsável](FIN-01.md) |
| FIN-02 | Implementada para novas responsabilidades e cobranças; bases legadas sem CPF continuam consultáveis. | — |
| FIN-03 | Parcial: novos workshops geram cobrança vinculada e a interface não oferece lançamento avulso. Falta gerar cobranças para as demais modalidades. | [Geração pela inscrição](FIN-03.md) |
| FIN-04 | Implementada: Pix, crédito e débito em novas operações; baixas legadas em dinheiro preservadas. | [Formas de pagamento](FIN-04.md) |
| FIN-05 | Implementada: revisão por cobrança, confirmação e arquivo de até 5 MiB salvo na base. Baixas legadas não exigem anexo retroativo. | [Baixa com comprovante](FIN-05.md) |
| FIN-06 | Implementada para cobranças em aberto do mesmo pagador e valor líquido. A secretaria informa nome e motivo; não há autenticação individual. | [Correção de baixa](FIN-06.md) |
| FIN-07 | Parcial: novas inscrições de workshop aceitam desconto em reais, registrado na inscrição e na cobrança do evento. Falta a regra para turmas regulares. | [Desconto manual](FIN-07.md) |
| FIS-01 | Parcial: cobranças geradas de workshop têm inscrição de origem e período de serviço. Cobranças legadas não recebem competência inferida. | [Registros para o fiscal](FIS-01.md) |
| FIS-02 | Limite de escopo respeitado: sem cálculo tributário ou emissão automática de NFS-e. | — |

**Ordem sugerida:** acertar cadastro e origem das cobranças (**MAT-03**,
**FIN-01**, **FIN-03**, **FIS-01**); depois baixa, confirmação e modalidades.
A agenda (**AGE-01/02/03**) pode avançar em paralelo; a confirmação da
particular depende do pagamento registrado. A geração de mensalidades e o
desconto automático dependem das decisões de calendário registradas nas specs.
