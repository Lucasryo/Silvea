<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, somaDias } from '../../nucleo/tempo';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { tudo, vigia } from '../../dinheiro/fonte.svelte';
  import Duvida from '../Duvida.svelte';
  import { pal } from '../palavras.svelte';
  import { ate } from '../tempo';
  import type { Dose, Prevencao, TipoPrevencao } from '../tipos';
  import Carteira from './Carteira.svelte';
  import DaPrevencao from './Prevencao.svelte';
  import { porVacina, type Dado } from './regra';

  /** A carteira: uma linha por vacina, as doses em ordem e a próxima em cima. No animal, a prevenção entra na mesma linha do tempo. A data da próxima é sempre a pessoa quem diz. */
  const { paciente, nome, de, onfecha, onmudou }: { paciente: string; nome: string; de?: Origem | undefined; onfecha: () => void; onmudou?: () => void } = $props();
  let l = $state.raw<Dose[] | null>(null);
  let prevs = $state.raw<Prevencao[]>([]);
  /** O que está sendo anotado de prevenção. */
  let p = $state.raw<{ tipo?: TipoPrevencao; produto?: string } | null>(null);
  const vacina = sessao.tem('vacinas'), previne = pal.bicho && sessao.tem('veterinaria');
  let erro = $state('');
  let indo = $state(false);
  /** A mesma vacina já está neste dia: quem sabe se é outra dose é quem aplicou. */
  let duvida = $state('');
  $effect(() => { void JSON.stringify(v); duvida = ''; });
  let papel = $state.raw<Origem | null>(null);
  let v = $state<{ id: string; vacina: string; dose: string; aplicada_em: string; lote: string; fabricante: string; validade: string; local: string; fora: boolean; proxima_em: string } | null>(null);
  // A enfermagem dá a vacina e escreve na carteira.
  const edita = sessao.pode('EditarProntuario') || sessao.pode('ChecarInfusao');
  const id = $props.id();
  async function busca(): Promise<void> {
    try {
      const [d, q] = await Promise.all([vacina ? le<{ itens: Dose[] }>(`/pacientes/${paciente}/vacinas`).then((r) => r.itens) : [], previne ? tudo<Prevencao>(`/pacientes/${paciente}/prevencoes`).then((r) => r.itens) : []]);
      l = d;
      prevs = q;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['vacina', 'prevencao'], () => void busca());
  });
  const grupos = $derived(porVacina(l ?? []));
  function nova(nome = '', fabricante: string | null = null): void {
    erro = '';
    v = { id: uuid7(), vacina: nome, dose: '', aplicada_em: sessao.hoje, lote: '', fabricante: fabricante ?? '', validade: '', local: '', fora: false, proxima_em: '' };
  }
  const daqui = (dias: number): string => somaDias(v!.aplicada_em || sessao.hoje, dias);
  const ATALHOS = [[21, '21 dias'], [30, '30 dias'], [180, '6 meses'], [365, '1 ano']] as const;
  const vencido = $derived(Boolean(v?.validade && v.validade < v.aplicada_em));
  async function guarda(e?: SubmitEvent, outra = false): Promise<void> {
    e?.preventDefault();
    if (!v!.vacina.trim()) return void (erro = 'Diga qual vacina.');
    if (vencido) return void (erro = 'Este lote já tinha vencido no dia da dose. Confira a validade.');
    indo = true;
    erro = duvida = '';
    try {
      const { fora, ...x } = v!;
      await pede('POST', `/pacientes/${paciente}/vacinas`, { ...Object.fromEntries(Object.entries(x).map(([k, q]) => [k, q.trim() || null])), fora, ...(outra && { outra }) }, { repete: true });
      avisos.mostra(`${x.vacina.trim()} na carteira`);
      v = null;
      await busca();
      onmudou?.();
    } catch (x) {
      if (ehErro(x, 'ja_anotada')) duvida = recado(x);
      else erro = recado(x);
    }
    indo = false;
  }
  async function tira(d: { id: string; versao: number }, onde: 'vacinas' | 'prevencoes' = 'vacinas'): Promise<void> {
    try {
      await pede('DELETE', `/${onde}/${d.id}`, { versao: d.versao });
      avisos.mostra('Tirado da carteira');
      await busca();
      onmudou?.();
    } catch (x) {
      avisos.ruim(recado(x));
    }
  }
  const outra = (x: Dado): void => (x.q === 'vacina' ? nova(x.d.vacina, x.d.fabricante) : void (p = { tipo: x.d.tipo, produto: x.d.produto }));
  const usados = $derived([...new Set(prevs.map((x) => x.produto))]);
</script>

<Pop titulo={previne ? 'Vacinas e prevenção' : 'Vacinas'} sub={nome} {de} tipo="gaveta" largura={560} {onfecha}>
  {#snippet children()}
    {#if v}
      <form class="pilha sobe" onsubmit={guarda}>
        <div class="dois">
          <label class="campo"><span>Vacina</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" list="{id}-v" bind:value={v.vacina} autofocus={!v.vacina} autocomplete="off" maxlength="80" /><datalist id="{id}-v">{#each grupos as g (g.nome)}<option value={g.nome}></option>{/each}</datalist></label>
          <label class="campo"><span>Dose</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" bind:value={v.dose} autofocus={Boolean(v.vacina)} autocomplete="off" maxlength="40" placeholder="Primeira, reforço" /></label>
          <label class="campo"><span>Dia da dose</span><input class="entrada" type="date" max={sessao.hoje} bind:value={v.aplicada_em} /></label>
          <label class="campo"><span>Onde aplicou</span><input class="entrada" bind:value={v.local} autocomplete="off" maxlength="60" placeholder={pal.bicho ? 'Coxa direita' : 'Braço esquerdo'} /></label>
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
        {#if duvida}<Duvida texto={duvida} sim="É outra dose" {indo} onsim={() => guarda(undefined, true)} />{/if}
        <div class="linha"><button type="button" class="bt cresce" onclick={() => (v = null)}>Voltar</button><button class="bt tinta cresce" disabled={indo}>Guardar a dose</button></div>
      </form>
    {:else if p}<DaPrevencao {paciente} {...p} {usados} onvolta={() => (p = null)} onpronto={() => { p = null; void busca(); onmudou?.(); }} />
    {:else}
      <div class="linha topo quebra">{#if edita && vacina}<button class="bt tinta" data-foco onclick={() => nova()}>Registrar dose</button>{/if}{#if edita && previne}<button class={['bt', { tinta: !vacina }]} onclick={() => (p = {})}>Registrar prevenção</button>{/if}{#if l?.length}<button class="bt" onclick={(e) => (papel = origemDe(e))}>Ver a carteira</button>{/if}</div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !l}<Osso n={4} alto={58} />
      {:else if !l.length && !prevs.length}<p class="apoio">A carteira está em branco. {previne ? 'A primeira vacina ou o primeiro vermífugo começa a linha.' : 'A primeira dose, daqui ou de outro lugar, começa a linha de cada vacina.'}</p>
      {:else if previne}<Carteira doses={l} prevencoes={prevs} {edita} onoutra={outra} ontira={(x) => tira(x.d, x.q === 'vacina' ? 'vacinas' : 'prevencoes')} />
      {:else}<ul>
        {#each grupos as g, i (g.nome)}
          <li class="sobe" style:--i={i}>
            <div class="linha larga"><b>{g.nome}</b>{#if g.proxima}<span class={['prox', { tarde: g.proxima <= sessao.hoje }]}>{ate(g.proxima, sessao.hoje)}</span>{/if}{#if edita}<button class="bt solto" aria-label="Registrar outra dose de {g.nome}" onclick={() => nova(g.nome, g.doses[0]?.fabricante)}>Outra dose</button>{/if}</div>
            <ol>{#each g.doses as d (d.id)}<li class="dose"><span class="dia">{diaCheio(d.aplicada_em)}</span><span class="cresce">{d.dose ?? 'Dose'}<small>{[d.fora ? 'tomada em outro lugar' : '', d.lote && `lote ${d.lote}`, d.fabricante, d.local?.toLowerCase(), d.por && !d.fora && `por ${d.por}`].filter(Boolean).join(', ')}</small></span>{#if edita && (d.pode_apagar ?? d.aplicada_em === sessao.hoje)}<button class="bt solto" aria-label="Tirar a dose de {g.nome}, {diaCheio(d.aplicada_em)}" onclick={() => tira(d)}>Tirar</button>{/if}</li>{/each}</ol>
          </li>
        {/each}
      </ul>{/if}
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
