<script lang="ts">
  import { Badge } from '#lib/components/ui/badge/index.ts';
  import { Button } from '#lib/components/ui/button/index.ts';
  import { Input } from '#lib/components/ui/input/index.ts';
  import * as Table from '#lib/components/ui/table/index.ts';
  import { Textarea } from '#lib/components/ui/textarea/index.ts';
  import { methods, money, personName, shortDate, type Charge, type Save, type Workspace } from './maison';
  let { workspace, save }: { workspace: Workspace; save: Save } = $props();
  let chargeId = $state('');
  let filter = $state('all');
  let selected = $derived(workspace.charges.find((charge) => charge.id === chargeId));
  let targets = $derived(workspace.charges.filter((charge) =>
    charge.status !== 'Paga' && charge.id !== selected?.id && charge.payer_id === selected?.payer_id && charge.net === selected?.net));
  const period = (charge: Charge) => charge.service_start === charge.service_end
    ? shortDate(charge.service_start) : `${shortDate(charge.service_start)} a ${shortDate(charge.service_end)}`;
</script>

{#if selected}
  <section class="sheet stack">
    <div class="section-head"><h2>{selected.payment ? 'Corrigir baixa' : 'Revisar pagamento'}</h2><Button variant="outline" onclick={() => chargeId = ''}>Fechar</Button></div>
    <p class="notice"><strong>{selected.description}</strong> · {personName(workspace, selected.student_id)}<br />
      Competência: {period(selected)} · Titular na emissão: {personName(workspace, selected.payer_id)}<br />
      Vencimento: {shortDate(selected.due)} · Valor líquido: <strong>{money(selected.net)}</strong>
    </p>
    {#key selected.id}
      {#if selected.payment}
        <p>Recebido em {shortDate(selected.payment.received_on)} por {selected.payment.method}.</p>
        {#each selected.payment.corrections as correction (correction.id)}
          <p class="notice">Correção em {shortDate(correction.corrected_at)} por {correction.operator}: {correction.reason}</p>
        {/each}
        {#if targets.length}
          <form class="stack" onsubmit={async (event) => {
            event.preventDefault();
            const form = new FormData(event.currentTarget);
            if (await save(`charges/${chargeId}/correction`, 'POST', Object.fromEntries(form), 'Baixa transferida.')) chargeId = '';
          }}>
            <label>Cobrança de destino <select name="target_id" required>
              <option value="">Selecione</option>
              {#each targets as target (target.id)}
                <option value={target.id}>{target.description} · {personName(workspace, target.student_id)} · {shortDate(target.due)}</option>
              {/each}
            </select></label>
            <label>Quem está corrigindo <Input name="operator" required /></label>
            <label>Motivo da correção <Textarea name="reason" required /></label>
            <small>A correção preserva a data e o comprovante originais. Não devolve dinheiro.</small>
            <div class="actions"><Button type="submit">Transferir baixa</Button></div>
          </form>
        {:else}<p class="empty">Não há outra cobrança em aberto do mesmo pagador e valor líquido.</p>{/if}
      {:else}
        <form class="stack" enctype="multipart/form-data" onsubmit={async (event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          if (await save(`charges/${chargeId}/payment`, 'POST', form, 'Pagamento registrado.')) chargeId = '';
        }}>
          <div class="form-grid">
            <label>Data do recebimento <Input type="date" name="received_on" max={workspace.today} value={workspace.today} required /></label>
            <label>Forma de pagamento <select name="method" required>
              <option value="">Selecione</option>{#each methods as method (method)}<option>{method}</option>{/each}
            </select></label>
            <label>Comprovante (até 5 MiB) <Input type="file" name="proof" required /></label>
          </div>
          <label class="tick"><input type="checkbox" name="confirmed" value="true" required /> Conferi a cobrança e o comprovante.</label>
          <div class="actions"><Button type="submit">Confirmar baixa</Button></div>
        </form>
      {/if}
    {/key}
  </section>
{/if}

<section class="sheet">
  <div class="section-head"><h2>Cobranças</h2><label>Situação <select bind:value={filter}>
    <option value="all">Todas</option><option>Pendente</option><option>Vencida</option><option>Paga</option>
  </select></label></div>
  <Table.Root>
    <Table.Header><Table.Row>
      <Table.Head>Cobrança</Table.Head><Table.Head>Aluno</Table.Head><Table.Head>Competência</Table.Head>
      <Table.Head>Vencimento</Table.Head><Table.Head>Líquido</Table.Head><Table.Head>Situação</Table.Head><Table.Head>Ações</Table.Head>
    </Table.Row></Table.Header>
    <Table.Body>
      {#each workspace.charges.filter((charge) => filter === 'all' || charge.status === filter) as charge (charge.id)}
        <Table.Row>
          <Table.Cell>{charge.description}</Table.Cell><Table.Cell>{personName(workspace, charge.student_id)}</Table.Cell>
          <Table.Cell>{period(charge)}</Table.Cell><Table.Cell>{shortDate(charge.due)}</Table.Cell>
          <Table.Cell>{money(charge.net)}{#if charge.discount}<small>Desconto de {money(charge.discount)}</small>{/if}</Table.Cell>
          <Table.Cell><Badge variant="secondary" class={charge.status === 'Vencida' ? 'late' : charge.status === 'Paga' ? 'paid' : ''}>{charge.status}</Badge></Table.Cell>
          <Table.Cell>
            {#if charge.payment}
              <Button variant="outline" size="sm" href={`/api/charges/${charge.id}/proof`}>Comprovante</Button>
              <Button variant="ghost" size="sm" onclick={() => chargeId = charge.id}>Corrigir baixa</Button>
            {:else}<Button variant="outline" size="sm" onclick={() => chargeId = charge.id}>Dar baixa</Button>{/if}
          </Table.Cell>
        </Table.Row>
      {:else}<Table.Row><Table.Cell colspan={7} class="empty">Nenhuma cobrança nesta lista.</Table.Cell></Table.Row>{/each}
    </Table.Body>
  </Table.Root>
</section>
