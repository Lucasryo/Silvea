<script lang="ts">
  import { ehErro, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { diaCheio } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import { chama, insiste } from './porta';
  import { por } from './respostas';
  import { tela } from './tela.svelte';
  import type { EmCasa } from './tipos';

  /** O dia de hoje, uma coisa por vez. Cada marca sobe a água; errou, toca de novo e volta. */
  const { clinica, nome, inicial }: { clinica: Clinica; nome: string; inicial: EmCasa } = $props();
  // svelte-ignore state_referenced_locally
  let c = $state.raw<EmCasa>(inicial);
  let aberto = $state('');
  let nota = $state<number | null>(null);
  let texto = $state('');
  let indo = $state('');
  let erro = $state('');
  type Item = EmCasa['hoje'][number];
  const cabem = $derived(c.hoje.reduce((t, i) => t + i.vezes_por_dia, 0));
  const feitas = $derived(c.hoje.reduce((t, i) => t + Math.min(i.vezes_por_dia, i.marcas.length), 0));
  const tudo = $derived(cabem > 0 && feitas >= cabem);
  $effect(() => tela.agua(cabem ? 0.06 + (feitas / cabem) * 0.5 : 0.1));
  const pede = (i: Item): boolean => i.pergunta !== null || i.tipo === 'registrar';
  const falta = (i: Item): number => i.vezes_por_dia - i.marcas.length;

  async function manda(caminho: string, corpo: object, chave: string): Promise<void> {
    if (indo) return;
    indo = chave;
    erro = '';
    try {
      c = await insiste(() => chama<EmCasa>('POST', caminho, corpo), (e) => (tela.semRede = e));
      navigator.vibrate?.(12);
      aberto = '';
      nota = null;
      texto = '';
    } catch (e) {
      if (ehErro(e, 'virou_o_dia')) location.reload();
      erro = recado(e);
    }
    indo = '';
  }
  const marca = (i: Item): Promise<void> => manda('/para-casa/marcar', { id: uuid7(), item_id: i.id, dia: c.dia, nota, texto: texto.trim() || null }, i.id);
  function toca(i: Item): void {
    if (!pede(i)) return void marca(i);
    aberto = aberto === i.id ? '' : i.id;
    nota = null;
    texto = '';
  }
  const semana = $derived(c.semana.map((d) => ({ ...d, l: 'DSTQQSS'[new Date(`${d.dia}T12:00:00Z`).getUTCDay()]!, n: d.total ? Math.min(1, d.feitos / d.total) : 0 })));
  const pontas = (i: Item): [string, string] => (i.pergunta === 'dor' ? ['0, sem dor', '10, a pior'] : ['0, péssimo', '10, ótimo']);
</script>

<div class="corpo">
  <div class="sobe"><h1>{tudo ? `Pronto por hoje, ${nome}.` : c.hoje.length ? `${nome}, o de hoje.` : `Hoje é dia de descanso, ${nome}.`}</h1><p class="diz">{c.nome}, {por(c.por.nome)}{c.ate ? `, até ${diaCheio(c.ate)}` : ''}.{!c.hoje.length && c.proximo_dia ? ` O próximo é ${diaCheio(c.proximo_dia)}.` : ''}</p></div>
  <ol class="semana sobe" aria-label="Últimos sete dias">{#each semana as d (d.dia)}<li class={{ hoje: d.dia === c.dia }} style:--n={d.n}><i></i><span aria-hidden="true">{d.l}</span><span class="so-leitor">{diaCheio(d.dia)}: {d.total ? `${d.feitos} de ${d.total}` : 'nada para fazer'}</span></li>{/each}</ol>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#each c.hoje as i, k (i.id)}
    {const f = $derived(falta(i))}
    <section class={['sobe', { feito: f <= 0, aberto: aberto === i.id }]} style:--i={k + 1}>
      <button class="alto" disabled={f <= 0 || Boolean(indo)} aria-expanded={pede(i) && f > 0 ? aberto === i.id : undefined} onclick={() => toca(i)}>
        <span class="cresce"><b>{i.nome}</b>{#if i.quantas}<small>{i.quantas}</small>{/if}</span>
        <span class="copos" aria-label="{i.marcas.length} de {i.vezes_por_dia}">{#each { length: i.vezes_por_dia }, n (n)}<i class={{ cheio: n < i.marcas.length }}></i>{/each}</span>
      </button>
      {#if i.como && f > 0}<p class="como">{i.como}</p>{/if}
      {#if aberto === i.id}
        <form class="abre surge" onsubmit={(e) => { e.preventDefault(); void marca(i); }}>
          {#if i.pergunta === 'dor' || i.pergunta === 'humor'}
            {const [a, b] = $derived(pontas(i))}
            <p id="n-{i.id}">{i.pergunta === 'dor' ? 'Quanto doeu?' : 'Como você está?'}</p>
            <div class="notas" role="radiogroup" aria-labelledby="n-{i.id}">{#each { length: 11 }, n (n)}<button type="button" class="op" role="radio" aria-checked={nota === n} onclick={() => (nota = n)}>{n}</button>{/each}</div>
            <p class="pontas apoio"><span>{a}</span><span>{b}</span></p>
          {/if}
          <label class="campo"><span>{i.tipo === 'registrar' ? 'Escreva do seu jeito' : 'Quer contar alguma coisa?'}</span><textarea class="entrada" rows={i.tipo === 'registrar' ? 4 : 2} maxlength="600" bind:value={texto}></textarea></label>
          <button class="bt tinta todo" disabled={Boolean(indo) || (['dor', 'humor'].includes(i.pergunta ?? '') && nota === null) || (i.tipo === 'registrar' && nota === null && !texto.trim())}>{indo === i.id ? 'Guardando' : i.tipo === 'registrar' ? 'Guardar' : 'Fiz'}</button>
        </form>
      {/if}
      {#each i.marcas as m (m.id)}{#if m === i.marcas.at(-1) || m.texto}<p class="marca"><span class="cresce">{m.quando.length > 5 ? new Date(m.quando).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit', timeZone: clinica.fuso }) : m.quando}{m.nota !== null ? `, nota ${m.nota}` : ''}{m.texto ? `. ${m.texto}` : ''}</span>{#if m === i.marcas.at(-1)}<button class="bt link" disabled={Boolean(indo)} onclick={() => manda('/para-casa/desmarcar', { id: m.id }, i.id)}>Não fiz</button>{/if}</p>{/if}{/each}
    </section>
  {/each}
  {#if c.recado}<p class="recado sobe">{c.recado}<small>{c.por.nome}</small></p>{/if}
  <p class="miudo">{c.por.nome} vê o que você marca e escreve aqui. Não é para urgência: se piorar, ligue para a {clinica.nome}.</p>
</div>

<style>
  .semana {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 6px;
  }
  .semana li {
    position: relative;
    display: grid;
    place-items: center;
    height: 46px;
    overflow: hidden;
    border: 1px solid var(--linha-forte);
    border-radius: 9px;
    background: #fff;
    font-size: 0.86em;
  }
  .semana .hoje {
    border-color: var(--tinta);
    font-weight: 700;
  }
  .semana i {
    position: absolute;
    inset: 0;
    background: var(--cor);
    transform: scaleY(var(--n));
    transform-origin: bottom;
    transition: transform 700ms var(--curva);
  }
  .semana span[aria-hidden] {
    position: relative;
  }
  section {
    border: 1.5px solid #8b8d91;
    border-radius: 13px;
    background: #fff;
  }
  section.feito {
    border-color: var(--linha-forte);
  }
  section.aberto {
    border-color: var(--cor);
  }
  .alto {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 4em;
    padding: 12px 16px;
    text-align: left;
  }
  .alto b,
  .alto small {
    display: block;
  }
  .alto b {
    font-weight: 600;
  }
  .alto small,
  .como,
  .marca {
    color: var(--tinta-2);
    font-size: 0.92em;
  }
  .copos {
    display: flex;
    flex-wrap: wrap;
    justify-content: end;
    gap: 5px;
    max-width: 100px;
  }
  .copos i {
    width: 28px;
    height: 28px;
    border: 2px solid #8b8d91;
    border-radius: 50%;
    transition: background-color 320ms var(--curva), border-color 320ms, scale 320ms var(--curva);
  }
  .copos .cheio {
    border-color: var(--cor);
    background: var(--cor);
    scale: 1.04;
  }
  .como {
    padding: 0 16px 14px;
    white-space: pre-line;
  }
  .abre {
    display: grid;
    gap: 12px;
    padding: 4px 16px 16px;
  }
  .notas {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 6px;
  }
  .notas .op {
    justify-content: center;
    min-height: 46px;
    padding: 0;
  }
  .notas .op:last-child {
    grid-column: span 2;
  }
  .pontas {
    display: flex;
    justify-content: space-between;
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 2px 16px;
    border-top: 1px solid var(--linha);
    white-space: pre-line;
  }
  .recado {
    padding-left: 14px;
    border-left: 3px solid var(--cor);
    white-space: pre-line;
  }
  .recado small {
    display: block;
    color: var(--tinta-2);
  }
</style>
