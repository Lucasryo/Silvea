<script lang="ts">
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, somaDias } from '../../nucleo/tempo';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { ate } from '../tempo';
  import type { Dose } from '../tipos';
  import { porVacina, type Vacina } from './regra';

  /** A carteira: uma linha por vacina, as doses em ordem e a próxima em cima. A data da próxima é sempre a pessoa quem diz. */
  const { paciente, nome, de, onfecha, onmudou }: { paciente: string; nome: string; de?: Origem | undefined; onfecha: () => void; onmudou?: () => void } = $props();
  let l = $state.raw<Dose[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let papel = $state.raw<Origem | null>(null);
  let v = $state<{ id: string; vacina: string; dose: string; aplicada_em: string; lote: string; fabricante: string; validade: string; local: string; fora: boolean; proxima_em: string } | null>(null);
  // A enfermagem dá a vacina e escreve na carteira.
  const edita = sessao.pode('EditarProntuario') || sessao.pode('ChecarInfusao');
  const id = $props.id();
  async function busca(): Promise<void> {
    try {
      l = (await le<{ itens: Dose[] }>(`/pacientes/${paciente}/vacinas`)).itens;
    } catch (e) {
      erro = recado(e);
    }
  }
  void busca();
  const grupos = $derived(porVacina(l ?? []));
  function nova(x?: Vacina): void {
    erro = '';
    v = { id: uuid7(), vacina: x?.nome ?? '', dose: '', aplicada_em: sessao.hoje, lote: '', fabricante: x?.doses[0]?.fabricante ?? '', validade: '', local: '', fora: false, proxima_em: '' };
  }
  const daqui = (dias: number): string => somaDias(v!.aplicada_em || sessao.hoje, dias);
  const ATALHOS = [[21, '21 dias'], [30, '30 dias'], [180, '6 meses'], [365, '1 ano']] as const;
  const vencido = $derived(Boolean(v?.validade && v.validade < v.aplicada_em));
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!v!.vacina.trim()) return void (erro = 'Diga qual vacina.');
    if (vencido) return void (erro = 'Este lote já tinha vencido no dia da dose. Confira a validade.');
    indo = true;
    erro = '';
    try {
      const { fora, ...x } = v!;
      await pede('POST', `/pacientes/${paciente}/vacinas`, { ...Object.fromEntries(Object.entries(x).map(([k, q]) => [k, q.trim() || null])), fora }, { repete: true });
      avisos.mostra(`${x.vacina.trim()} na carteira`);
      v = null;
      await busca();
      onmudou?.();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
  async function tira(d: Dose): Promise<void> {
    try {
      await pede('DELETE', `/vacinas/${d.id}`, { versao: d.versao });
      avisos.mostra('Dose tirada da carteira');
      await busca();
      onmudou?.();
    } catch (x) {
      avisos.ruim(recado(x));
    }
  }
</script>

<Pop titulo="Vacinas" sub={nome} {de} tipo="gaveta" largura={560} {onfecha}>
  {#snippet children()}
    {#if v}
      <form class="pilha sobe" onsubmit={guarda}>
        <div class="dois">
          <label class="campo"><span>Vacina</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" list="{id}-v" bind:value={v.vacina} autofocus={!v.vacina} autocomplete="off" maxlength="80" /><datalist id="{id}-v">{#each grupos as g (g.nome)}<option value={g.nome}></option>{/each}</datalist></label>
          <label class="campo"><span>Dose</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" bind:value={v.dose} autofocus={Boolean(v.vacina)} autocomplete="off" maxlength="40" placeholder="Primeira, reforço" /></label>
          <label class="campo"><span>Dia da dose</span><input class="entrada" type="date" max={sessao.hoje} bind:value={v.aplicada_em} /></label>
          <label class="campo"><span>Onde aplicou</span><input class="entrada" bind:value={v.local} autocomplete="off" maxlength="60" placeholder="Braço esquerdo" /></label>
        </div>
        <label class="marca"><input type="checkbox" bind:checked={v.fora} /><span>Foi tomada em outro lugar</span></label>
        {#if !v.fora}<div class="dois tres sobe">
          <label class="campo"><span>Lote</span><input class="entrada" bind:value={v.lote} autocomplete="off" maxlength="40" /></label>
          <label class="campo"><span>Validade do lote</span><input class="entrada" type="date" bind:value={v.validade} aria-invalid={vencido ? 'true' : undefined} /></label>
          <label class="campo"><span>Fabricante</span><input class="entrada" bind:value={v.fabricante} autocomplete="off" maxlength="60" /></label>
        </div>{/if}
        <div class="campo"><label for="{id}-p">Próxima dose</label>
          <div class="linha quebra"><input id="{id}-p" class="entrada data" type="date" min={v.aplicada_em} bind:value={v.proxima_em} />{#each ATALHOS as [n, t] (n)}<button type="button" class="pilula" aria-pressed={v.proxima_em === daqui(n)} onclick={() => (v!.proxima_em = v!.proxima_em === daqui(n) ? '' : daqui(n))}>{t}</button>{/each}</div>
          <small class="apoio">Quem diz é você. Em branco, ninguém é chamado.</small></div>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha"><button type="button" class="bt cresce" onclick={() => (v = null)}>Voltar</button><button class="bt tinta cresce" disabled={indo}>Guardar a dose</button></div>
      </form>
    {:else}
      <div class="linha topo">{#if edita}<button class="bt tinta" data-foco onclick={() => nova()}>Registrar dose</button>{/if}{#if l?.length}<button class="bt" onclick={(e) => (papel = origemDe(e))}>Ver a carteira</button>{/if}</div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !l}<Osso n={4} alto={58} />
      {:else if !l.length}<p class="apoio">A carteira está em branco. A primeira dose, daqui ou de outro lugar, começa a linha de cada vacina.</p>{/if}
      <ul>
        {#each grupos as g, i (g.nome)}
          <li class="sobe" style:--i={i}>
            <div class="linha larga"><b>{g.nome}</b>{#if g.proxima}<span class={['prox', { tarde: g.proxima <= sessao.hoje }]}>{ate(g.proxima, sessao.hoje)}</span>{/if}{#if edita}<button class="bt solto" aria-label="Registrar outra dose de {g.nome}" onclick={() => nova(g)}>Outra dose</button>{/if}</div>
            <ol>{#each g.doses as d (d.id)}<li class="dose"><span class="dia">{diaCheio(d.aplicada_em)}</span><span class="cresce">{d.dose ?? 'Dose'}<small>{[d.fora ? 'tomada em outro lugar' : '', d.lote && `lote ${d.lote}`, d.fabricante, d.local?.toLowerCase(), d.por && !d.fora && `por ${d.por}`].filter(Boolean).join(', ')}</small></span>{#if edita && d.aplicada_em === sessao.hoje}<button class="bt solto" aria-label="Tirar a dose de {g.nome} de hoje" onclick={() => tira(d)}>Tirar</button>{/if}</li>{/each}</ol>
          </li>
        {/each}
      </ul>
    {/if}
  {/snippet}
</Pop>
{#if papel}{#await import('../../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Carteira de vacinas de {nome}" folhas={[{ nome: 'Carteira', caminho: `/pacientes/${paciente}/vacinas/papel` }]} de={papel!} onfecha={() => (papel = null)} />{/await}{/if}

<style>
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .tres {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .data {
    width: 160px;
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: var(--alvo);
  }
  .topo {
    gap: 8px;
    margin-bottom: 14px;
  }
  .campo label {
    font-size: 13px;
  }
  ul > li {
    padding: 8px 0 10px;
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
  .prox {
    margin-left: auto;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .prox.tarde {
    color: var(--atencao);
    font-weight: 600;
  }
  .dose {
    display: flex;
    align-items: baseline;
    gap: 14px;
    padding: 3px 0;
  }
  .dia {
    flex: none;
    width: 84px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  @media (max-width: 480px) {
    .tres {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
