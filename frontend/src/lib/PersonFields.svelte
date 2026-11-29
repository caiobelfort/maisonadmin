<script lang="ts">
  import { Input } from '#lib/components/ui/input/index.ts';
  import type { PersonFields } from './maison';
  let { person = $bindable(), billing = false }: { person: PersonFields; billing?: boolean } = $props();
</script>

<div class="form-grid">
  <label>Nome completo <Input bind:value={person.name} required maxlength={200} /></label>
  <label>Nascimento <Input type="date" bind:value={person.birth_date} required /></label>
  <label>CPF <Input bind:value={person.cpf} inputmode="numeric" required={billing} /></label>
  <label>E-mail <Input type="email" bind:value={person.email} required={billing} /></label>
  <label>WhatsApp <Input type="tel" bind:value={person.phone} required={billing} /></label>
</div>
