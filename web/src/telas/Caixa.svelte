<script lang="ts">
  import { onMount } from 'svelte';
  import Linha from '../caixa/Linha.svelte';
  import PopCancelar from '../caixa/PopCancelar.svelte';
  import PopConfirmar from '../caixa/PopConfirmar.svelte';
  import PopLancamento from '../caixa/PopLancamento.svelte';
  import PopLancar from '../caixa/PopLancar.svelte';
  import PopOrigem from '../caixa/PopOrigem.svelte';
  import Rio from '../caixa/Rio.svelte';
  import { esperando, LADOS, rio, type Lado } from '../caixa/rio';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { diasDo, mesDe, mesFalado, primeiroDia, somaMes, ultimoDia } from '../dinheiro/mes';
  import type { Lancamento, Mes, SomasCaixa } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaDaSemana, diaFalado, diaLongo, SEMANA, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Vazio from '../pecas/Vazio.svelte';

  // Quem vem da Direção já chega no mês, no dia ou na parte que tocou.
  const pede = rota.parametros;
  const chega = /^\d{4}-(0[1-9]|1[0-2])$/.test(pede.get('mes') ?? '') ? pede.get('mes')! : mesDe(sessao.hoje);
  const diaDe = (m: Mes): Dia => (m === mesDe(sessao.hoje) ? sessao.hoje : m < sessao.hoje ? ultimoDia(m) : primeiroDia(m));
  let mes = $state<Mes>(chega);
  let dia = $state<Dia>(diasDo(chega).find((d) => d === pede.get('dia')) ?? diaDe(chega));
  let quantos = $state(12);
  let espera = $state(6);
  const f = new Fonte(async () => {
    const m = mes;
    const r = await tudo<Lancamento, Lista<Lancamento> & { somas: SomasCaixa }>(`/caixa?de=${primeiroDia(m)}&ate=${ultimoDia(m)}`);
    return { mes: m, itens: r.itens, s: r.primeira.somas };
  });
  onMount(() => {
    const lado = pede.get('ver') as Lado | null;
    void f.busca().then(() => { if (lado && lado in LADOS && !pop) pop = { q: 'origem', lado, de: { x: innerWidth / 2, y: innerHeight / 3, w: 0, h: 0 } }; });
    return vigia(['caixa', 'orcamento', 'repasse'], f.busca);
  });
  function vaiMes(m: Mes): void {
    mes = m;
    dia = diaDe(m);
    void f.busca();
  }
  const d = $derived(f.dado);
  const s = $derived(d?.s);
  const v = $derived(d ? rio(d.itens, d.mes, sessao.hoje) : []);
  const fila = $derived(d ? esperando(d.itens) : []);
  const atraso = $derived(fila.filter((l) => l.dia < sessao.hoje));
  const doDia = $derived((d?.itens ?? []).filter((l) => l.dia === dia).sort((a, b) => b.valor - a.valor));
  const deHoje = $derived(v.find((x) => x.dia === sessao.hoje));
  const nome = $derived(mesFalado(mes, sessao.hoje));
  const passou = $derived(mes < mesDe(sessao.hoje));
  const sobra = $derived(s ? s.entrou - s.taxas - s.saiu : 0);
  const fim = $derived(s ? sobra + (passou ? 0 : s.a_entrar - s.a_sair) : 0);
  const manchete = $derived.by(() => {
    if (!s) return 'Caixa';
    if (passou) return `${alta(nome)} ${sobra >= 0 ? `deixou ${reais(sobra)}` : `faltou ${reais(-sobra)}`}`;
    if (deHoje?.entrou) return `${reais(deHoje.entrou)} ${deHoje.entrou === 100 ? 'entrou' : 'entraram'} hoje`;
    return s.a_entrar ? `Faltam ${reais(s.a_entrar)} para entrar` : 'Tudo o que era para entrar entrou';
  });
  const pares = $derived<{ a: Lado; b: Lado; cor: string }[]>([{ a: 'entrou', b: 'a_entrar', cor: 'var(--cor)' }, { a: 'saiu', b: 'a_sair', cor: 'var(--tinta-2)' }]);
  const teto = $derived(s ? Math.max(1, s.entrou + s.a_entrar, s.saiu + s.a_sair) : 1);

  type Aberto = { q: 'ver' | 'confirmar' | 'cancelar'; l: Lancamento; de: Origem } | { q: 'lancar'; de: Origem } | { q: 'origem'; lado: Lado; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (p: Aberto): void => void (pop === p && (pop = null));
  const ver = (l: Lancamento, de: Origem): void => void (pop = { q: 'ver', l, de });
  const edita = sessao.pode('EditarFinanceiro');
</script>

<div class="pagina">
  <header class="linha larga quebra">
    <div class="cresce titulo"><h1>{manchete}</h1><p class="apoio">{s ? (passou ? `Entrou ${reais(s.entrou)} e saiu ${reais(s.saiu)}${s.taxas ? `, com ${reais(s.taxas)} de taxas` : ''}` : `Se tudo o que está previsto acontecer, ${nome} ${fim >= 0 ? `deixa ${reais(fim)}` : `fica faltando ${reais(-fim)}`}`) : 'Buscando o mês'}</p></div>
    <div class="linha quebra"><EscolheMes {mes} onmuda={vaiMes} />{#if edita}<button class="bt tinta" onclick={(e) => (pop = { q: 'lancar', de: origemDe(e) })}><Icone nome="mais" t={18} />Lançar</button>{/if}</div>
  </header>

  {#if d && s}
    <div class={['corpo', { indo: d.mes !== mes }]}>
      <div class="numeros">
        {#each pares as p, i (p.a)}
          <section class="cartao sobe" style:--i={i}>
            <div class="linha larga"><button aria-label="{LADOS[p.a].t}: {reais(s[p.a])}. Ver de onde" onclick={(e) => (pop = { q: 'origem', lado: p.a, de: origemDe(e) })}><span>{LADOS[p.a].t}</span><strong>{reais(s[p.a])}</strong></button>
              <button class="falta" aria-label="{LADOS[p.b].t}: {reais(s[p.b])}. Ver o quê" onclick={(e) => (pop = { q: 'origem', lado: p.b, de: origemDe(e) })}><span>{passou ? (p.b === 'a_entrar' ? 'Não entrou' : 'Não saiu') : LADOS[p.b].t}</span><b>{reais(s[p.b])}</b></button></div>
            <div class="dois"><Tubo p={(s[p.a] + s[p.b]) / teto} cor="color-mix(in srgb, {p.cor} 34%, #fff)" alto={12} /><div class="cima"><Tubo p={s[p.a] / teto} cor={p.cor} alto={12} /></div></div>
          </section>
        {/each}
        <section class="cartao sobra sobe" style:--i={2}><div><span>{passou ? 'Sobrou' : 'Sobra até aqui'}</span><strong>{comSinal(sobra).replace('+ ', '')}</strong><small>{s.taxas ? `já sem ${reais(s.taxas)} de taxas` : 'nenhuma taxa cobrada'}</small></div></section>
      </div>

      <section class="cartao leito sobe" style:--i={3} aria-label="{alta(nome)}, dia a dia"><Rio {v} {dia} onmuda={(x) => { dia = x; quantos = 12; }} /></section>

      <div class="baixo">
        <section>
          <h2>{fila.length ? (atraso.length ? `${plural(atraso.length, 'atrasado', 'atrasados')} e ${plural(fila.length - atraso.length, 'por vir', 'por vir')}` : `${plural(fila.length, 'lançamento espera', 'lançamentos esperam')} confirmação`) : 'Nada esperando confirmação'}</h2>
          <ul class="fila">
            {#each fila.slice(0, espera) as l, i (l.id)}
              <li class={['cartao carta sobe', { vivo: i === 0, tarde: l.dia < sessao.hoje }]} style:--i={i}>
                <button class="cresce" onclick={(e) => ver(l, origemDe(e))}><small class={['corta', { atrasa: l.dia < sessao.hoje }]}>{l.dia < sessao.hoje ? `Era ${diaFalado(l.dia, sessao.hoje) === 'ontem' ? 'ontem' : `em ${diaCurto(l.dia)}`}` : diaFalado(l.dia, sessao.hoje).startsWith('hoje') || diaFalado(l.dia, sessao.hoje).startsWith('amanhã') ? alta(diaFalado(l.dia, sessao.hoje)) : `${alta(SEMANA[diaDaSemana(l.dia)]!)}, ${diaCurto(l.dia)}`}{l.parcelas && l.parcelas > 1 ? `, ${l.parcela} de ${l.parcelas}` : ''}</small><b class="corta">{l.paciente?.nome ?? l.descricao}</b>{#if l.paciente}<small class="corta">{l.descricao}</small>{/if}</button>
                <span class="quanto">{l.tipo === 'saida' ? '\u2212 ' : ''}{reais(l.valor)}</span>
                {#if edita}<button class="bt" aria-label="{l.tipo === 'entrada' ? 'Entrou' : 'Saiu'}: {l.descricao}, {reais(l.valor)}" onclick={(e) => (pop = { q: 'confirmar', l, de: origemDe(e) })}>{l.tipo === 'entrada' ? 'Entrou' : 'Saiu'}</button>{/if}
              </li>
            {:else}<li class="apoio">O que for lançado ou nascer de um orçamento fechado aparece aqui.</li>{/each}
          </ul>
          {#if fila.length > espera}<button class="bt todo mais" onclick={() => (espera += 20)}>Mostrar mais {Math.min(20, fila.length - espera)}</button>{/if}
          {#if !passou}<button class="bt link" onclick={() => vaiMes(somaMes(mes, -1))}>Ver o que ficou de {mesFalado(somaMes(mes, -1), sessao.hoje)}</button>{/if}
        </section>
        <section aria-live="polite">
          <div class="linha larga"><h2>{dia === sessao.hoje ? 'Hoje' : dia === somaDias(sessao.hoje, -1) ? 'Ontem' : alta(diaLongo(dia))}</h2><span class="miudo">{doDia.length ? plural(doDia.length, 'lançamento', 'lançamentos') : ''}</span></div>
          {#key dia}
            <ul class="lista">{#each doDia.slice(0, quantos) as l, i (l.id)}<Linha {l} {i} onver={ver} />{:else}<li class="apoio nada">Nada neste dia. Arraste a gota no rio para ver outro.</li>{/each}</ul>
          {/key}
          {#if doDia.length > quantos}<button class="bt todo" onclick={() => (quantos += 50)}>Mostrar mais {Math.min(50, doDia.length - quantos)}</button>{/if}
        </section>
      </div>
    </div>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>{/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    {#if p.q === 'ver'}<PopLancamento l={p.l} de={p.de} onfecha={() => some(p)} onvai={(q, l, de) => (pop = { q, l, de })} />
    {:else if p.q === 'confirmar'}<PopConfirmar l={p.l} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />
    {:else if p.q === 'cancelar'}<PopCancelar l={p.l} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />
    {:else if p.q === 'lancar'}<PopLancar {dia} de={p.de} onfecha={() => some(p)} onmudou={(l) => { if (mesDe(l.dia) === mes) dia = l.dia; void f.busca(); }} />
    {:else if p.q === 'origem' && d}<PopOrigem itens={d.itens} lado={p.lado} total={d.s[p.lado]} quando="Em {nome}. Toque numa parte para ver os lançamentos." de={p.de} onfecha={() => some(p)} onver={ver} />{/if}
  {/key}
{/if}

<style>
  .pagina,
  .corpo {
    display: grid;
    gap: 18px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  .corpo {
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
  h1 + p {
    margin-top: 6px;
    font-size: 14px;
  }
  .titulo {
    min-width: min(320px, 100%);
  }
  .numeros {
    display: grid;
    grid-template-columns: 1fr 1fr minmax(200px, 0.6fr);
    gap: 16px;
  }
  .numeros section {
    display: grid;
    gap: 10px;
    padding: 14px 18px 18px;
  }
  .numeros button {
    min-height: var(--alvo);
    border-radius: var(--r-p);
  }
  .numeros button:hover strong,
  .numeros button:hover b {
    color: var(--link);
  }
  .numeros span {
    display: block;
    font-size: 13px;
    font-weight: 600;
  }
  .falta {
    text-align: right;
  }
  .falta span {
    font-weight: 400;
    color: var(--tinta-2);
  }
  strong {
    display: block;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
    white-space: nowrap;
  }
  b {
    font-weight: 600;
  }
  .falta b {
    font-size: 15px;
  }
  .dois {
    position: relative;
  }
  .cima {
    position: absolute;
    inset: 0;
  }
  .cima :global(.agua) {
    background: none;
  }
  .sobra small,
  .fila small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .leito {
    padding: 14px 18px;
  }
  .baixo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 40px;
    margin-top: 8px;
  }
  .baixo h2 {
    margin-bottom: 12px;
  }
  .fila {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }
  .fila li:not(.apoio) {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 54px;
    padding: 8px 10px 8px 16px;
  }
  .fila li.carta:hover {
    border-color: var(--linha-forte);
  }
  .fila .vivo {
    border-color: var(--ambar);
  }
  .fila b {
    display: block;
  }
  .fila .atrasa {
    color: var(--atencao);
    font-weight: 500;
  }
  .fila button.cresce {
    min-height: var(--alvo);
  }
  .mais {
    margin-top: 10px;
  }
  .quanto {
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.01em;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .link {
    margin: 6px 0 0 -10px;
  }
  .lista {
    margin-inline: -10px;
  }
  .nada {
    padding: 12px 10px;
  }
  @media (max-width: 1000px) {
    .numeros {
      grid-template-columns: 1fr 1fr;
    }
    .sobra {
      grid-column: 1 / -1;
    }
    .baixo {
      grid-template-columns: minmax(0, 1fr);
      gap: 28px;
    }
  }
  @media (max-width: 620px) {
    .numeros {
      grid-template-columns: minmax(0, 1fr);
      gap: 10px;
    }
    .leito {
      padding: 12px 8px;
    }
    .fila li:not(.apoio) {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 0 12px;
    }
    .fila li > .bt {
      grid-area: 1 / 2 / 3 / 3;
      align-self: center;
      min-width: 88px;
    }
  }
</style>
