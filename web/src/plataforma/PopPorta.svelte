<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { AreaId } from '../areas/tipos';
  import { PORTA, type Porta } from './abertura';

  /** A chave da porta: abrir clínica sem convite. Só o dono mexe, e ela nasce fechada. */
  const { porta, planos, areas, manda, de, onfecha, onmudou }: { porta: Porta; planos: Plano[]; areas: { id: AreaId; nome: string }[]; manda: boolean; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let v = $state({ porta: porta.porta, plano: porta.plano, teste_dias: porta.teste_dias, por_dia: porta.por_dia, areas: [...porta.areas], versao: porta.versao });
  // svelte-ignore state_referenced_locally
  const era = $state.snapshot(v);
  const troca = (a: AreaId): void => void (v.areas = areas.map((x) => x.id).filter((x) => (x === a) !== v.areas.includes(x)));
  let erro = $state('');
  let indo = $state(false);
  const mudou = $derived(JSON.stringify(v) !== JSON.stringify(era));
  const endereco = `abrir.${location.host.replace(/^painel\./, '')}`;
  async function guarda(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('PUT', '/plataforma/abertura/porta', v);
      const antes = era;
      avisos.mostra(v.porta === 'fechada' ? 'Porta fechada. Só entra quem tem convite.' : v.porta === 'fila' ? `Quem abrir ${endereco} pode pedir para entrar.` : `Quem abrir ${endereco} cria a clínica na hora.`, () => void pede('PUT', '/plataforma/abertura/porta', { ...antes, versao: antes.versao + 1 }).then(onmudou, (e) => avisos.ruim(recado(e))));
      onmudou();
      fecha();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga')) onmudou();
    }
    indo = false;
  }
</script>

<Pop capa="empresa" titulo="Abrir sem convite" sub="Vale para {endereco} e para o botão do site." {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <div class="modos" role="radiogroup" aria-label="A porta">{#each ['fechada', 'fila', 'aberta'] as const as p (p)}<button role="radio" aria-checked={v.porta === p} disabled={!manda} data-foco={v.porta === p || undefined} onclick={() => (v.porta = p)}><i></i><span><b>{PORTA[p].t}</b><small>{PORTA[p].faz}</small></span></button>{/each}</div>
      {#if v.porta !== 'fechada'}
        <div class="dois surge">
          <label class="campo"><span>Plano</span><select class="entrada" disabled={!manda} bind:value={v.plano}>{#each planos as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>
          <label class="campo"><span>Dias grátis</span><input class="entrada" type="number" min="0" max="90" required disabled={!manda} bind:value={v.teste_dias} /></label>
          {#if v.porta === 'aberta'}<label class="campo"><span>Clínicas por dia, no máximo</span><input class="entrada" type="number" min="1" max="500" disabled={!manda} bind:value={v.por_dia} /><small>Só conta quem pagou.</small></label>{/if}
        </div>
        <fieldset class="surge" disabled={!manda}><legend>Profissões à venda</legend><div class="areas">{#each areas as a (a.id)}<button type="button" class="pilula" aria-pressed={v.areas.includes(a.id)} onclick={() => troca(a.id)}>{a.nome}</button>{/each}</div><p class="apoio">{v.areas.length ? 'Nas outras, o site guarda o e-mail de quem quer ser avisado. Por convite, entra qualquer uma.' : 'Escolha pelo menos uma.'}</p></fieldset>
        <p class="apoio">{v.teste_dias ? `A clínica usa ${plural(v.teste_dias, 'dia', 'dias')} sem pagar. No fim nada é cobrado sozinho.` : 'Zero é pagar antes de entrar: a clínica só começa depois do primeiro pagamento.'}{#if !v.teste_dias && v.porta === 'aberta'}{' '}Isso pede a cobrança ligada, em Stripe e e-mail, e o preço deste plano, em Planos. Sem os dois, quem chega só consegue pedir para entrar.{/if}</p>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if manda}<button class="bt tinta todo" disabled={indo || !mudou || !v.areas.length || !Number.isInteger(v.teste_dias)} onclick={() => guarda(fecha)}>{v.porta === 'fechada' ? 'Fechar a porta' : v.porta === 'fila' ? 'Receber pedidos' : 'Abrir a porta'}</button>
      {:else}<p class="apoio">Só quem é dono mexe na porta.</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .modos {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .modos button {
    display: flex;
    gap: 12px;
    width: 100%;
    padding: 11px 14px;
    text-align: left;
  }
  .modos button + button {
    border-top: 1px solid var(--linha);
  }
  .modos button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .modos button:focus-visible {
    outline-offset: -2px;
  }
  .modos [aria-checked='true'] {
    background: var(--suave);
  }
  i {
    width: 17px;
    height: 17px;
    margin-top: 2px;
    flex: none;
    border: 1.5px solid var(--tinta-3);
    border-radius: 50%;
    background: var(--papel);
    transition: border 160ms var(--curva);
  }
  [aria-checked='true'] i {
    border: 5.5px solid var(--cor);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 8px;
    font-weight: 550;
  }
  .areas {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 10px;
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    align-items: end;
  }
</style>
