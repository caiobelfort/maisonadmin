<script lang="ts">
  import PersonFields from './PersonFields.svelte';
  import type { Choice, Person } from './maison';
  let { choice = $bindable(), people, title, billing = false }: {
    choice: Choice; people: Person[]; title: string; billing?: boolean;
  } = $props();
</script>

<fieldset>
  <legend>{title}</legend>
  <label>Cadastro
    <select bind:value={choice.mode}>
      <option value="new">Cadastrar nova pessoa</option>
      <option value="existing">Usar pessoa existente</option>
    </select>
  </label>
  {#if choice.mode === 'existing'}
    <label>Pessoa
      <select bind:value={choice.id} required>
        <option value="">Selecione</option>
        {#each people as person (person.id)}
          <option value={person.id}>{person.name} · {person.email ?? person.phone ?? person.birth_date}</option>
        {/each}
      </select>
    </label>
  {:else}
    <PersonFields bind:person={choice.fields} {billing} />
  {/if}
</fieldset>
