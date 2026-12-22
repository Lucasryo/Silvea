<script lang="ts">
  import type { OrcamentoCurto } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import { chamar, faixa, respondeu } from './regra';

  export type Abre = 'ver' | 'resposta' | 'chance' | 'conta' | 'conversa';
  const { o, i, onabre }: { o: OrcamentoCurto; i: number; onabre: (q: Abre, o: OrcamentoCurto, de: Origem) => void } = $props();
  const quando = $derived(chamar(o, sessao.hoje));
  const espera = $derived(o.situacao === 'enviado');
  const f = $derived(o.chance === null ? null : faixa(o.chance));
</script>

<li class="cartao carta sobe" style:--i={Math.min(i, 8)}>
  <div class="topo">
    <div class="cresce"><h3><Pessoa id={o.paciente.id} nome={o.paciente.nome} /></h3><button class="titulo" onclick={(e) => onabre('ver', o, origemDe(e))}>{o.titulo}</button></div>
    {#if f && o.chance !== null}
      <button class="chance {f.tom}" aria-label="Chance de fechar: {o.chance}%. {f.t}. Ver por quê" onclick={(e) => onabre('chance', o, origemDe(e))}><i aria-hidden="true"><b style:transform="translateY({100 - o.chance}%)"></b></i>{o.chance}%</button>
    {/if}
  </div>
  <button class="valor" aria-label="{reais(o.a_pagar)}, ver em parcelas" onclick={(e) => onabre('conta', o, origemDe(e))}>{reais(o.a_pagar)}</button>
  {#if espera}<p class={{ tarde: quando.tarde }}>{quando.t}</p>
  {:else}<p>{o.situacao === 'recusado' ? (o.motivo ?? 'Sem motivo') : respondeu(o, sessao.fuso)}</p>{#if o.situacao === 'recusado'}<p class="miudo">{respondeu(o, sessao.fuso)}</p>{/if}{/if}
  <div class="linha pe">
    {#if o.situacao !== 'fechado'}<button class="bt so" aria-label="Mensagem pronta para {o.paciente.nome}" onclick={(e) => onabre('conversa', o, origemDe(e))}><Icone nome="conversa" /></button>{/if}
    {#if espera}<button class="bt cresce" onclick={(e) => onabre('resposta', o, origemDe(e))}>Registrar resposta</button>
    {:else if o.situacao === 'recusado'}<button class="bt cresce" onclick={(e) => onabre('resposta', o, origemDe(e))}>{o.chamar_em ? `Chamar em ${diaCurto(o.chamar_em)}` : 'Mudou de ideia'}</button>
    {:else}<span class="etiqueta feito"><Icone nome="certo" t={14} />Fechado</span><button class="bt solto fim" onclick={(e) => onabre('ver', o, origemDe(e))}>Ver</button>{/if}
  </div>
</li>

<style>
  li {
    padding: 14px;
  }
  li:hover {
    border-color: var(--linha-forte);
  }
  .topo {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  h3 {
    font-size: 14px;
  }
  .titulo {
    display: block;
    max-width: 100%;
    min-height: 26px;
    color: var(--tinta-2);
    font-size: 13px;
    text-decoration: underline transparent;
    transition: text-decoration-color 180ms;
  }
  .titulo:hover {
    text-decoration-color: currentColor;
  }
  .chance {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: var(--alvo);
    margin: -8px -8px 0 0;
    padding: 0 8px;
    border-radius: var(--r);
    color: var(--link);
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .chance:hover {
    background: var(--nevoa);
  }
  .chance i {
    width: 9px;
    height: 27px;
    border-radius: var(--r-p);
    background: var(--linha);
    overflow: hidden;
  }
  .chance b {
    display: block;
    height: 100%;
    border-radius: var(--r-p);
    background: var(--cor);
    transition: transform 520ms var(--curva);
  }
  .baixa {
    color: var(--atencao);
  }
  .baixa b {
    background: var(--ambar);
  }
  .meia b {
    background: color-mix(in srgb, var(--cor) 48%, #fff);
  }
  .valor {
    display: block;
    min-height: var(--alvo);
    margin: 2px 0 4px;
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .valor:hover {
    color: var(--link);
  }
  p {
    font-size: 13px;
  }
  .tarde {
    color: var(--atencao);
    font-weight: 500;
  }
  .pe {
    margin-top: 12px;
    gap: 8px;
  }
  .fim {
    margin-left: auto;
  }
  .pe .bt {
    font-size: 13px;
    padding-inline: 10px;
  }
</style>
