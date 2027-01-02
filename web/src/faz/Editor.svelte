<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora } from '../nucleo/tempo';
  import type { Centavos } from '../nucleo/tipos';
  import { pal } from '../areas/palavras.svelte';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { deOpcao, partida, type Campo, type Caso, type Hora, type Periodo, type Remedio } from './caso.svelte';
  import { diaClaro } from './quando';
  import { dizPeriodo } from './periodo';

  /** Muda um campo ali mesmo. Escolha de um toque já vale; o que se digita vale no Enter ou ao sair. */
  const { caso, campo, onpronto }: { caso: Caso; campo: Campo; onpronto: (k: string) => void } = $props();
  const id = $props.id();
  // svelte-ignore state_referenced_locally
  const c = campo;
  const nome = $derived(c.pede && c.v === null ? c.pede : c.nome);
  const pronto = (v: unknown, t: string): void => void caso.muda(c.k, v, t).then(() => onpronto(c.k));
  // svelte-ignore state_referenced_locally
  let escrito = $state(c.jeito === 'remedio' ? ((c.v as Remedio | null)?.como ?? c.t) : c.jeito === 'numero' ? String(c.v ?? '') : c.t);
  let dinheiro = $state<Centavos | null>(c.jeito === 'reais' ? (c.v as Centavos | null) : null);
  let qual = $state((c.v as Remedio | null)?.id ?? '');
  const doCampo = (h: number): string => hora(h);
  const min = (t: string): number => Number(t.slice(0, 2)) * 60 + Number(t.slice(3, 5));
  // svelte-ignore state_referenced_locally
  const q = partida(c.jeito === 'quando' ? caso.p : {}, c.jeito === 'quando' ? (c.v as Hora | null) : null, sessao.hoje);
  let dia = $state(c.jeito === 'dia' ? ((c.v as string | null) ?? sessao.hoje) : q.dia);
  let hr = $state(doCampo(q.min));
  const p = c.jeito === 'periodo' ? (c.v as Periodo) : { dia: sessao.hoje, ate: sessao.hoje, de: 480, fim: 1080 };
  let per = $state({ dia: p.dia, ate: p.ate, de: doCampo(p.de), fim: doCampo(p.fim) });
  let erro = $state('');
  /** Quem ainda não tem ficha: o cadastro abre aqui, com o nome já escrito, e o pedido segue de onde estava. */
  let novo = $state('');
  const cria = sessao.pode('EditarPaciente');
  const UN: Record<string, [string, string]> = { dias: ['dia', 'dias'], minutos: ['min', 'min'], vezes: ['vez', 'vezes'] };

  function guarda(e?: Event): void {
    e?.preventDefault();
    erro = '';
    if (c.jeito === 'texto') return escrito.trim() ? pronto(escrito.trim(), escrito.trim()) : void (erro = 'Escreva em poucas palavras.');
    if (c.jeito === 'numero') {
      const n = Math.round(Number(escrito.replace(/\D/g, '')));
      if (!n || n > 9999) return void (erro = 'Escreva só o número.');
      const u = UN[c.k];
      return pronto(n, u ? `${n} ${n === 1 ? u[0] : u[1]}` : String(n));
    }
    if (c.jeito === 'reais') return dinheiro ? pronto(dinheiro, reais(dinheiro)) : void (erro = 'Escreva o valor.');
    if (c.jeito === 'dia') return pronto(dia, diaClaro(dia, sessao.hoje));
    if (c.jeito === 'quando') return pronto({ dia, min: min(hr) }, `${diaClaro(dia, sessao.hoje)} às ${hr}`);
    if (c.jeito === 'periodo') {
      const v = { dia: per.dia, ate: per.ate < per.dia ? per.dia : per.ate, de: min(per.de), fim: min(per.fim) };
      if (v.ate === v.dia && v.fim <= v.de) return void (erro = 'O fim precisa vir depois do começo.');
      return pronto(v, dizPeriodo(v));
    }
    if (c.jeito === 'remedio') {
      const o = c.opcoes?.find((x) => x.v === qual);
      const antes = c.v as Remedio | null;
      if (!o && !antes) return void (erro = 'Escolha qual deles.');
      const v: Remedio = o ? { id: o.v, nome: o.t, unidade: o.sub ?? '', ...(o.tipo && { tipo: o.tipo }), como: escrito.trim() } : { ...antes!, como: escrito.trim() };
      return pronto(v, [v.nome, v.como].filter(Boolean).join(', '));
    }
  }
  function escolhe(v: string, t: string): void {
    if (c.jeito === 'quando') {
      const h = deOpcao(v);
      return pronto(h, `${diaClaro(h.dia, sessao.hoje)} às ${hora(h.min)}`);
    }
    if (c.jeito === 'paciente') return pronto({ id: v, nome: t }, t);
    if (c.jeito === 'remedio') return void (qual = v), guarda();
    pronto(v, t);
  }
</script>

{#if novo}
  <div class="editor inteiro surge" role="group" aria-label="Ficha nova">
    <p class="pergunta">Ficha nova</p>
    {#await import('../pecas/NovoPaciente.svelte') then { default: NovoPaciente }}<NovoPaciente nome={novo} onpronto={(x) => pronto({ id: x.id, nome: x.nome_social ?? x.nome }, x.nome_social ?? x.nome)} />{/await}
    <button type="button" class="bt solto" onclick={() => (novo = '')}>Procurar de novo</button>
  </div>
{:else}
<form class="editor surge" onsubmit={guarda} aria-label={nome}>
  <p class="pergunta" id="{id}p">{nome}</p>
  {#if c.novo && cria}<button type="button" class="bt" data-primeiro onclick={() => (novo = c.novo ?? '')}>Cadastrar {c.novo}</button>{/if}
  {#if c.novo && c.opcoes?.length}<p class="miudo">{c.opcoes.length === 1 ? 'Um nome parecido' : 'Nomes parecidos'}</p>
  {:else if c.jeito === 'quando' && c.confere && c.opcoes?.length}<p class="miudo">{c.opcoes.length === 1 ? 'Esta hora está livre' : 'Estas horas estão livres'}</p>{/if}
  {#if c.opcoes?.length}
    <div class="opcoes" role="group" aria-labelledby="{id}p">
      {#each c.opcoes as o, i (o.v)}
        <button type="button" class="sobe" style:--i={Math.min(i, 8)} aria-pressed={c.jeito === 'remedio' ? qual === o.v : c.v === o.v} data-primeiro={(i === 0 && !c.novo) || undefined} onclick={() => escolhe(o.v, o.t)}><b>{o.t}</b>{#if o.sub}<small>{o.sub}</small>{/if}</button>
      {/each}
    </div>
  {/if}
  {#if c.jeito === 'paciente' && (c.novo || !c.opcoes?.length)}
    <AchaPaciente rotulo={c.novo && cria ? `Ou procurar ${pal.outra}` : pal.Um} escolhido={null} onnovo={cria ? (n) => (novo = n) : undefined} onescolhe={(x) => x && pronto({ id: x.id, nome: x.nome_social ?? x.nome }, x.nome_social ?? x.nome)} />
  {:else if c.jeito === 'texto'}
    {#if c.k === 'texto' && c.nome !== 'O que é'}<textarea class="entrada" rows="3" maxlength="1000" aria-labelledby="{id}p" data-primeiro bind:value={escrito} onkeydown={(e) => e.key === 'Enter' && !e.shiftKey && guarda(e)}></textarea>
    {:else}<input class="entrada" maxlength="300" aria-labelledby="{id}p" data-primeiro bind:value={escrito} />{/if}
  {:else if c.jeito === 'remedio'}
    <input class="entrada" maxlength="500" aria-label="Como tomar" placeholder="Como tomar: 1 comprimido de 8 em 8 horas por 5 dias" data-primeiro bind:value={escrito} />
  {:else if c.jeito === 'numero'}
    <input class="entrada curto" inputmode="numeric" maxlength="4" aria-labelledby="{id}p" data-primeiro bind:value={escrito} />
  {:else if c.jeito === 'reais'}<CampoReais rotulo="Quanto" valor={dinheiro} foco onmuda={(v) => (dinheiro = v)} />
  {:else if c.jeito === 'dia'}<input class="entrada curto" type="date" min={sessao.hoje} aria-labelledby="{id}p" data-primeiro bind:value={() => dia, (v) => v && (dia = v)} />
  {:else if c.jeito === 'quando'}
    <div class="linha quebra"><input class="entrada curto" type="date" min={sessao.hoje} aria-label="Dia" data-primeiro={!c.opcoes?.length || undefined} bind:value={() => dia, (v) => v && (dia = v)} /><input class="entrada curto" type="time" step="300" aria-label="Hora" bind:value={() => hr, (v) => v && (hr = v)} /></div>
  {:else if c.jeito === 'periodo'}
    <div class="linha quebra">
      <label><span>Dia</span><input class="entrada curto" type="date" min={sessao.hoje} data-primeiro bind:value={() => per.dia, (v) => v && (per.dia = v)} /></label>
      <label><span>Até o dia</span><input class="entrada curto" type="date" min={per.dia} bind:value={() => (per.ate < per.dia ? per.dia : per.ate), (v) => v && (per.ate = v)} /></label>
      <label><span>Das</span><input class="entrada curto" type="time" step="300" bind:value={() => per.de, (v) => v && (per.de = v)} /></label>
      <label><span>Às</span><input class="entrada curto" type="time" step="300" bind:value={() => per.fim, (v) => v && (per.fim = v)} /></label>
    </div>
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if !['escolha', 'paciente'].includes(c.jeito) && !(c.jeito === 'remedio' && c.v === null)}<button class="bt">Usar</button>{/if}
</form>
{/if}

<style>
  .inteiro {
    --fundo-pe: var(--bandeja);
    justify-items: stretch !important;
    max-width: 460px;
  }
  .editor {
    display: grid;
    justify-items: start;
    gap: 10px;
    padding: 12px;
    border-radius: var(--r);
    background: var(--bandeja);
  }
  .editor > :global(.acha),
  .editor > textarea,
  .editor > input:not(.curto) {
    width: 100%;
  }
  .pergunta {
    font-weight: 600;
  }
  .curto {
    width: auto;
    min-width: 116px;
  }
  label {
    display: grid;
    gap: 3px;
    color: var(--tinta-2);
    font-size: 12px;
  }
  .opcoes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    max-height: 190px;
    overflow: auto;
    width: 100%;
  }
  .opcoes button {
    display: grid;
    align-content: center;
    min-height: var(--alvo);
    padding: 5px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    text-align: left;
  }
  .opcoes button:hover {
    border-color: var(--tinta-3);
  }
  .opcoes button[aria-pressed='true'] {
    border-color: var(--cor-funda);
    background: var(--suave);
  }
  .opcoes b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12px;
  }
</style>
