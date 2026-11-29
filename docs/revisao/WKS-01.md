# WKS-01 — Matrícula e cobrança por workshop

**Lacuna:** já existe inscrição com preço por evento, mas sem cobrança
gerada e sem dispensa persistente da taxa de matrícula.

**Escopo:** primeira inscrição em workshop coleta os dados, cria a matrícula
sem taxa separada e registra a dispensa para uma futura turma regular.
O preço do evento gera cobrança própria.

**Critérios de aceite**
- Aluno novo em workshop recebe uma matrícula e uma cobrança do evento,
  sem cobrança de taxa de matrícula.
- Ao entrar depois em turma regular, mantém a matrícula e não recebe a taxa.
- Aluno já matriculado não recebe matrícula duplicada. A inscrição em workshop
  não altera retroativamente cobranças anteriores.

**Dependências:** [REG-02](REG-02.md) e [FIN-03](FIN-03.md). A política de
cancelamento de workshop não faz parte desta spec.
