<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { ensaio, REAGE, type Alcance, type Modo } from './ia';
  import { muda } from './tipos';

  /** O que a IA alcança e como ela age. Ao lado, frases que alguém diria a ela, respondidas do jeito que está marcado agora. */
  interface Props { alcances: Alcance[]; modos: { id: Modo; nome: string; texto: string }[]; alcance: string[]; modo: Modo; dias: '30' | '90' | '365' }
  let { alcances, modos, alcance = $bindable(), modo = $bindable(), dias = $bindable() }: Props = $props();
  const nome = $props.id();
  const partes = $derived([{ t: 'Só olhar', v: alcances.filter((a) => !muda(a.id)) }, { t: 'Mudar alguma coisa', v: alcances.filter((a) => muda(a.id)) }].filter((p) => p.v.length));
  const frases = $derived(ensaio(alcance, modo));
  const levaNome = $derived(alcance.some((a) => a === 'pacientes.ler' || a === 'agenda.ler'));
</script>

<div class="fora"><div class="dupla">
  <div class="pilha">
    <fieldset><legend>O que ela alcança</legend>{#each partes as p (p.t)}<h4>{p.t}</h4>{#each p.v as a (a.id)}<label><input type="checkbox" value={a.id} bind:group={alcance} /><span>{a.texto}</span></label>{/each}{/each}</fieldset>
    <fieldset><legend>Como ela age</legend>{#each modos as m (m.id)}<label class={['modo', { vez: modo === m.id }]}><input type="radio" name={nome} value={m.id} bind:group={modo} /><span><b>{m.nome}</b><small>{m.texto}</small></span></label>{/each}</fieldset>
    <div class="campo"><span>Vale por</span><Segmento nome="Vale por" opcoes={[{ v: '30', t: '1 mês' }, { v: '90', t: '3 meses' }, { v: '365', t: '1 ano' }]} valor={dias} onmuda={(x) => (dias = x)} /></div>
  </div>
  <section aria-label="O que acontece se alguém pedir">
    <h4>Se alguém disser a ela</h4>
    <ul>{#each frases as f (f.t)}<li><p>{f.t}</p>{#key f.r}<span class={f.r}>{REAGE[f.r]}</span>{/key}</li>{/each}<li><p>O que {pal.bicho || pal.apoio !== 'Enfermagem' ? 'o profissional' : 'o médico'} escreveu na última {pal.ato}?</p><span class="nunca">Nunca, em nenhum modo</span></li></ul>
  </section>
</div>
{#if levaNome}<p class="aviso surge">O que a IA lê, com nome e telefone de {pal.dono}, passa pela empresa que faz essa IA. Confira se o contrato dela protege dado de saúde antes de ligar.</p>{/if}</div>

<style>
  .fora {
    container-type: inline-size;
  }
  .dupla {
    display: grid;
    gap: 18px;
  }
  .pilha {
    gap: 18px;
  }
  legend {
    margin-bottom: 6px;
    font-weight: 600;
  }
  h4 {
    margin: 6px 0 2px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    cursor: pointer;
  }
  input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .modo {
    align-items: flex-start;
    padding: 10px 12px;
    border: 1px solid var(--linha);
    transition: border-color 180ms, background-color 180ms;
  }
  .modo:first-of-type {
    border-radius: var(--r) var(--r) 0 0;
  }
  .modo:last-of-type {
    border-radius: 0 0 var(--r) var(--r);
  }
  .modo + .modo {
    margin-top: -1px;
  }
  .vez {
    position: relative;
    border-color: var(--cor);
    background: var(--suave);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  section {
    align-self: start;
    padding: 10px 16px 6px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  li {
    padding: 9px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li span {
    display: inline-block;
    margin-top: 2px;
    font-size: 13px;
    font-weight: 600;
    animation: chega 260ms var(--curva);
  }
  .espera,
  .faz {
    padding: 1px 7px;
    border-radius: 6px;
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .faz {
    box-shadow: inset 0 0 0 1px var(--sobre-cor);
  }
  .nao_alcanca,
  .nao_faz,
  .nunca {
    color: var(--tinta-3);
    font-weight: 500;
  }
  .aviso {
    margin-top: 16px;
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  @keyframes chega {
    from {
      opacity: 0;
      transform: translateY(5px);
    }
  }
  @container (min-width: 620px) {
    .dupla {
      grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
      gap: 28px;
    }
    section {
      position: sticky;
      top: 0;
    }
  }
  @media (pointer: coarse) {
    label {
      min-height: 44px;
    }
  }
</style>
