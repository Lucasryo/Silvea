<script lang="ts">
  import type { AreaId } from '../areas/tipos';
  import { pal } from '../areas/palavras.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, horaDe, partes } from '../nucleo/tempo';
  import type { Clinica, Documento } from '../nucleo/tipos';
  import Logo from '../pecas/Logo.svelte';
  import { chave, exemplo, fixo, naHora, pedacos } from './texto';

  /**
   * A folha é o formulário: o que falta é uma lacuna no próprio texto, e quem escreve já vê como sai no papel.
   * O que o sistema preenche aparece na cor da clínica até emitir.
   */
  interface Props {
    d: Documento;
    clinica: Clinica;
    base: string;
    titulo: string;
    campos?: Record<string, string>;
    sozinhos?: Record<string, string>;
    onresponde?: ((campo: string, v: string) => void) | undefined;
    papel?: boolean;
    area?: AreaId | undefined;
  }
  const { d, clinica, base, titulo, campos = {}, sozinhos = {}, onresponde, papel = false, area = sessao.areas[0] }: Props = $props();
  const rascunho = $derived(d.situacao === 'rascunho');
  const dia = $derived(d.emitido_em ? partes(d.emitido_em, sessao.fuso).dia : sessao.hoje);
  /** Animal não assina: embaixo da linha vai o nome do tutor, quando se sabe. */
  const assinante = $derived(d.paciente_assinatura?.nome ?? (pal.dono === pal.um ? (d.paciente.nome_social ?? d.paciente.nome) : sozinhos['nome do tutor']));
  const valor = (c: string): string => campos[chave(c)] ?? sozinhos[chave(c)] ?? '';
</script>

<article class={['folha sempre-claro', { papel, cancelada: d.situacao === 'cancelado' }]} aria-label="Folha do documento">
  <header><Logo t={papel ? 24 : 18} /><b>{clinica.nome}</b><span>{diaCheio(dia)}</span></header>
  <h2>{titulo}</h2>
  {#if rascunho}
    <p class="texto">
      {#each pedacos(base) as p, i (i)}{#if 't' in p}{p.t}{:else if !onresponde || (fixo(p.campo) && (!naHora(p.campo) || sozinhos[chave(p.campo)]))}{#key valor(p.campo)}<span class={valor(p.campo) ? 'auto' : 'falta'}>{valor(p.campo) || p.campo}</span>{/key}{:else}{const v = $derived(valor(p.campo))}<span class={['lacuna', { cheia: v }]} data-mao={v ? '' : undefined}><i aria-hidden="true">{v || exemplo(p.campo, area)}&#8203;</i><textarea data-mao-falta={v ? undefined : ''} id="campo-{chave(p.campo)}" rows="1" aria-label={p.campo} placeholder={exemplo(p.campo, area)} maxlength="2000" value={v} oninput={(e) => onresponde(p.campo, e.currentTarget.value)}></textarea></span>{/if}{/each}
    </p>
  {:else}<p class="texto">{d.texto}</p>{/if}
  <footer>
    {#if d.assina !== 'paciente'}
      <div class="ass"><b>{d.assina === 'recepcao' ? d.por : (d.profissional?.nome ?? d.por)}</b><span>{d.assina === 'recepcao' ? clinica.nome : (d.profissional?.conselho ?? '')}</span></div>
    {/if}
    {#if d.assina === 'paciente' || d.assina === 'os_dois'}
      <div class="ass">
        {#if d.paciente_assinatura?.traco}<svg viewBox="0 0 320 120" aria-label="Assinatura de {d.paciente_assinatura.nome}" role="img"><path d={d.paciente_assinatura.traco} /></svg>{/if}
        {#if assinante}<b>{assinante}</b>{/if}<span>{d.paciente_assinou_em ? `${pal.Dono}, em ${diaCheio(partes(d.paciente_assinou_em, sessao.fuso).dia)} às ${horaDe(d.paciente_assinou_em, sessao.fuso)}` : pal.Dono}</span>
      </div>
    {/if}
  </footer>
  {#if d.resumo_hash}<p class="resumo">Registro interno {d.resumo_hash.slice(0, 16)}</p>{/if}
  {#if d.situacao === 'cancelado'}<strong class="carimbo">Cancelado</strong>{/if}
</article>

<style>
  .folha {
    position: relative;
    display: flex;
    flex-direction: column;
    width: 100%;
    max-width: 640px;
    min-height: min(860px, 141cqw);
    margin: 0 auto;
    padding: clamp(24px, 7cqw, 56px);
    border: 1px solid var(--linha-forte);
    border-radius: 6px;
    background: var(--papel);
    box-shadow: var(--sombra);
    font-size: 14px;
    line-height: 1.75;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-bottom: 16px;
    border-bottom: 2px solid var(--cor);
  }
  header b {
    flex: 1;
    font-size: 16px;
    color: var(--link);
    letter-spacing: -0.02em;
  }
  h2 {
    margin: 34px 0 18px;
    font-size: 18px;
  }
  .texto {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .auto {
    border-radius: 4px;
    color: var(--link);
    font-weight: 500;
    animation: chega 900ms var(--curva);
  }
  /* O que o sistema preencheu chega com um brilho que assenta: dá para ver o que mudou. */
  @keyframes chega {
    from {
      background: var(--suave);
      box-shadow: 0 0 0 4px var(--suave);
    }
  }
  .falta {
    padding: 1px 6px;
    border-radius: 6px;
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  /* O texto invisível dá o tamanho, e o campo cobre exatamente esse espaço. */
  .lacuna {
    display: inline-grid;
    max-width: 100%;
    vertical-align: top;
    border-radius: 6px;
    background: var(--atencao-suave);
    box-shadow: inset 0 -2px 0 color-mix(in srgb, var(--atencao) 55%, var(--papel));
    transition: background-color 220ms, box-shadow 220ms;
  }
  .lacuna.cheia {
    background: var(--nevoa);
    box-shadow: inset 0 -1px 0 var(--linha-forte);
  }
  .lacuna:focus-within {
    background: var(--papel);
    box-shadow: 0 0 0 2px var(--cor);
  }
  .lacuna i,
  .lacuna textarea {
    grid-area: 1 / 1;
    min-width: 44px;
    padding: 0 8px;
    font: inherit;
    font-size: max(var(--campo), 1em);
    line-height: inherit;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .lacuna i {
    visibility: hidden;
  }
  .lacuna textarea {
    width: 0;
    min-width: 100%;
    height: 100%;
    border: 0;
    outline: 0;
    background: none;
    resize: none;
    overflow: hidden;
  }
  textarea::placeholder {
    color: var(--atencao);
    opacity: 1;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: center;
    gap: 40px;
    margin-top: auto;
    padding-top: 80px;
  }
  .ass {
    flex: 1 1 200px;
    max-width: 280px;
    border-top: 1px solid var(--tinta);
    padding-top: 6px;
    text-align: center;
    font-size: 13px;
    line-height: 1.4;
    position: relative;
  }
  .ass b,
  .ass span {
    display: block;
  }
  .ass svg {
    position: absolute;
    left: 50%;
    bottom: 100%;
    height: 72px;
    transform: translateX(-50%);
  }
  .ass path {
    fill: none;
    stroke: var(--tinta);
    stroke-width: 2.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .resumo {
    margin-top: 22px;
    font-size: 11px;
    color: var(--tinta-3);
    text-align: center;
  }
  .cancelada .texto {
    color: var(--tinta-3);
    text-decoration: line-through;
  }
  .carimbo {
    position: absolute;
    left: 50%;
    top: 46%;
    padding: 6px 22px;
    border: 3px solid var(--critico);
    border-radius: var(--r);
    color: var(--critico);
    font-size: 23px;
    transform: translate(-50%, -50%) rotate(-14deg);
  }
  .papel {
    max-width: none;
    min-height: 262mm;
    padding: 0;
    border: 0;
    box-shadow: none;
    font-size: 12pt;
  }
</style>
