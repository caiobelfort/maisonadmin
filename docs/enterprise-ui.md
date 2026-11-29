# Interface administrativa orientada a operações

## Referências

Padrões do backoffice Dynamics 365, também utilizado por operações de varejo:

- [Navegação e workspaces](https://learn.microsoft.com/en-us/dynamics365/fin-ops-core/dev-itpro/user-interface/page-navigation):
  navegação persistente e áreas organizadas por tarefa.
- [Listas de workspace](https://learn.microsoft.com/en-us/dynamics365/fin-ops-core/dev-itpro/user-interface/section-list-form-pattern):
  lista com cabeçalho de filtros e ações próximas do contexto.
- [Filtros](https://learn.microsoft.com/en-us/dynamics365/fin-ops-core/dev-itpro/user-interface/filtering):
  pesquisa rápida acima da grade.

São referências de interação, não uma reprodução literal. A Maison mantém os
conceitos de alunos, inscrições, turmas e contas de cobrança; não foram adicionados
estoque, vendas, sincronização ou indicadores fictícios.

## Regras da interface

- Fundo neutro, superfícies brancas, navegação clara e destaque roxo da marca.
- Agenda é a página inicial. Abre em Hoje e permite consultar dias anteriores
  ou seguintes. Turmas recorrentes e workshops são ordenados pelo horário.
  Janelas de aulas particulares não são reservas, e turmas sem grade fixa não
  ganham um horário presumido.
- O resumo financeiro da Agenda usa os mesmos totais de Cobranças e pagamentos.
  A data selecionada altera só a grade, não a situação das cobranças.
- Matrículas abre na listagem. Busca ignora maiúsculas/minúsculas; cada palavra
  deve aparecer em nome, turma ou telefone. Acentos e pontuação são literais.
- Filtro de confirmação e busca se combinam. Indicadores e CSV são globais,
  enquanto o contador da lista mostra os resultados visíveis.
- Ações de uma linha filtrada mantêm o índice original do serviço.
- A barra lateral lista todas as áreas sem categorias. Pessoas fica ao lado de
  Turmas e planos e Mensagens. Ctrl+2 abre Cobranças e pagamentos.
- Rótulos de situação continuam legíveis sem interpretação de cores.
- Nenhuma mudança no modelo de dados, nas regras de cobrança ou na persistência.

### Listas e inclusão de registros

- Abra na lista, sem ficha de cadastro visível. Coloque uma única ação principal
  de inclusão **abaixo da lista, alinhada à direita**, inclusive no estado vazio
  ou sem resultados. Não duplique essa ação no cabeçalho.
- Abra a ficha somente ao acionar a inclusão (ou seu atalho equivalente).
  Use o verbo da operação: **Adicionar turma**, **Adicionar conta** ou
  **Inscrever em turma**, por exemplo.
- Salvar com sucesso ou cancelar volta à lista de origem. Se houver erro de
  validação ou gravação, mantenha a ficha aberta com os dados preenchidos.
- Ações sobre um registro existente ficam na própria linha. Listas sem operação
  de inclusão não ganham um botão de cadastro.
- Use `list_add_action` para posicionar a ação de inclusão nas telas desktop
  e nas listas editáveis da configuração inicial.

## Componentes

O backoffice e a configuração inicial compartilham os campos e painéis do GPUI
Kit. As tabelas de matrículas, alunos, pessoas, cobranças e turmas usam `Table`
com rolagem horizontal; o cabeçalho, as células e a largura mínima partem da
mesma definição de colunas. As ações continuam associadas ao registro de origem,
mesmo quando a busca ou o filtro escondem outras linhas.

Avisos, estados vazios, etiquetas de situação e barra de status usam `Alert`,
`Empty`, `Tag` e `StatusBar`. A navegação mantém os botões do Kit, incluindo foco
e acionamento por teclado.

## Revisão manual no desktop

Use uma base de teste para este roteiro na janela nativa:

1. Conferir legibilidade, foco por teclado e navegação em janela de 1024 × 768
   e em uma janela maior; arrastar a barra horizontal até alcançar as ações da
   última coluna e verificar a rolagem vertical da página.
2. Buscar uma inscrição que não seja a primeira e alterar seu status; confirmar
   que somente a inscrição escolhida mudou. Repetir exclusão em uma base de teste.
3. Combinar busca e filtros, verificar lista vazia e conferir contador.
4. Exportar com filtro ativo e verificar que o CSV contém todas as inscrições ativas.
5. Preencher parcialmente a ficha de inscrição, alternar páginas e voltar;
   os valores devem permanecer.
6. Inscrever um aluno em um workshop numa base de teste para gerar uma cobrança. Em **Cobranças e pagamentos**,
   clicar em **Revisar pagamento** e conferir se a tela mostra a cobrança correta.
   Tentar confirmar sem anexo; em seguida, anexar um arquivo e confirmar. Reabrir
   a base, verificar os indicadores e salvar uma cópia do comprovante.
7. Conferir Ctrl+N, Ctrl+1, Ctrl+2 e retorno de **Inscrever em turma** à listagem.
   Sem turmas, conferir o atalho da ficha para **Turmas e planos**.
8. Salvar a primeira inscrição de uma pessoa e tentar repetir na mesma turma:
   a segunda tentativa deve ser recusada. Com uma cobrança em aberto, cancelar
   a inscrição regular e verificar que a cobrança e a matrícula permanecem.
9. Em Matrículas, Alunos, Professores, Turmas e planos, Contas de cobrança e
   na configuração inicial, conferir que a ficha fica fechada e o botão de
   inclusão fica abaixo da lista à direita, mesmo no estado vazio. Abrir a
   ficha, provocar um erro, cancelar e repetir salvando um registro válido.
   Na configuração inicial, editar e remover uma turma sem alterar a outra.
10. Ao abrir o aplicativo, conferir que Agenda está selecionada e mostra Hoje.
    Navegar entre dias com turma recorrente, workshop, aula particular e dia
    vazio. Voltar a Hoje e confirmar que os valores do Financeiro não mudam
    ao trocar de dia e coincidem com Cobranças e pagamentos.
