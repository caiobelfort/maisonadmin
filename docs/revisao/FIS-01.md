# FIS-01 — Separar prestação, cobrança, recebimento e fiscal

**Lacuna:** a cobrança tem descrição livre e vencimento, sem período de
prestação estruturado separado da data do pagamento.

**Escopo:** manter identificação da inscrição, cobrança e recebimento,
registrando o período ou a data do serviço de forma separada. Não emitir
NFS-e nem calcular imposto nesta entrega.

**Critérios de aceite**
- Uma particular paga hoje para uma aula futura preserva as duas datas.
- Uma mensalidade mantém sua competência quando paga antecipadamente ou em
  atraso; corrigir baixa não altera a competência do serviço.
- Os dados podem ser consultados sem tratar cobrança ou comprovante como
  documento fiscal. Registros legados sem competência explícita não recebem
  uma competência inventada.

**A decidir:** dados de exportação e vínculo com NFS-e após validação
fiscal. Coordenar o modelo de origem e competência com [FIN-03](FIN-03.md).
