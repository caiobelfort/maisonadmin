<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.ts';
  import { Input } from '#lib/components/ui/input/index.ts';
  import { personName, type Account, type Save, type Workspace } from './maison';
  let { workspace, save }: { workspace: Workspace; save: Save } = $props();
  let editing = $state<Account | null>(null);
  let name = $state('');
  let responsible = $state('');
  let member = $state('');
  let accountId = $state('');
  let eligible = $derived(workspace.people.filter((person) => person.cpf && person.email && person.phone));
  function edit(account: Account | null) {
    editing = account;
    name = account?.name ?? '';
    responsible = account?.responsible_id ?? '';
  }
</script>

<div class="sheet stack">
  <h2>{editing ? 'Editar conta de cobrança' : 'Nova conta de cobrança'}</h2>
  <form class="stack" onsubmit={async (event) => {
    event.preventDefault();
    if (await save(editing ? `accounts/${editing.id}` : 'accounts', editing ? 'PUT' : 'POST',
      { name, responsible_id: responsible }, 'Conta salva.')) edit(null);
  }}>
    <div class="form-grid">
      <label>Nome da conta <Input bind:value={name} required /></label>
      <label>Responsável financeiro <select bind:value={responsible} required>
        <option value="">Selecione</option>
        {#each eligible as person (person.id)}<option value={person.id}>{person.name}</option>{/each}
      </select></label>
    </div>
    <small>Para ser titular de uma conta, a pessoa precisa ter CPF, e-mail e telefone.</small>
    <div class="actions">
      {#if editing}<Button variant="outline" onclick={() => edit(null)}>Cancelar edição</Button>{/if}
      <Button type="submit">Salvar conta</Button>
    </div>
  </form>
</div>
<div class="sheet stack">
  <h2>Vincular aluno a uma conta</h2>
  <form class="stack" onsubmit={async (event) => {
    event.preventDefault();
    if (await save(`students/${member}/account`, 'PUT', { account_id: accountId }, 'Vínculo atualizado.')) {
      member = ''; accountId = '';
    }
  }}>
    <div class="form-grid">
      <label>Aluno <select bind:value={member} required>
        <option value="">Selecione</option>
        {#each workspace.registrations as student (student.person_id)}
          <option value={student.person_id}>{personName(workspace, student.person_id)}</option>
        {/each}
      </select></label>
      <label>Conta <select bind:value={accountId} required>
        <option value="">Selecione</option>
        {#each workspace.accounts as account (account.id)}<option value={account.id}>{account.name}</option>{/each}
      </select></label>
    </div>
    <small>A troca não altera cobranças já emitidas.</small>
    <div class="actions"><Button type="submit">Salvar vínculo</Button></div>
  </form>
</div>
<div class="sheet">
  <h2>Contas cadastradas</h2>
  {#each workspace.accounts as account (account.id)}
    <div class="list-row">
      <div><strong>{account.name}</strong><small>Titular: {personName(workspace, account.responsible_id)}</small>
        <small>Alunos: {workspace.memberships.filter((item) => item.account_id === account.id)
          .map((item) => personName(workspace, item.person_id)).join(', ') || 'Sem alunos vinculados'}</small>
      </div>
      <Button variant="outline" onclick={() => edit(account)}>Editar conta</Button>
    </div>
  {:else}<p class="empty">As contas criadas nas inscrições aparecem aqui.</p>{/each}
</div>
