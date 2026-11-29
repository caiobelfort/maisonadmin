# FIN-03 — Gerar cobranças a partir da inscrição

**Lacuna:** o app permite lançamento avulso por aluno e não gera cobranças
com origem explícita na inscrição.

**Escopo:** substituir a criação manual avulsa por geração no fluxo de
inscrição e, apenas para turmas regulares, por geração mensal recorrente.
Identificar tipo, inscrição de origem e competência/período do serviço.

**Critérios de aceite**
- Taxa devida, workshop, particular e experimental cobrada geram
  cobranças pontuais; somente mensalidades regulares se repetem.
- Reprocessar o mesmo evento ou a mesma competência não duplica cobrança.
- Cobranças legadas permanecem consultáveis e baixáveis sem inventar
  vínculo com uma inscrição. Cancelar uma inscrição não apaga cobranças.
- A secretaria não consegue criar nova cobrança sem inscrição; registrar
  descontos manuais e dar baixa continuam sendo operações separadas.

**A decidir:** início da recorrência, vencimento das cobranças e se a
virada de [REG-05](../regras-de-negocio.md#2-turmas-regulares) também define
vencimento. Validar o modelo de origem e competência com [FIS-01](FIS-01.md).
