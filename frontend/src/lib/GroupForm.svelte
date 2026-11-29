<script lang="ts">
  import { Button } from '#lib/components/ui/button/index.ts';
  import { Input } from '#lib/components/ui/input/index.ts';
  import { kinds, personName, weekdays, type Group, type Kind, type Save, type Workspace } from './maison';
  let { workspace, group, save, close }: { workspace: Workspace; group: Group | null; save: Save; close: () => void } = $props();
  let name = $state('');
  let category = $state('adulto');
  let kind = $state<Kind>('recurring');
  let price = $state<number | undefined>();
  let teacher = $state('');
  let selectedDays = $state<number[]>([]);
  let startDate = $state('');
  let endDate = $state('');
  let starts = $state('');
  let ends = $state('');
  $effect(() => {
    name = group?.name ?? '';
    category = group?.category ?? 'adulto';
    kind = group?.kind ?? 'recurring';
    price = group ? group.cents / 100 : undefined;
    teacher = group?.teacher_id ?? '';
    selectedDays = group ? [...group.weekdays] : [];
    startDate = group?.start_date ?? '';
    endDate = group?.end_date ?? '';
    starts = group?.starts?.slice(0, 5) ?? '';
    ends = group?.ends?.slice(0, 5) ?? '';
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (await save(group ? `groups/${group.id}` : 'groups', group ? 'PUT' : 'POST', {
      name, category, kind, cents: Math.round((price ?? 0) * 100), teacher_id: teacher || null,
      weekdays: kind === 'recurring' ? selectedDays : [], start_date: kind === 'recurring' ? null : startDate,
      end_date: kind === 'recurring' ? null : endDate, starts, ends
    }, 'Turma salva.')) close();
  }
</script>

<section class="sheet">
  <div class="section-head"><h2>{group ? 'Editar turma' : 'Nova turma'}</h2><Button variant="outline" onclick={close}>Fechar</Button></div>
  <form onsubmit={submit} class="stack">
    <div class="form-grid">
      <label>Nome da turma <Input bind:value={name} required maxlength={200} /></label>
      <label>Categoria <select bind:value={category}><option value="adulto">Adulto</option><option value="infantil">Infantil</option></select></label>
      <label>Tipo <select bind:value={kind}>
        {#each Object.entries(kinds) as [key, title] (key)}<option value={key}>{title}</option>{/each}
      </select></label>
      <label>Valor {kind === 'recurring' ? 'mensal' : kind === 'private' ? 'por dia' : 'por evento'} (R$)
        <Input type="number" required min="0" step="0.01" bind:value={price} />
      </label>
      <label>Professor <select bind:value={teacher}>
        <option value="">Sem professor</option>
        {#each workspace.teachers as item (item.person_id)}
          <option value={item.person_id}>{personName(workspace, item.person_id)}</option>
        {/each}
      </select></label>
      <label>Início <Input type="time" bind:value={starts} required /></label>
      <label>Término <Input type="time" bind:value={ends} required /></label>
    </div>
    {#if kind === 'recurring'}
      <fieldset><legend>Dias da semana</legend><div class="row">
        {#each weekdays as day, index (day)}
          <label class="tick"><input type="checkbox" bind:group={selectedDays} value={index} /> {day}</label>
        {/each}
      </div></fieldset>
    {:else}
      <div class="form-grid">
        <label>Data inicial <Input type="date" bind:value={startDate} required /></label>
        <label>Data final <Input type="date" bind:value={endDate} required /></label>
      </div>
    {/if}
    <div class="actions"><Button type="submit">Salvar turma</Button></div>
  </form>
</section>
