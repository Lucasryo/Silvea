<script lang="ts">
  import { onMount } from 'svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe, nomeMes, somaMes } from '../dinheiro/mes';
  import type { Direcao, Mes } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { caiu, contra, decisoes, escala, faltas, manchete, porque, temAntes } from '../direcao/leitura';
  import Pede from '../direcao/Pede.svelte';
  import PopAgenda from '../direcao/PopAgenda.svelte';
  import PopMeta from '../direcao/PopMeta.svelte';
  import PopNumero, { type Qual } from '../direcao/PopNumero.svelte';
  import PopParados from '../direcao/PopParados.svelte';
  import { le } from '../nucleo/api';
  import { centoCheio, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Centavos } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Vazio from '../pecas/Vazio.svelte';

  let mes = $state<Mes>(mesDe(sessao.hoje));
  const f = new Fonte(() => le<Direcao>(`/direcao?mes=${mes}`));
  onMount(() => {
    void f.busca();
    return vigia(['caixa', 'orcamento', 'autorizacao', 'meta', 'repasse'], f.busca);
  });
  const d = $derived(f.dado);
  const antes = $derived(nomeMes(somaMes(mes, -1)));
  /** Com gente por perto, os valores somem e a tela continua útil. Fica guardado neste aparelho. */
  const CHAVE = 'silvea-esconde-valores';
  let esconde = $state(localStorage.getItem(CHAVE) === '1');
  function vira(): void {
    esconde = !esconde;
    localStorage.setItem(CHAVE, esconde ? '1' : '0');
  }
  const R = $derived((v: Centavos): string => (esconde ? 'R$ \u2022\u2022\u2022' : reais(v)));
  const e = $derived(d && escala(d));
  const pede = $derived(d ? decisoes(d, { meta: sessao.pode('DefinirMetas') }, R) : []);
  const LIMITE = 7;
  type Aberto = { q: 'numero'; qual: Qual; de: Origem } | { q: 'agenda'; foco?: string; de: Origem } | { q: 'meta'; de: Origem } | { q: 'parados' | 'guias'; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (p: Aberto): void => void (pop === p && (pop = null));
  const num = (qual: Qual) => (ev: Event & { currentTarget: EventTarget | null }): void => void (pop = { q: 'numero', qual, de: origemDe(ev as MouseEvent) });
</script>

<div class="pagina">
  <header class="linha larga quebra">
    <div class="cresce titulo"><h1>{d ? manchete(d, R) : 'Direção'}</h1>{#if d}<p class="apoio">{porque(d, R)} <button class="como" onclick={num('como')}>Como comparamos</button></p>{/if}</div>
    <div class="linha"><EscolheMes {mes} max={mesDe(sessao.hoje)} onmuda={(m) => { mes = m; void f.busca(); }} /><button class="bt solto" aria-pressed={esconde} onclick={vira}><Icone nome="olho" t={18} />{esconde ? 'Mostrar' : 'Esconder'}</button></div>
  </header>

  {#if d && e}
    <div class={['grade', { indo: d.mes !== mes }]}>
      <div class="pede"><Pede v={pede} onabre={(q, x, de) => (pop = q === 'agenda' ? { q, foco: x.id.replace('agenda-', ''), de } : { q, de })} /></div>
      <div class="quatro">
      <button class="cartao carta sobe" style:--i={1} onclick={num('entrou')}><span class="linha larga"><b>Entrou</b><small>{contra(d.entrou, R)}</small></span><strong>{R(d.entrou.valor)}</strong><Tubo p={e.de(d.entrou.valor)} marca={d.entrou.antes ? e.de(d.entrou.antes) : null} /></button>
      <button class="cartao carta sobe" style:--i={2} onclick={num('vai_entrar')}><span class="linha larga"><b>{d.acabou ? 'Não entrou' : 'Vai entrar'}</b><small class={{ falta: d.vai_entrar.atrasado }}>{d.vai_entrar.atrasado ? `${R(d.vai_entrar.atrasado)} já venceu` : d.acabou ? 'no mês' : 'até o fim do mês'}</small></span><strong>{R(d.vai_entrar.valor)}</strong><Tubo de={e.de(d.entrou.valor)} p={e.de(d.vai_entrar.valor)} cor="color-mix(in srgb, var(--cor) 45%, #fff)" /></button>
      <button class="cartao carta sobe" style:--i={3} onclick={num('saiu')}><span class="linha larga"><b>Saiu</b><small>{contra(d.saiu, R)}</small></span><strong>{R(d.saiu.valor)}</strong><Tubo p={e.de(d.saiu.valor)} marca={d.saiu.antes ? e.de(d.saiu.antes) : null} cor="var(--tinta-2)" /></button>
      <button class="cartao carta sobe" style:--i={4} onclick={num('sobra')}><span class="linha larga"><b>{d.sobra.valor < 0 ? 'Falta' : 'Sobra'}</b><small>{d.acabou ? 'no mês' : 'até ontem'}</small></span><strong>{R(Math.abs(d.sobra.valor))}</strong><Tubo de={e.de(Math.min(d.saiu.valor, d.entrou.valor))} p={e.de(Math.abs(d.sobra.valor))} cor={d.sobra.valor < 0 ? 'var(--critico)' : 'var(--feito)'} /></button>
      </div>

      {#each d.agenda.profissionais.slice(0, LIMITE) as p, i (p.id)}
        <button class="cartao carta sobe vaso" style:--i={5 + i} aria-label="{p.nome}: {centoCheio(p.ocupacao)} da agenda ocupada{temAntes(p) ? `, ${antes} ${centoCheio(p.antes.ocupacao)}` : ''}" onclick={(ev) => (pop = { q: 'agenda', foco: p.id, de: origemDe(ev) })}><span class="cresce"><b class="corta">{p.curto}</b><strong>{p.abertas_min ? centoCheio(p.ocupacao) : 'Fechada'}</strong><small class={{ falta: caiu(p) }}>{caiu(p) ? `caiu, era ${centoCheio(p.antes.ocupacao)}` : temAntes(p) ? `${antes}, ${centoCheio(p.antes.ocupacao)}` : 'da agenda ocupada'}</small></span><Tubo em p={p.ocupacao / 10000} marca={temAntes(p) ? p.antes.ocupacao / 10000 : null} cor={caiu(p) ? 'var(--ambar)' : 'var(--cor)'} /></button>
      {/each}
      <button class="cartao carta sobe" style:--i={9} onclick={(ev) => (pop = { q: 'agenda', de: origemDe(ev) })}><b>Faltas</b><strong>{centoCheio(faltas(d.agenda))}</strong><small>{d.agenda.faltas} em {plural(d.agenda.horarios, 'horário', 'horários')}{d.agenda.antes.horarios ? `, era ${centoCheio(faltas(d.agenda.antes))}` : ''}{d.agenda.profissionais.length > LIMITE ? `. Ver os ${d.agenda.profissionais.length}` : ''}</small></button>

      <button class="cartao carta sobe se" style:--i={10} onclick={(ev) => (pop = { q: 'meta', de: origemDe(ev) })}><b>{d.acabou ? 'Como ficou' : 'E se...'}</b><strong>{R(d.previsao)}</strong><small>{d.meta ? (d.meta.falta > 0 ? `faltam ${R(d.meta.falta)} para a meta` : `passa da meta, ${R(d.meta.valor)}`) : d.acabou ? 'não havia meta' : 'previsão, ainda sem meta'}</small></button>
      <button class="cartao carta sobe" style:--i={11} onclick={(ev) => (pop = { q: 'parados', de: origemDe(ev) })}><b>Orçamentos parados</b><strong>{R(d.orcamentos_parados.valor)}</strong><small>{d.orcamentos_parados.n ? `${d.orcamentos_parados.n} sem resposta${d.orcamentos_parados.maiores[0] ? `, o maior é ${R(d.orcamentos_parados.maiores[0].valor)}` : ''}` : 'todos tiveram resposta em 15 dias'}</small></button>
      <button class="cartao carta sobe" style:--i={12} onclick={(ev) => (pop = { q: 'guias', de: origemDe(ev) })}><b>Autorizações</b><strong>{d.autorizacoes.esperando}</strong><small>{d.autorizacoes.esperando ? `sem resposta${d.autorizacoes.mais_antigas[0] ? `, até ${plural(d.autorizacoes.mais_antigas[0].dias, 'dia', 'dias')}` : ''}` : 'nenhuma esperando o convênio'}</small></button>
      {#if d.hoje}<button class="cartao carta sobe" style:--i={13} onclick={num('hoje')}><b>Hoje</b><strong>{R(d.hoje.entrou)}</strong><small>{d.hoje.saiu ? `entrou, e saiu ${R(d.hoje.saiu)}` : 'entrou até agora'}</small></button>{/if}
    </div>
    <p class="miudo">{#if d.entrou.antes}O traço escuro é {antes}{d.acabou ? '' : ' no mesmo dia'}.{' '}{/if}{d.acabou ? '' : 'Tudo vai até ontem, menos o cartão Hoje e a previsão.'}</p>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>{/if}
</div>

{#if pop && d}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    {#if p.q === 'numero'}<PopNumero {d} qual={p.qual} de={p.de} onfecha={() => some(p)} />
    {:else if p.q === 'agenda'}<PopAgenda {d} foco={p.foco} de={p.de} onfecha={() => some(p)} />
    {:else if p.q === 'meta'}<PopMeta {d} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />
    {:else}<PopParados {d} qual={p.q} de={p.de} onfecha={() => some(p)} />{/if}
  {/key}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 20px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  .titulo {
    min-width: min(420px, 100%);
  }
  h1 {
    text-wrap: balance;
  }
  h1 + p {
    max-width: 72ch;
    margin-top: 6px;
    font-size: 14px;
  }
  .como {
    display: inline;
    padding: 12px 4px;
    margin: -12px 0;
    border-radius: var(--r-p);
    color: var(--link);
    font-weight: 600;
  }
  .como:hover {
    text-decoration: underline;
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 16px;
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
  .pede {
    grid-column: span 2;
    display: grid;
  }
  .quatro {
    grid-column: span 2;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }
  .grade button.carta {
    display: grid;
    align-content: start;
    gap: 3px;
    min-width: 0;
    padding: 16px 18px;
  }
  .quatro button.carta {
    padding-bottom: 20px;
  }
  .quatro .carta :global(.tubo) {
    margin-top: 8px;
  }
  .grade button.vaso {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .vaso :global(.tubo) {
    margin-right: 6px;
    flex: none;
  }
  b {
    font-weight: 600;
  }
  strong {
    display: block;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.25;
    white-space: nowrap;
  }
  small {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .falta {
    color: var(--atencao);
    font-weight: 500;
  }
  .se {
    background: var(--suave);
    border-color: transparent;
  }
  .se small {
    color: var(--link);
  }
  @media (max-width: 1180px) {
    .grade {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  @media (max-width: 620px) {
    .grade,
    .quatro {
      gap: 10px;
    }
    .grade button.carta {
      padding: 14px;
    }
    .quatro .linha {
      flex-direction: column;
      align-items: flex-start;
      gap: 0;
    }
    strong {
      font-size: 18px;
    }
    .grade button.vaso {
      gap: 8px;
    }
    .vaso :global(.tubo) {
      width: 30px;
      height: 64px;
      margin-right: 4px;
    }
  }
</style>
