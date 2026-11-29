# FIN-07 — Desconto manual por inscrição

**Implementação parcial:** a ficha de workshop aceita um desconto em reais,
menor que o valor do evento, que é gravado na inscrição e aplicado na cobrança
gerada. A tela ainda não oferece desconto manual para turmas regulares nem
alteração retroativa em cobranças já emitidas.

**Escopo:** a secretaria concede desconto manual vinculado à inscrição
regular ou de workshop. Isso não cria cobrança avulsa nem impede cadastrar
um desconto quando houver desconto automático.

**Critérios de aceite**
- Um desconto concedido em uma inscrição não afeta outra turma ou outro
  evento do mesmo aluno.
- Se atingir a mesma cobrança que o desconto automático, o desconto manual o
  substitui; os descontos não se somam.
- O desconto aparece na inscrição e pode ser identificado na cobrança
  correspondente. A geração repetida não aplica o desconto duas vezes.
- A regra não substitui exceções de experimental com aval do professor.

**A decidir para mensalidades:** valor fixo ou percentual, duração/competências
afetadas e política para cobrança já emitida.
