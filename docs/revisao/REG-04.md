# REG-04 — Desconto automático da primeira mensalidade

**Lacuna:** o ciclo letivo é configurável, mas o app não gera mensalidades
nem aplica o desconto de entrada.

**Escopo:** na geração da primeira mensalidade antecipada de turma
recorrente, aplicar 50% se a inscrição cair na janela aprovada.

**Critérios de aceite**
- Dentro da janela, a primeira mensalidade de R$ 200 sai por R$ 100; fora
  dela, o desconto automático não é aplicado.
- Não muda a taxa de matrícula nem se repete na segunda mensalidade.
- Testar os dias imediatamente anterior e posterior a cada limite, os
  próprios limites e uma mudança de mês. Se a janela depender do ciclo,
  testar também um dia de virada diferente do padrão.

**A decidir antes de implementar:** o que significa “após a metade do mês
letivo” e se substitui a janela anterior de 25 a 10; qual data determina a
elegibilidade em caso de aprovação posterior; arredondamento em centavos
ímpares e combinação com [FIN-07](FIN-07.md).
