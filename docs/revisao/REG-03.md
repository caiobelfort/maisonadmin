# REG-03 — Cancelamento regular e cobranças futuras

**Lacuna:** já é possível cancelar com débitos e preservar cobranças, mas
ainda não há geração recorrente que possa ser interrompida.

**Escopo:** a automação mensal deve excluir a inscrição cancelada sem
interferir nas cobranças já emitidas. Aplicar apenas a turmas regulares.

**Critérios de aceite**
- Cancelar com mensalidade em aberto desfaz a inscrição imediatamente e
  mantém matrícula e valores devidos.
- Executar a geração após o cancelamento não cria novas mensalidades para
  aquela inscrição. Reexecutar após eventual retorno não reativa a antiga.
- A cobrança existente continua identificando sua inscrição de origem,
  mesmo se ela não aparecer como ativa.

**A decidir:** histórico consultável de cancelamentos, distinto da
preservação obrigatória da origem da cobrança. Depende de [FIN-03](FIN-03.md).
