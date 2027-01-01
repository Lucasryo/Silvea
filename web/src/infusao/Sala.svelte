<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import type { Mudou } from '../nucleo/aovivo';
  import { duracao, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { NaSala } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Bolsa from './Bolsa.svelte';
  import { agoraNa, cheia, corDa } from './conta';
  import PopPoltrona from './PopPoltrona.svelte';

  /** A sala vista da porta: cada poltrona com a bolsa no nível de agora. O que pede a mão vem marcado. */
  let itens = $state.raw<NaSala[] | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ f: NaSala; de: Origem } | null>(null);
  let vez = 0;
  async function busca(): Promise<void> {
    const v = ++vez;
    try {
      const l = (await le<{ itens: NaSala[] }>('/infusoes/sala')).itens;
      if (v === vez) [itens, erro] = [l, ''];
    } catch (e) {
      if (v === vez) erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    let t: ReturnType<typeof setTimeout>;
    const a = aoVivo.ouve('mudou', (x) => {
      if ((x as Mudou).tipo !== 'infusao') return;
      clearTimeout(t);
      t = setTimeout(() => void busca(), 250);
    });
    const b = aoVivo.ouve('recarregue', () => void busca());
    return () => {
      clearTimeout(t);
      a();
      b();
    };
  });
  const h = (q: number): string => horaDe(q, sessao.fuso);
  interface Vista { f: NaSala; a: ReturnType<typeof agoraNa>; diz: string; sub: string; tom: '' | 'atencao' | 'feito'; peso: number }
  function ve(f: NaSala): Vista {
    const a = agoraNa(f, sessao.agora);
    const p = a.proxima;
    const ontem = partes(f.assinada_em, sessao.fuso).dia !== sessao.hoje;
    if (a.corre) {
      const perto = a.corre.resta <= 5;
      return { f, a, diz: perto ? `Acaba em ${a.corre.resta} min` : `${duracao(a.corre.resta)} para acabar`, sub: p ? `Depois, ${p.item.medicamento}` : 'É a última bolsa', tom: perto ? 'atencao' : '', peso: perto ? 100 - a.corre.resta : 10 };
    }
    if (p) return { f, a, diz: ontem ? 'Folha de outro dia' : f.checagens.length ? 'Trocar a bolsa' : p.atraso > 9 ? 'Ainda não começou' : 'Vai começar', sub: `${p.item.medicamento}${p.as ? `, prevista para ${h(p.as)}` : ''}`, tom: ontem || p.atraso > 9 || f.checagens.length ? 'atencao' : '', peso: ontem ? 200 : f.checagens.length ? 150 : 50 + Math.min(40, p.atraso) };
    return { f, a, diz: 'Pronta para encerrar', sub: 'Tudo registrado', tom: 'feito', peso: 120 };
  }
  const vistas = $derived((itens ?? []).map(ve));
  const sentados = $derived(vistas.filter((v) => v.f.poltrona).sort((a, b) => a.f.poltrona! - b.f.poltrona!));
  const semLugar = $derived(vistas.filter((v) => !v.f.poltrona));
  /** Um cartão vivo por tela: o que mais pede a mão agora. */
  const vivo = $derived(vistas.reduce<Vista | null>((m, v) => (v.peso > 40 && (!m || v.peso > m.peso) ? v : m), null)?.f.id);
  const correndo = $derived(vistas.filter((v) => v.a.corre).length);
  const pedem = $derived(vistas.filter((v) => v.tom).length);
  const medico = $derived(sessao.pode('Prescrever') && Boolean(sessao.eu?.usuario.profissional_id));
</script>

<div class="pagina sala">
  <header class="linha larga quebra">
    <div><h1>Sala de infusão</h1><p class="apoio" aria-live="polite">{itens ? (itens.length ? `${plural(itens.length, 'folha aberta', 'folhas abertas')}, ${plural(correndo, 'bolsa correndo', 'bolsas correndo')}. ${pedem ? `${plural(pedem, 'pede', 'pedem')} atenção.` : 'Tudo no tempo.'}` : 'Ninguém na sala agora.') : 'Buscando'}</p></div>
    {#if medico}<button class="bt tinta" onclick={() => rota.vai('/infusao/nova')}>Prescrever infusão</button>{/if}
  </header>
  {#if erro}<p class="erro linha" role="alert">{erro}<button class="bt" onclick={busca}>Tentar de novo</button></p>{/if}
  {#snippet cartao(v: Vista, n: number)}
    {const i = $derived(v.a.corre?.item ?? v.a.proxima?.item)}
    <li class={['cartao carta sobe', { vivo: vivo === v.f.id }]} style:--i={n}>
      <a href="/infusao/{v.f.id}" onclick={(e) => { if (e.ctrlKey || e.metaKey) return; e.preventDefault(); rota.vai(`/infusao/${v.f.id}`); }}>
        <span class="bolsa"><Bolsa nivel={v.a.corre ? v.a.corre.nivel : i && !v.f.checagens.length ? cheia(i.volume_ml) : 0} cor={i ? corDa(i.medicamento) : '#D9D7D1'} w={66} corre={Boolean(v.a.corre)} /></span>
        <span class="cresce">
          <b class="nome">{v.f.paciente.nome}</b>
          <strong class={v.tom}>{v.diz}</strong>
          <span class="sub">{v.a.corre ? `${v.a.corre.item.medicamento} até ${h(v.a.corre.ate)}` : v.sub}</span>
          {#if v.a.corre}<small>{v.sub}</small>{/if}
          {#if v.f.alergias.length}<span class="etiqueta critico"><Icone nome="alerta" />{v.f.alergias.map((a) => a.substancia).join(', ')}</span>{/if}
        </span>
      </a>
      <button class="lugar" aria-label="{v.f.poltrona ? `Poltrona ${v.f.poltrona}` : 'Sem poltrona'}, {v.f.paciente.nome}: mudar" disabled={!sessao.pode('ChecarInfusao')} onclick={(e) => (pop = { f: v.f, de: origemDe(e) })}>{v.f.poltrona ?? 'Sentar'}</button>
      <div class="andamento" role="img" aria-label="{v.f.itens.filter((x) => !x.se_necessario).length - v.f.faltam} de {v.f.itens.filter((x) => !x.se_necessario).length} registrados">{#each v.f.itens.filter((x) => !x.se_necessario) as x (x.id)}<i class={{ ok: v.f.checagens.some((c) => c.item_id === x.id && !c.corrigida) }} style:--c={corDa(x.medicamento)} style:flex-grow={x.minutos ?? 10}></i>{/each}</div>
    </li>
  {/snippet}
  {#if semLugar.length}<section><h2>Esperam poltrona</h2><ul>{#each semLugar as v, n (v.f.id)}{@render cartao(v, n)}{/each}</ul></section>{/if}
  {#if sentados.length}<section><h2>Nas poltronas</h2><ul>{#each sentados as v, n (v.f.id)}{@render cartao(v, semLugar.length + n)}{/each}</ul></section>{/if}
  {#if itens && !itens.length}<div class="vazia sobe"><Bolsa nivel={0} cor="#D9D7D1" w={72} /><div><h2>A sala está livre</h2><p class="apoio">A folha aparece aqui assim que alguém assina.</p></div></div>{/if}
</div>
{#if pop}
  {const f = $derived(pop.f)}
  <PopPoltrona atual={f.poltrona} nome={f.paciente.nome} de={pop.de} onfecha={() => (pop = null)} onescolhe={async (poltrona) => { await pede('PUT', `/infusoes/${f.id}/poltrona`, { versao: f.versao, poltrona }); await busca(); }} />
{/if}

<style>
  .sala {
    display: grid;
    gap: 26px;
    align-content: start;
  }
  h1 {
    margin-bottom: 4px;
  }
  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(330px, 1fr));
    gap: 14px;
    margin-top: 12px;
  }
  li {
    position: relative;
    overflow: hidden;
  }
  li:hover {
    transform: translateY(-3px);
    border-color: var(--linha-forte);
  }
  li.vivo {
    border-color: var(--ambar);
    box-shadow: 0 0 0 1px var(--ambar);
  }
  a {
    display: flex;
    gap: 18px;
    min-height: 164px;
    padding: 18px 18px 24px;
  }
  .bolsa {
    flex: none;
  }
  .nome {
    display: block;
    padding-right: 74px;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  strong {
    display: block;
    margin: 18px 0 2px;
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  strong.atencao {
    color: var(--atencao);
  }
  strong.feito {
    color: var(--feito);
  }
  .sub,
  small {
    display: block;
    color: var(--tinta-2);
  }
  small {
    font-size: 13px;
  }
  .etiqueta {
    margin-top: 8px;
    white-space: normal;
  }
  .lugar {
    position: absolute;
    right: 12px;
    top: 12px;
    min-width: 48px;
    height: var(--alvo-g);
    padding: 0 12px;
    border-radius: var(--r);
    background: var(--suave);
    color: var(--link);
    font-size: 15px;
    font-weight: 600;
    text-align: center;
  }
  .andamento {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    gap: 3px;
    padding: 0 3px 3px;
  }
  .andamento i {
    height: 6px;
    border-radius: 3px;
    background: var(--linha);
  }
  .andamento .ok {
    background: var(--c);
  }
  .vazia {
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 36px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  @media (max-width: 760px) {
    ul {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
