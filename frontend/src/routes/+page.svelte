<script lang="ts">
  import { onMount } from 'svelte';
  import { Badge } from '#lib/components/ui/badge/index.ts';
  import { Button } from '#lib/components/ui/button/index.ts';
  import { Input } from '#lib/components/ui/input/index.ts';
  import * as Table from '#lib/components/ui/table/index.ts';
  import { Textarea } from '#lib/components/ui/textarea/index.ts';
  import Agenda from '#lib/Agenda.svelte';
  import Accounts from '#lib/Accounts.svelte';
  import Billing from '#lib/Billing.svelte';
  import EnrollmentForm from '#lib/EnrollmentForm.svelte';
  import GroupForm from '#lib/GroupForm.svelte';
  import PersonChoice from '#lib/PersonChoice.svelte';
  import PersonFields from '#lib/PersonFields.svelte';
  import {
    api, blankChoice, blankPerson, choiceInput, daysLabel, includesWords, kinds, money,
    personInput, personName, shortDate, type Group, type Person, type Save, type Workspace
  } from '#lib/maison.ts';

  const titles = {
    agenda: 'Agenda', enrollments: 'Matrículas', students: 'Alunos', billing: 'Cobranças e pagamentos',
    accounts: 'Contas de cobrança', people: 'Pessoas', teachers: 'Professores',
    groups: 'Turmas e planos', messages: 'Mensagens', settings: 'Configurações'
  };
  type Page = keyof typeof titles;
  const sections: { label: string; pages: Page[] }[] = [
    { label: 'Secretaria', pages: ['agenda', 'enrollments', 'students', 'people'] },
    { label: 'Financeiro', pages: ['billing', 'accounts'] },
    { label: 'Escola', pages: ['teachers', 'groups', 'messages', 'settings'] }
  ];
  let page = $state<Page>('agenda');
  let workspace = $state<Workspace>();
  let error = $state('');
  let success = $state('');
  let busy = $state(false);
  let daySequence = 0;
  let enrollmentOpen = $state(false);
  let groupEditor = $state<Group | null | undefined>(undefined);
  let teacherOpen = $state(false);
  let teacher = $state(blankChoice());
  let personDraft = $state(blankPerson());
  let personId = $state('');
  let query = $state('');
  let status = $state('all');
  let contactQuery = $state('');
  let studentQuery = $state('');
  let classMessage = $state('Olá! Passando para lembrar da sua aula na Maison Lumière. Esperamos você!');
  let tuitionMessage = $state('Olá! Passando para lembrar da mensalidade da Maison Lumière. Obrigada!');

  let peopleById = $derived(new Map(workspace?.people.map((person) => [person.id, person])));
  let groupsById = $derived(new Map(workspace?.groups.map((group) => [group.id, group])));
  let chargesByEnrollment = $derived(new Map(workspace?.charges.map((charge) => [charge.enrollment_id, charge])));
  let enrollmentRows = $derived((workspace?.enrollments ?? []).map((entry) => ({
    entry, person: peopleById.get(entry.student_id), group: groupsById.get(entry.group_id),
    charge: chargesByEnrollment.get(entry.id)
  })).filter(({ entry, person, group }) =>
    (status === 'all' || entry.confirmed === (status === 'confirmed'))
      && includesWords(query, person?.name, person?.email, person?.phone, person?.cpf, group?.name)
  ));
  let classesByStudent = $derived.by(() => {
    const result = new Map<string, Set<string>>();
    for (const entry of workspace?.enrollments ?? []) {
      const name = groupsById.get(entry.group_id)?.name;
      if (!name) continue;
      const names = result.get(entry.student_id) ?? new Set<string>();
      names.add(name);
      result.set(entry.student_id, names);
    }
    return result;
  });
  let students = $derived((workspace?.people ?? []).flatMap((person) => {
    const classes = [...(classesByStudent.get(person.id) ?? [])].sort((a, b) => a.localeCompare(b, 'pt-BR'));
    return classes.length && includesWords(studentQuery, person.name, person.email, person.phone, ...classes)
      ? [{ person, classes }] : [];
  }));

  async function load(day?: string) {
    const request = ++daySequence;
    try {
      const next = await api<Workspace>(day ? `workspace?day=${encodeURIComponent(day)}` : 'workspace');
      if (request === daySequence) workspace = next;
    } catch (exc) {
      if (request === daySequence) error = (exc as Error).message;
    }
  }
  onMount(() => { void load(); });

  const save: Save = async (path, method, body, message = 'Alteração salva.') => {
    if (busy) return false;
    busy = true; error = ''; success = '';
    try {
      await api(path, method, body);
      success = message;
      await load(workspace?.agenda_day);
      return true;
    } catch (exc) {
      error = (exc as Error).message;
      return false;
    } finally {
      busy = false;
    }
  };
  function go(next: Page) { page = next; }
  function editPerson(person: Person) { personDraft = personInput(person); personId = person.id; }
  function keyboard(event: KeyboardEvent) {
    if (!event.ctrlKey || event.shiftKey || event.altKey) return;
    if (event.key.toLowerCase() === 'n') {
      // O navegador pode reservar Ctrl+N; mantenha a ação também na interface.
      event.preventDefault(); go('enrollments'); enrollmentOpen = true;
    } else if (event.key === '1' || event.key === '2') {
      event.preventDefault(); go(event.key === '1' ? 'enrollments' : 'billing');
    }
  }
</script>

<svelte:head><title>{titles[page]} | Maison Lumière</title></svelte:head>
<svelte:window onkeydown={keyboard} />

<div class="app-shell">
  <aside class="sidebar">
    <div class="wordmark">Maison<br /><em>Lumière</em></div>
    <nav aria-label="Seções da secretaria">
      {#each sections as section (section.label)}
        <div class="nav-section">
          <small>{section.label}</small>
          {#each section.pages as item (item)}
            <button class:current={item === page} aria-current={item === page ? 'page' : undefined} onclick={() => go(item)}>{titles[item]}</button>
          {/each}
        </div>
      {/each}
    </nav>
  </aside>
  <main aria-busy={busy}>
    <header class="top"><h1>{titles[page]}</h1>{#if workspace}<span class="today">{shortDate(workspace.today)}</span>{/if}</header>
    {#if error}<p class="feedback error" role="alert">{error}</p>{/if}
    {#if success}<p class="feedback" role="status">{success}</p>{/if}
    {#if !workspace}
      <section class="sheet stack">
        {#if error}<p>Verifique se o backend está em execução e com as migrações aplicadas.</p><Button onclick={() => { error = ''; void load(); }}>Tentar novamente</Button>
        {:else}<p role="status">Carregando a secretaria…</p>{/if}
      </section>
    {:else}
      {#if page === 'agenda'}
        <Agenda {workspace} selectDay={(day) => { error = ''; void load(day); }} groups={() => go('groups')} finance={() => go('billing')} />
        {#if !workspace.groups.length}
          <section class="sheet provision"><div><h2>Comece pela grade</h2><p>Cadastre a primeira turma para usar a agenda e registrar inscrições.</p></div>
            <Button onclick={() => { groupEditor = null; go('groups'); }}>Cadastrar primeira turma</Button>
          </section>
        {/if}
      {/if}

      <!-- Esses formulários ficam montados ao trocar de seção para preservar rascunhos. -->
      <div hidden={page !== 'enrollments' && page !== 'students'} class="stack">
        {#if enrollmentOpen}
          <EnrollmentForm {workspace} {save} close={() => enrollmentOpen = false} goToGroups={() => go('groups')} />
        {/if}
        {#if page === 'enrollments'}
          <section class="sheet">
            <div class="section-head"><h2>Inscrições ativas</h2><Button variant="outline" href="/api/enrollments.csv" download>Exportar CSV</Button></div>
            <div class="summary">
              <span><strong>{workspace.enrollments.length}</strong> total</span>
              <span><strong>{workspace.enrollments.filter((entry) => entry.confirmed).length}</strong> confirmadas</span>
              <span><strong>{workspace.enrollments.filter((entry) => !entry.confirmed).length}</strong> pendentes</span>
            </div>
            <div class="form-grid filters">
              <label>Buscar inscrições <Input type="search" placeholder="Nome, turma ou contato" bind:value={query} /></label>
              <label>Confirmação <select bind:value={status}><option value="all">Todas</option><option value="confirmed">Confirmadas</option><option value="pending">Pendentes</option></select></label>
            </div>
            <small>{enrollmentRows.length} de {workspace.enrollments.length} inscrições · O CSV inclui todas as inscrições ativas.</small>
            <Table.Root>
              <Table.Header><Table.Row>
                <Table.Head>Aluno</Table.Head><Table.Head>Turma e horário</Table.Head><Table.Head>Contato</Table.Head>
                <Table.Head>Valor</Table.Head><Table.Head>Forma prevista</Table.Head><Table.Head>Situação</Table.Head><Table.Head>Ações</Table.Head>
              </Table.Row></Table.Header>
              <Table.Body>
                {#each enrollmentRows as { entry, person, group, charge } (entry.id)}
                  <Table.Row>
                    <Table.Cell>{person?.name}<small>{shortDate(entry.created_at)}</small></Table.Cell>
                    <Table.Cell>{group?.name}<small>{entry.plan} · {entry.days} {entry.hours}</small>{#if entry.private_days}<small>{entry.private_days} dia(s)</small>{/if}</Table.Cell>
                    <Table.Cell>{person?.phone || person?.email || '—'}</Table.Cell>
                    <Table.Cell>{money(entry.cents)}{#if charge?.discount}<small>Desconto: {money(charge.discount)}</small>{/if}</Table.Cell>
                    <Table.Cell>{entry.payment_method}</Table.Cell>
                    <Table.Cell><Badge variant="secondary" class={entry.confirmed ? 'paid' : ''}>{entry.confirmed ? 'Confirmada' : 'Pendente'}</Badge></Table.Cell>
                    <Table.Cell>
                      <Button variant="outline" size="sm" onclick={() => save(`enrollments/${entry.id}/approval`, 'PUT', { confirmed: !entry.confirmed })}>{entry.confirmed ? 'Voltar para análise' : 'Aprovar inscrição'}</Button>
                      {#if !charge}
                        <Button variant="ghost" size="sm" onclick={() => {
                          const action = entry.kind === 'recurring' ? 'Cancelar' : 'Excluir';
                          if (window.confirm(`${action} esta inscrição? A matrícula será preservada.`))
                            void save(`enrollments/${entry.id}`, 'DELETE', undefined, entry.kind === 'recurring' ? 'Inscrição cancelada.' : 'Inscrição excluída.');
                        }}>{entry.kind === 'recurring' ? 'Cancelar inscrição' : 'Excluir inscrição'}</Button>
                      {/if}
                    </Table.Cell>
                  </Table.Row>
                {:else}<Table.Row><Table.Cell colspan={7} class="empty">Nenhuma inscrição nesta lista.</Table.Cell></Table.Row>{/each}
              </Table.Body>
            </Table.Root>
            <div class="actions"><Button onclick={() => enrollmentOpen = true}>Inscrever em turma</Button></div>
          </section>
        {:else if page === 'students'}
          <section class="sheet">
            <div class="section-head"><h2>Alunos inscritos</h2><label>Buscar alunos <Input type="search" bind:value={studentQuery} /></label></div>
            {#each students as row (row.person.id)}
              <div class="list-row"><div><strong>{row.person.name}</strong><small>{row.person.email ?? row.person.phone ?? 'Sem contato cadastrado'}</small></div><span>{row.classes.join(', ')}</span></div>
            {:else}<p class="empty">Nenhum aluno com inscrição ativa nesta lista.</p>{/each}
            <div class="actions"><Button onclick={() => enrollmentOpen = true}>Inscrever em turma</Button></div>
          </section>
        {/if}
      </div>

      <div hidden={page !== 'people'} class="stack">
        {#if personId}
          <section class="sheet stack">
            <div class="section-head"><h2>Editar pessoa</h2><Button variant="outline" onclick={() => personId = ''}>Fechar</Button></div>
            <form class="stack" onsubmit={async (event) => {
              event.preventDefault();
              if (await save(`people/${personId}`, 'PUT', personInput(personDraft), 'Cadastro atualizado.')) personId = '';
            }}>
              <PersonFields bind:person={personDraft} />
              <div class="actions"><Button type="submit">Salvar cadastro</Button></div>
            </form>
          </section>
        {/if}
        {#if page === 'people'}
          <section class="sheet">
            <div class="section-head"><h2>Cadastros</h2><label>Buscar pessoas <Input type="search" bind:value={contactQuery} /></label></div>
            <p>Novos cadastros começam em Matrículas ou Professores.</p>
            {#each workspace.people.filter((person) => includesWords(contactQuery, person.name, person.cpf, person.email, person.phone)) as person (person.id)}
              <div class="list-row"><div><strong>{person.name}</strong><small>{person.email ?? 'Sem e-mail'} · {person.phone ?? 'Sem telefone'}</small></div>
                <Button variant="outline" onclick={() => editPerson(person)}>Editar cadastro</Button>
              </div>
            {:else}<p class="empty">Nenhum cadastro nesta lista.</p>{/each}
          </section>
        {/if}
      </div>

      <div hidden={page !== 'teachers'} class="stack">
        {#if teacherOpen}
          <section class="sheet stack">
            <div class="section-head"><h2>Cadastrar professor</h2><Button variant="outline" onclick={() => teacherOpen = false}>Fechar</Button></div>
            <form class="stack" onsubmit={async (event) => {
              event.preventDefault();
              if (await save('teachers', 'POST', choiceInput(teacher), 'Professor cadastrado.')) {
                teacherOpen = false; teacher = blankChoice();
              }
            }}>
              <PersonChoice bind:choice={teacher} people={workspace.people} title="Pessoa que vai lecionar" />
              <div class="actions"><Button type="submit">Salvar professor</Button></div>
            </form>
          </section>
        {/if}
        {#if page === 'teachers'}
          <section class="sheet">
            <div class="section-head"><h2>Equipe docente</h2><Button onclick={() => teacherOpen = true}>Cadastrar professor</Button></div>
            {#each workspace.teachers as item (item.person_id)}
              <div class="list-row"><strong>{personName(workspace, item.person_id)}</strong><span>{workspace.groups.filter((group) => group.teacher_id === item.person_id).map((group) => group.name).join(', ') || 'Sem turmas vinculadas'}</span></div>
            {:else}<p class="empty">Nenhum professor cadastrado.</p>{/each}
          </section>
        {/if}
      </div>

      <div hidden={page !== 'groups'} class="stack">
        {#if groupEditor !== undefined}<GroupForm {workspace} {save} group={groupEditor} close={() => groupEditor = undefined} />{/if}
        {#if page === 'groups'}
          <section class="sheet">
            <div class="section-head"><h2>Grade da escola</h2><Button onclick={() => groupEditor = null}>Nova turma</Button></div>
            {#each workspace.groups as group (group.id)}
              <div class="list-row">
                <div><strong>{group.name}</strong><small>{kinds[group.kind]} · {group.category} · {daysLabel(group)} · {group.starts?.slice(0, 5)}–{group.ends?.slice(0, 5)}</small><small>{personName(workspace, group.teacher_id)} · {money(group.cents)}</small></div>
                <div class="row">
                  <Button variant="outline" onclick={() => groupEditor = group}>Editar turma</Button>
                  <Button variant="ghost" onclick={() => {
                    if (window.confirm(`Excluir a turma ${group.name}?`)) void save(`groups/${group.id}`, 'DELETE', undefined, 'Turma excluída.');
                  }}>Excluir</Button>
                </div>
              </div>
            {:else}<p class="empty">Cadastre uma turma recorrente, um workshop ou uma janela de aula particular.</p>{/each}
          </section>
        {/if}
        <section class="sheet stack">
          <h2>Ciclo letivo</h2>
          <p>Ciclo atual de {shortDate(workspace.cycle[0])} a {shortDate(workspace.cycle[1])}. Alterar a data não muda cobranças existentes.</p>
          <form class="row" onsubmit={async (event) => {
            event.preventDefault();
            const form = new FormData(event.currentTarget);
            await save('settings', 'PUT', { start_day: Number(form.get('start_day')), trial_price_cents: workspace?.settings.trial_price_cents });
          }}>
            <label>Dia de início (1 a 28) <Input name="start_day" type="number" min="1" max="28" required value={workspace.settings.start_day} /></label>
            <Button type="submit">Salvar ciclo</Button>
          </form>
        </section>
      </div>

      <div hidden={page !== 'billing'} class="stack"><Billing {workspace} {save} /></div>
      <div hidden={page !== 'accounts'} class="stack"><Accounts {workspace} {save} /></div>
      <div hidden={page !== 'messages'} class="sheet stack">
        <h2>Lembretes para WhatsApp</h2><p>Copie e envie manualmente. A Maison não dispara mensagens.</p>
        <label>Lembrete de aula <Textarea bind:value={classMessage} rows={3} /></label>
        <Button variant="outline" onclick={async () => {
          try { await navigator.clipboard.writeText(classMessage); success = 'Lembrete de aula copiado.'; }
          catch { error = 'Selecione o texto e copie manualmente.'; }
        }}>Copiar lembrete de aula</Button>
        <label>Lembrete de mensalidade <Textarea bind:value={tuitionMessage} rows={3} /></label>
        <Button variant="outline" onclick={async () => {
          try { await navigator.clipboard.writeText(tuitionMessage); success = 'Lembrete de mensalidade copiado.'; }
          catch { error = 'Selecione o texto e copie manualmente.'; }
        }}>Copiar lembrete de mensalidade</Button>
      </div>
      <div hidden={page !== 'settings'} class="sheet stack">
        <h2>Aula experimental</h2><p>O preço fica salvo, mas o fluxo de inscrição experimental ainda não está disponível.</p>
        <form class="row" onsubmit={async (event) => {
          event.preventDefault();
          const price = new FormData(event.currentTarget).get('price');
          await save('settings', 'PUT', { start_day: workspace?.settings.start_day, trial_price_cents: price ? Math.round(Number(price) * 100) : null });
        }}>
          <label>Preço fixo (R$) <Input name="price" type="number" min="0.01" step="0.01" value={workspace.settings.trial_price_cents ? workspace.settings.trial_price_cents / 100 : undefined} /></label>
          <Button type="submit">Salvar preço</Button>
        </form>
      </div>
      <footer>{workspace.enrollments.length} inscrições ativas · {workspace.groups.length} turmas · {workspace.charges.length} cobranças</footer>
    {/if}
  </main>
</div>
