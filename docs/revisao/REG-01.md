# REG-01 — Confirmação da inscrição regular

**Lacuna:** a secretaria já tem uma ação explícita de aprovação, mas ela
confirma sem verificar o pagamento da taxa.

**Escopo:** separar aprovação da secretaria da condição financeira. A tela
mostra se falta aprovação, quitação ou ambas. O estado confirmado só é
alcançado com as duas condições satisfeitas, salvo isenção da taxa.

**Critérios de aceite**
- Aprovar com taxa devida em aberto não confirma. Quitar sem aprovação também
  não confirma.
- Com aprovação e taxa quitada ou dispensada, a inscrição é confirmada.
- Baixas de mensalidade, workshop ou outra cobrança não contam como taxa.

**Dependências:** [REG-02](REG-02.md), [WKS-01](WKS-01.md) e
[FIN-05](FIN-05.md). Não presumir quitação em registros antigos.
