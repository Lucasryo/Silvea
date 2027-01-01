<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { diaCheio, diaCurto, MESES, partes } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { FUSO } from './dados';
  import { deQuem, ESTADO, outroMes, resumeNotas, type DoMes, type NotaDoMes } from './notas';

  /** A nota de cada mensalidade que entrou. A Silvea não emite sozinha: aqui está de quem é, com que dados, e onde se escreve o número. */
  const { busca, onclinica }: { busca: string; onclinica: (id: Id) => void } = $props();
  const agora = partes(Date.now(), FUSO).dia.slice(0, 7);
  let mes = $state(agora);
  const f = new Fonte<DoMes>(() => `/plataforma/notas?mes=${mes}`);
  $effect(() => {
    void mes;
    void f.olha();
  });
  let pop = $state.raw<{ i: NotaDoMes; de: Origem } | null>(null);
  let numero = $state('');
  let cancelada = $state(false);
  let erro = $state('');
  let indo = $state(false);
  const itens = $derived((f.v?.itens ?? []).filter((i) => semAcento(`${i.nome} ${i.de?.nome ?? ''} ${i.numero ?? ''}`).includes(semAcento(busca.trim()))));
  const nome = $derived(`${MESES[Number(mes.slice(5)) - 1]} de ${mes.slice(0, 4)}`);
  function abre(i: NotaDoMes, e: Event): void {
    numero = i.numero ?? '';
    cancelada = i.estado === 'cancelada';
    erro = '';
    pop = { i, de: origemDe(e) };
  }
  const copia = (i: NotaDoMes): Promise<void> => navigator.clipboard.writeText(deQuem(i, nome)).then(() => avisos.mostra('Dados copiados.'), () => avisos.ruim('O navegador não deixou copiar.'));
  async function guarda(fecha: () => void): Promise<void> {
    const i = pop!.i;
    indo = true;
    erro = '';
    try {
      f.v = await pede<DoMes>('PUT', `/plataforma/notas/${i.id}/${mes}`, { numero: numero.trim(), cancelada: cancelada && !!numero.trim() }, { repete: false });
      avisos.mostra(!numero.trim() ? 'Número tirado.' : cancelada ? `Nota ${numero.trim()} marcada como cancelada.` : `Nota ${numero.trim()} anotada.`);
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<div class="alto">
  <div class="mes"><button class="bt" aria-label="Mês anterior" onclick={() => (mes = outroMes(mes, -1))}>Anterior</button><h2 aria-live="polite">{nome}</h2><button class="bt" aria-label="Mês seguinte" disabled={mes >= agora} onclick={() => (mes = outroMes(mes, 1))}>Seguinte</button></div>
  {#if f.v}<p role="status">{resumeNotas(f.v.itens)}</p>{/if}
</div>
<Espera {f} n={4} />
{#if f.v}
  <ul>{#each itens as i (i.id)}{const e = $derived(ESTADO[i.estado])}
    <li><span class="cresce"><button class="nome" onclick={() => onclinica(i.id)}>{i.nome}</button><small>{i.de ? i.de.nome : 'A gerência ainda não preencheu os dados da nota'}</small></span><span class="quanto"><b>{reais(i.valor)}</b><small>Entrou em {i.em ? diaCurto(i.em) : ''}</small></span><span class={['etiqueta', e.tom]}>{e.t}{i.numero ? ` ${i.numero}` : ''}</span><button class={['bt', { solto: i.estado === 'emitida' || i.estado === 'cancelada' }]} onclick={(ev) => abre(i, ev)}>{e.faz}</button></li>
  {:else}<li class="nada">{busca.trim() ? 'Nenhuma clínica com esse nome.' : 'Nenhuma mensalidade entrou neste mês.'}</li>{/each}</ul>
{/if}

{#if pop}{const i = $derived(pop.i)}<Pop capa="recebe" titulo={i.nome} sub="{reais(i.valor)}, da mensalidade de {nome}." de={pop.de} largura={420} onfecha={() => (pop = null)}>{#snippet children(fecha)}
  <form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(fecha); }}>
    {#if i.estado === 'cancelar'}<p class="fala">{i.nota_valor && i.nota_valor !== i.valor ? `A nota saiu de ${reais(i.nota_valor)}, e o que ficou com a Silvea foi ${reais(i.valor)}.` : 'O dinheiro foi devolvido depois da nota.'} Cancele na prefeitura e marque aqui.</p>{/if}
    {#if i.de}<div class="de"><p>{deQuem(i, nome)}</p><button type="button" class="bt" onclick={() => copia(i)}>Copiar os dados</button></div>
    {:else}<p class="fala">Peça à gerência para preencher em Meu plano: nome, CPF ou CNPJ e endereço. Sem isso a prefeitura não aceita a nota.</p>{/if}
    <label class="campo"><span>Número da nota que você emitiu</span><input class="entrada" maxlength="40" autocomplete="off" data-foco bind:value={numero} /><small>{i.nota_em ? `Anotada em ${diaCheio(i.nota_em)}. Em branco, tira o número.` : 'A Silvea não emite: ela guarda o número para você saber o que falta.'}</small></label>
    {#if i.numero}<label class="marca"><input type="checkbox" bind:checked={cancelada} /><span>Cancelei esta nota na prefeitura</span></label>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <button class="bt tinta todo" disabled={indo || (!i.numero && !numero.trim())}>Guardar</button>
  </form>{/snippet}</Pop>{/if}

<style>
  .alto {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 24px;
    margin-bottom: 16px;
  }
  .mes {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  h2 {
    min-width: 168px;
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
    text-align: center;
  }
  .alto p {
    color: var(--tinta-2);
  }
  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto auto;
    column-gap: 24px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  li {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    align-items: center;
    row-gap: 6px;
    min-height: 60px;
    padding: 10px 16px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .nada {
    display: block;
    color: var(--tinta-2);
  }
  li .bt {
    justify-self: end;
  }
  .nome {
    font-weight: 600;
    text-align: left;
  }
  .nome:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  small,
  .quanto b {
    display: block;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .quanto b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .etiqueta {
    justify-self: start;
  }
  .de,
  .fala {
    padding: 14px;
    border-radius: var(--r-m);
    background: var(--nevoa);
  }
  .de p {
    margin-bottom: 12px;
    white-space: pre-line;
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
  }
  .marca input {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  @media (max-width: 680px) {
    .mes {
      width: 100%;
      justify-content: space-between;
    }
    h2 {
      min-width: 0;
    }
    ul {
      grid-template-columns: minmax(0, 1fr) auto;
      column-gap: 16px;
    }
    li {
      padding: 14px 16px;
    }
    .quanto {
      text-align: right;
    }
  }
</style>
