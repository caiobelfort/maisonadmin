# FIN-06 — Corrigir uma baixa incorreta

**Implementação:** em **Cobranças e pagamentos**, a ação **Corrigir baixa**
aparece na cobrança paga. A secretaria escolhe o destino e informa seu nome
e o motivo. O histórico aparece na própria página do financeiro.

**Escopo:** corrigir o vínculo de um recebimento sem tratá-lo como novo
dinheiro recebido. Preservar data e comprovante originais e registrar
responsável pela correção, data/hora e motivo.

**Critérios de aceite**
- Ao corrigir maio/junho, a cobrança errada volta à situação aplicável e a
  correta recebe o pagamento original, sem contá-lo duas vezes.
- O histórico mostra vínculo anterior e posterior, motivo e autor.
- Não dispara devolução, cancelamento fiscal nem alterações parciais se a
  operação falhar.

**Limites:** o destino deve estar em aberto e ter o mesmo pagador da emissão
e valor líquido. O nome do operador é declarado no formulário, não autenticado.
Destinos fora desses limites exigem uma política de conciliação própria.
