<script lang="ts">
  import { ehErro, recado } from '../nucleo/api';
  import { diaCheio, horaDe, partes } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Assina from './Assina.svelte';
  import { chama, insiste } from './porta';
  import { tela } from './tela.svelte';
  import type { Assinatura, Papel } from './tipos';

  const { clinica, inicial }: { clinica: Clinica; inicial: Papel } = $props();
  // svelte-ignore state_referenced_locally
  let d = $state.raw(inicial);
  let a = $state.raw<Assinatura | null>(null);
  let indo = $state(false);
  let erro = $state('');
  const quando = (q: string): string => `${diaCheio(partes(q, clinica.fuso).dia)}, ${horaDe(q, clinica.fuso)}`;
  $effect(() => tela.agua(d.situacao === 'assinado' ? 0.3 : 0.12));
  async function assina(): Promise<void> {
    if (!a || indo) return;
    indo = true;
    erro = '';
    try {
      const r = await insiste(() => chama<Pick<Papel, 'situacao' | 'assinado_em' | 'assinado_por'>>('POST', '/documento/assinar', a), (e) => (tela.semRede = e));
      d = { ...d, ...r };
      scrollTo({ top: 0, behavior: 'smooth' });
      navigator.vibrate?.(30);
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'ja_assinado')) d = { ...d, situacao: 'assinado' };
    }
    indo = false;
  }
</script>

<div class="corpo">
  {#if d.situacao === 'assinado'}
    <div class="feito sobe sem-papel" role="status"><svg width="34" height="34" viewBox="0 0 24 24" aria-hidden="true"><path pathLength="1" d="M5 12.5l4.5 4.5L19 7.5" /></svg><div><h1>Assinado.</h1><p class="apoio">{d.assinado_por ?? 'Você'}{d.assinado_em ? `, ${quando(d.assinado_em)}` : ''}</p></div></div>
  {/if}
  <article class="sobe">
    <h1 class={{ segundo: d.situacao === 'assinado' }}>{d.titulo}</h1>
    <p class="apoio">{clinica.nome}, {diaCheio(partes(d.emitido_em, clinica.fuso).dia)}</p>
    <p class="texto">{d.texto}</p>
    {#if d.profissional}<p class="quem"><b>{d.profissional.nome}</b>{#if d.profissional.conselho}<span class="apoio">{d.profissional.conselho}</span>{/if}</p>{/if}
  </article>
  {#if d.situacao === 'aguarda_paciente'}
    <section class="sobe" style:--i={2} aria-labelledby="t-as">
      <h2 id="t-as">Concorda com o que leu?</h2>
      <p class="apoio">Se algo não ficou claro, pergunte antes de assinar.</p>
      <Assina onmuda={(x) => (a = x)} />
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!a || indo} onclick={assina}>{indo ? 'Enviando' : 'Li e assino'}</button>
      <p class="miudo">{a ? `Sua assinatura fica no registro interno da ${clinica.nome}, com a data e a hora.` : 'Escreva seu nome completo e assine para continuar.'}</p>
    </section>
  {:else}<button class="bt todo sem-papel" onclick={() => print()}><Icone nome="papel" />Imprimir ou guardar</button>{/if}
</div>

<style>
  .texto {
    margin-top: 20px;
    font-size: 1.08em;
    line-height: 1.65;
    white-space: pre-wrap;
  }
  .quem {
    margin-top: 22px;
    padding-top: 14px;
    border-top: 1px solid var(--linha-forte);
  }
  .quem b,
  .quem span {
    display: block;
  }
  article {
    padding: 22px;
    margin: 0 -8px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  h1 {
    font-size: 1.6em;
  }
  .segundo {
    font-size: 1.25em;
  }
  section {
    display: grid;
    gap: 14px;
    margin-top: 10px;
  }
  .feito {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .feito svg {
    padding: 5px;
    border-radius: 50%;
    background: var(--feito);
    fill: none;
    stroke: #fff;
    stroke-width: 2.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .feito path {
    stroke-dasharray: 1;
    animation: traca 600ms 250ms var(--curva) backwards;
  }
  @keyframes traca {
    from {
      stroke-dashoffset: 1;
    }
  }
  @media print {
    article {
      border: 0;
      padding: 0;
    }
  }
</style>
