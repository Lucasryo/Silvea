<script lang="ts">
  import type { OrcamentoCurto } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Chance from './Chance.svelte';
  import { quandoCurto, respondeu, type Abre, type Vivo } from './regra';

  interface Props { o: OrcamentoCurto; vivo?: Vivo | null; onabre: (q: Abre, o: OrcamentoCurto, de: Origem) => void; onresolve: (de: Origem) => void; onlarga: () => void }
  const { o, vivo = null, onabre, onresolve, onlarga }: Props = $props();
  const quando = $derived(quandoCurto(o, sessao.hoje));
  const espera = $derived(o.situacao === 'enviado');
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class={['cartao', { vivo }]} onclick={naLinha((e) => onabre('ver', o, origemDe(e)))}>
  {#if vivo}<div class="diz"><p><b>{vivo.t}</b>{vivo.s}</p><button class="bt solto so dedo" aria-label="Tirar este aviso" onclick={onlarga}><Icone nome="x" /></button></div>{/if}
  <div class="linha larga"><h3 class="corta"><Pessoa id={o.paciente.id} nome={o.paciente.nome} /></h3><button class="valor dedo" aria-label="{reais(o.a_pagar)}, ver em parcelas" onclick={(e) => onabre('conta', o, origemDe(e))}>{reais(o.a_pagar)}</button></div>
  <button class="titulo corta" onclick={(e) => onabre('ver', o, origemDe(e))}>{o.titulo}</button>
  <div class="pe">
    <span class={['quando', { tarde: espera && quando.tarde }]}>{espera ? quando.t : o.situacao === 'recusado' ? (o.motivo ?? 'Sem motivo') : respondeu(o, sessao.fuso, sessao.hoje)}</span>
    {#if o.chance !== null}<Chance v={o.chance} onabre={(e) => onabre('chance', o, origemDe(e))} />{/if}
    <div class="acoes">
      {#if vivo}<button class="bt tinta" onclick={(e) => onresolve(origemDe(e))}>Registrar</button>
      {:else if espera}<button class="bt" aria-label="Registrar resposta de {o.paciente.nome}" onclick={(e) => onabre('resposta', o, origemDe(e))}>Resposta</button>
      {:else if o.situacao === 'recusado'}<button class="bt" onclick={(e) => onabre('resposta', o, origemDe(e))}>{o.chamar_em ? `Chamar em ${diaCurto(o.chamar_em)}` : 'Mudou de ideia'}</button>
      {:else}<button class="bt" onclick={(e) => onabre('ver', o, origemDe(e))}>Ver</button>{/if}
      {#if o.situacao !== 'fechado'}<button class="bt so" title="Mensagem pronta" aria-label="Mensagem pronta para {o.paciente.nome}" onclick={(e) => onabre('conversa', o, origemDe(e))}><Icone nome="conversa" /></button>{/if}
    </div>
  </div>
</div>

<style>
  .cartao {
    padding: 11px 13px 10px;
    border-radius: var(--r);
    box-shadow: var(--sombra-p);
    cursor: pointer;
    transition: border-color 140ms, box-shadow 200ms;
  }
  .cartao:hover {
    border-color: var(--linha-forte);
    box-shadow: var(--sombra);
  }
  .vivo {
    border-color: var(--ambar);
    overflow: hidden;
  }
  .diz {
    display: flex;
    align-items: flex-start;
    margin: -11px -13px 9px;
    padding: 5px 4px 6px 13px;
    background: var(--ambar-suave);
    font-size: 12.5px;
  }
  .diz p {
    flex: 1;
    padding-top: 4px;
    color: var(--tinta-2);
  }
  .diz b {
    display: block;
    color: var(--tinta);
    font-weight: 600;
  }
  .diz .bt {
    width: 28px;
    min-height: 28px;
  }
  .valor {
    border-radius: 6px;
    font-size: 14px;
    letter-spacing: -0.012em;
    line-height: 22px;
    white-space: nowrap;
  }
  .valor:hover {
    color: var(--tinta);
  }
  .titulo {
    display: block;
    max-width: 100%;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .pe {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 26px;
    margin-top: 7px;
  }
  /* As ações do cartão aberto ficam à vista: sem esta altura elas encostavam no nome do serviço. */
  .vivo .pe {
    min-height: 38px;
  }
  .quando {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .tarde {
    color: var(--atencao);
    font-weight: 550;
  }
  /* No mouse, as ações entram por cima do pé quando a mão chega; no dedo, têm a própria linha. */
  .acoes {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .acoes .bt {
    min-height: var(--alvo);
    font-size: 13px;
  }
  .acoes .so {
    width: var(--alvo);
  }
  .acoes .bt:first-child {
    flex: 1;
    white-space: nowrap;
  }
  @media (hover: hover) {
    .acoes {
      position: absolute;
      inset: -4px -3px -4px auto;
      padding-left: 34px;
      background: linear-gradient(90deg, transparent, var(--papel) 28px);
      opacity: 0;
      transform: translateX(8px);
      transition: opacity 160ms, transform 220ms var(--curva);
      pointer-events: none;
    }
    /* A chance fica à direita e se toca: as ações entram pelo outro lado. */
    .pe:has(> :global(button)) .acoes {
      inset-inline: -3px auto;
      padding: 0 24px 0 0;
      background: linear-gradient(270deg, transparent, var(--papel) 20px);
      transform: translateX(-8px);
    }
    .cartao:hover .pe .acoes.acoes,
    .cartao:focus-within .pe .acoes.acoes,
    .vivo .pe .acoes.acoes {
      opacity: 1;
      transform: none;
      pointer-events: auto;
    }
  }
  /* No cartão aberto as ações não saem da frente: o dia, que a coluna já diz, não fica espremido embaixo. */
  @media (hover: hover) {
    .vivo .pe:has(.acoes) > .quando {
      visibility: hidden;
    }
  }
  @media (hover: none) {
    .pe {
      flex-wrap: wrap;
    }
    .acoes {
      flex: 1 1 100%;
    }
    .acoes .bt {
      min-height: var(--alvo);
    }
    .acoes .so {
      width: var(--alvo);
    }
  }
</style>
