# EXP-02 — Cobrança, desconto e cortesia na experimental

**Lacuna:** não há cobrança de experimental nem registro de aval do
professor.

**Escopo:** a experimental é cobrada por padrão, inclusive de quem já estuda
na Maison. A secretaria pode aplicar desconto ou cortesia somente após
registrar o aval do professor.

**Critérios de aceite**
- Sem aval, não é possível conceder desconto ou cortesia.
- Com desconto aprovado, gera-se uma cobrança pontual pelo valor reduzido.
- Com cortesia aprovada, a inscrição registra a exceção e não gera cobrança.
- Aluno já matriculado não recebe isenção automática.

**Implementado:** a secretaria define o preço fixo em **Configurações**;
não há valor inicial presumido. A inscrição e a cobrança ainda não usam a configuração.

**A decidir:** forma de registrar o aval e eventual crédito na
primeira mensalidade, incluindo prazo e valor quando houve desconto.
Depende de [EXP-01](EXP-01.md) e [FIN-03](FIN-03.md).
