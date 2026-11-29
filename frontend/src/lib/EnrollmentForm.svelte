<script lang="ts">
  import PersonChoice from './PersonChoice.svelte';
  import { Button } from '#lib/components/ui/button/index.ts';
  import { Input } from '#lib/components/ui/input/index.ts';
  import { Textarea } from '#lib/components/ui/textarea/index.ts';
  import { blankChoice, choiceInput, dateDistance, daysLabel, methods, money, type Save, type Workspace } from './maison';

  let { workspace, save, close, goToGroups }: { workspace: Workspace; save: Save; close: () => void; goToGroups: () => void } = $props();
  let student = $state(blankChoice());
  let guardian = $state(blankChoice());
  let other = $state(blankChoice());
  let useGuardian = $state(false);
  let payer = $state('student');
  let groupId = $state('');
  let method = $state('');
  let accepted = $state(false);
  let imageConsent = $state(false);
  let notes = $state('');
  let privateDays = $state<number | undefined>(1);
  let due = $state('');
  let discount = $state<number | undefined>(0);

  let group = $derived(workspace.groups.find((item) => item.id === groupId));
  let selectedPerson = $derived(student.mode === 'existing'
    ? workspace.people.find((item) => item.id === student.id)
    : workspace.people.find((item) => item.cpf && item.cpf === student.fields.cpf?.replace(/\D/g, '')));
  let registration = $derived(workspace.registrations.find((item) => item.person_id === selectedPerson?.id));
  let limit = $derived(group?.start_date && group.end_date ? dateDistance(group.start_date, group.end_date) + 1 : undefined);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (await save('enrollments', 'POST', {
      student: choiceInput(student), group_id: groupId, guardian: useGuardian ? choiceInput(guardian) : null,
      payer: payer === 'other' ? choiceInput(other) : payer, payment_method: method, accepted_terms: accepted,
      image_consent: imageConsent, notes, private_days: group?.kind === 'private' ? privateDays : null,
      workshop_due: group?.kind === 'workshop' ? due : null,
      workshop_discount: group?.kind === 'workshop' ? Math.round((discount ?? 0) * 100) : 0
    }, 'Inscrição registrada.')) close();
  }
</script>

<section class="sheet">
  <div class="section-head"><h2>Inscrever em turma</h2><Button variant="outline" onclick={close}>Fechar ficha</Button></div>
  {#if !workspace.groups.length}
    <p class="empty">Cadastre uma turma antes de preencher a ficha.</p>
    <Button onclick={goToGroups}>Abrir turmas e planos</Button>
  {:else}
    <form onsubmit={submit} class="stack">
      <PersonChoice bind:choice={student} people={workspace.people} title="Aluno" billing={payer === 'student' && !selectedPerson} />
      {#if registration}
        <p class="notice">A inscrição reutiliza a matrícula existente.{registration.fee_cents === 0 ? ' Taxa de matrícula dispensada.' : ''}</p>
      {:else}
        <p class="notice">A primeira inscrição cria a matrícula.{group?.kind === 'workshop' ? ' A taxa de matrícula será dispensada.' : ''}</p>
      {/if}
      <label class="tick"><input type="checkbox" bind:checked={useGuardian} /> Selecionar ou cadastrar responsável pelo aluno</label>
      {#if useGuardian}
        <PersonChoice bind:choice={guardian} people={workspace.people} title="Responsável pelo aluno" billing={payer === 'guardian'} />
      {:else if registration?.guardian_id}
        <p>Responsável atual: {workspace.people.find((item) => item.id === registration?.guardian_id)?.name}</p>
      {/if}
      <label>Responsável financeiro
        <select bind:value={payer}>
          <option value="student">O próprio aluno</option>
          <option value="guardian">O mesmo responsável pelo aluno</option>
          <option value="other">Outra pessoa</option>
        </select>
      </label>
      <small>O responsável financeiro precisa ter CPF, e-mail e telefone.</small>
      {#if payer === 'other'}
        <PersonChoice bind:choice={other} people={workspace.people} title="Responsável financeiro" billing />
      {/if}
      <div class="form-grid">
        <label>Turma <select required bind:value={groupId}>
          <option value="">Selecione</option>
          {#each workspace.groups as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
        </select></label>
        <label>Forma de pagamento <select required bind:value={method}>
          <option value="">Selecione</option>
          {#each methods as item (item)}<option>{item}</option>{/each}
        </select></label>
        {#if group?.kind === 'workshop'}
          <label>Vencimento do workshop <Input type="date" required bind:value={due} /></label>
          <label>Desconto do workshop (R$) <Input type="number" min="0" step="0.01" bind:value={discount} /></label>
        {:else if group?.kind === 'private'}
          <label>Dias contratados <Input type="number" required min="1" max={limit} bind:value={privateDays} /></label>
        {/if}
      </div>
      {#if group}
        <p class="notice">{daysLabel(group)} · {group.starts.slice(0, 5)}–{group.ends.slice(0, 5)} · <strong>{money(group.cents * (group.kind === 'private' ? privateDays ?? 0 : 1))}</strong>
          {#if group.kind === 'workshop' && discount} · líquido {money(group.cents - Math.round(discount * 100))}{/if}
          {#if group.kind === 'private'}<br />A inscrição não reserva datas nem gera cobrança.{/if}
        </p>
      {/if}
      <label>Observações <Textarea bind:value={notes} rows={3} /></label>
      <label class="tick"><input type="checkbox" bind:checked={accepted} required /> Contrato aceito</label>
      <label class="tick"><input type="checkbox" bind:checked={imageConsent} /> Autoriza uso de imagem</label>
      <div class="actions"><Button type="submit">Registrar inscrição</Button></div>
    </form>
  {/if}
</section>
