<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import { pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { economia, quantas, type Inteira, type Nome, type Plano } from './regra';

  /** Pôr alguém num plano. A pessoa vê a conta inteira antes: o primeiro mês, os doze e o que ela economiza. */
  interface Props { planos: Plano[]; plano?: Id | null; pessoa?: Nome | null; de: Origem; onfecha: () => void; onpronto: (id: Id) => void; aviso: string }
  const { planos, plano = null, pessoa = null, de, onfecha, onpronto, aviso }: Props = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let quem = $state<Nome | null>(pessoa);
  let nova = $state<string | null>(null);
  // svelte-ignore state_referenced_locally
  let qual = $state<Id | null>(plano ?? (planos.length === 1 ? planos[0]!.id : null));
  let dia = $state('10');
  let erro = $state('');
  let indo = $state(false);
  const p = $derived(planos.find((x) => x.id === qual));
  async function vai(fecha: () => void): Promise<void> {
    if (!quem || !p || indo) return;
    indo = true;
    erro = '';
    try {
      const r = await pede<Inteira>('POST', '/clube/adesoes', { id, plano_id: p.id, paciente_id: quem.id, dia_vence: Number(dia) }, { repete: true });
      fecha();
      festa.mostra(`${quem.nome} está no plano`, `${p.nome}, ${reais(p.preco)} por mês`);
      onpronto(r.adesao.id);
    } catch (e) {
      erro = recado(e);
      indo = false;
    }
  }
</script>

<Pop capa="preco" titulo="Pôr no plano" tipo="centro" largura={420} {de} {onfecha}>
  {#snippet children(fecha)}
    {#if nova !== null}
      {#await import('../pecas/NovoPaciente.svelte') then { default: NovoPaciente }}<NovoPaciente nome={nova} onpronto={(x) => { quem = { id: x.id, nome: x.nome_social ?? x.nome }; nova = null; }} />{/await}<button class="bt solto todo" onclick={() => (nova = null)}>Voltar</button>
    {:else}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void vai(fecha); }}>
      <AchaPaciente rotulo="Quem entra" foco={!quem} escolhido={quem} onescolhe={(x) => (quem = x && { id: x.id, nome: x.nome_social ?? x.nome })} onnovo={sessao.pode('EditarPaciente') ? (n) => (nova = n) : undefined} />
      <fieldset>
        <legend class="rotulo">Qual plano</legend>
        {#each planos as x (x.id)}
          <label class={{ sim: qual === x.id }}><input class="so-leitor" type="radio" name="plano" value={x.id} bind:group={qual} /><span class="linha larga"><b>{x.nome}</b><b>{reais(x.preco)}<small> por mês</small></b></span><small>{x.inclui.map((i) => `${i.nome}, ${quantas(i)}`).join('. ')}{x.desconto ? `. ${x.desconto}% a menos no resto` : ''}</small></label>
        {/each}
      </fieldset>
      <Chips nome="Vence todo dia" opcoes={['5', '10', '15', '20', '25'].map((v) => ({ v, t: v }))} valor={dia} onmuda={(v) => (dia = v)} />
      {#if p}
        <dl class="sobe">
          <div><dt>Primeira, hoje</dt><dd>{reais(p.preco)}</dd></div>
          <div><dt>Em doze meses</dt><dd>{reais(p.preco * 12)}</dd></div>
          {#if economia(p)}<div class="bom"><dt>Usando tudo, economiza por mês</dt><dd>{reais(economia(p)!)}</dd></div>{/if}
          {#if p.carencia_dias}<div><dt>Começa a valer</dt><dd>em {p.carencia_dias} dias</dd></div>{/if}
        </dl>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!quem || !p || indo}>{quem && p ? `Pôr ${quem.nome.split(' ')[0]} no plano` : 'Pôr no plano'}</button>
      <p class="apoio">{aviso}</p>
    </form>{/if}
  {/snippet}
</Pop>

<style>
  fieldset {
    display: grid;
    gap: 8px;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 6px;
  }
  label {
    display: grid;
    gap: 3px;
    padding: 12px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    cursor: pointer;
    transition: border-color 180ms, background-color 180ms;
  }
  label:hover {
    background: var(--nevoa);
  }
  label:has(:focus-visible) {
    outline: 2px solid var(--cor);
    outline-offset: 2px;
  }
  .sim {
    border-color: var(--cor);
    background: var(--suave);
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    padding: 8px 0;
    border-bottom: 1px solid var(--linha);
  }
  dd {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .bom dd {
    color: var(--feito);
  }
</style>
