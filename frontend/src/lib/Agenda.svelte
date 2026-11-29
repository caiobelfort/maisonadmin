<script lang="ts">
  import { Badge } from '#lib/components/ui/badge/index.ts';
  import { Button } from '#lib/components/ui/button/index.ts';
  import { changeDay, kinds, money, personName, type Group, type Workspace } from './maison';
  let { workspace, selectDay, groups, finance }: {
    workspace: Workspace; selectDay: (day: string) => void; groups: () => void; finance: () => void;
  } = $props();
  const formatDay = new Intl.DateTimeFormat('pt-BR', { dateStyle: 'full', timeZone: 'UTC' });
</script>

{#snippet schedule(rows: Group[], empty: string)}
  {#each rows as group (group.id)}
    <div class="session">
      <time>{group.starts.slice(0, 5)}<small>{group.ends?.slice(0, 5)}</small></time>
      <div><strong>{group.name}</strong><small>{group.teacher_id ? personName(workspace, group.teacher_id) : 'Sem professor vinculado'}</small></div>
      <Badge variant="secondary">{kinds[group.kind]}</Badge>
    </div>
  {:else}<p class="empty">{empty}</p>{/each}
{/snippet}

<div class="agenda-layout">
  <section class="sheet">
    <div class="agenda-heading">
      <div><h2>{formatDay.format(new Date(`${workspace.agenda_day}T00:00:00Z`))}</h2><p>Programação da sala</p></div>
      <div class="row">
        <Button variant="outline" onclick={() => selectDay(changeDay(workspace.agenda_day, -1))} aria-label="Dia anterior">‹</Button>
        <Button variant="outline" onclick={() => selectDay(workspace.today)} disabled={workspace.agenda_day === workspace.today}>Hoje</Button>
        <Button variant="outline" onclick={() => selectDay(changeDay(workspace.agenda_day, 1))} aria-label="Próximo dia">›</Button>
      </div>
    </div>
    <div class="stack">
      <h3>Turmas e workshops</h3>
      {@render schedule(workspace.agenda, 'Nenhuma turma ou workshop para este dia.')}
      {#if workspace.private_windows.length}
        <h3>Janelas de aulas particulares</h3>
        <p>Esses períodos indicam disponibilidade, não reservas.</p>
        {@render schedule(workspace.private_windows, '')}
      {/if}
      <div class="actions"><Button variant="outline" onclick={groups}>Abrir turmas e planos</Button></div>
    </div>
  </section>
  <aside class="sheet stack">
    <h2>Financeiro</h2>
    <p>Todas as cobranças, sem filtro pela agenda.</p>
    <dl class="ledger">
      <div><dt>Recebido</dt><dd>{money(workspace.totals.Paga)}</dd></div>
      <div><dt>A vencer</dt><dd>{money(workspace.totals.Pendente)}</dd></div>
      <div><dt>Vencido</dt><dd>{money(workspace.totals.Vencida)}</dd></div>
    </dl>
    <Button variant="outline" onclick={finance}>Abrir cobranças</Button>
  </aside>
</div>
