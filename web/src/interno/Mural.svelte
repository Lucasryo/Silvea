<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import type { AvisoMural } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, partes, somaDias } from '../nucleo/tempo';
  import { lista, plural, primeiro } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** Avisos para todo mundo. Quem publica vê quem ainda não leu. */
  let { novo: pop = $bindable(null) }: { novo?: Origem | null } = $props();
  let v = $state.raw<AvisoMural[] | null>(null);
  let erro = $state('');
  let titulo = $state('');
  let texto = $state('');
  let ate = $state('');
  let falha = $state('');
  let indo = $state(false);
  const cuida = $derived(sessao.pode('GerenciarEquipe'));
  const busca = (): Promise<void> => le<{ itens: AvisoMural[] }>('/mural').then((r) => { v = r.itens; erro = ''; }, (e) => void (erro = recado(e)));
  onMount(() => {
    void busca();
    return vigia(['mural'], () => void busca());
  });
  async function leu(a: AvisoMural): Promise<void> {
    v = v!.map((x) => (x.id === a.id ? { ...x, lido_em: new Date(sessao.agora).toISOString(), leram: x.leram + 1 } : x));
    await pede('POST', `/mural/${a.id}/lido`).catch((e: unknown) => { avisos.ruim(recado(e)); void busca(); });
  }
  const poe = (a: { titulo: string; texto: string; ate: string | null }): Promise<unknown> => pede('POST', '/mural', { id: uuid7(), titulo: a.titulo, ...(a.texto && { texto: a.texto }), ...(a.ate && { ate: a.ate }) }, { repete: true });
  async function publica(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (titulo.trim().length < 3) return void (falha = 'Escreva o aviso em uma frase.');
    indo = true;
    falha = '';
    try {
      await poe({ titulo: titulo.trim(), texto: texto.trim(), ate: ate || null });
      fecha();
      titulo = texto = ate = '';
      avisos.mostra('No mural. Todo mundo vê na primeira tela.');
      await busca();
    } catch (x) {
      falha = recado(x);
    }
    indo = false;
  }
  async function tira(a: AvisoMural): Promise<void> {
    try {
      await pede('DELETE', `/mural/${a.id}`);
      v = v!.filter((x) => x.id !== a.id);
      avisos.mostra('Saiu do mural.', () => void poe(a).then(busca, (e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

{#if v?.length}
  <ul>
    {#each v as a, i (a.id)}
      <li class={['cartao sobe', { novo: !a.lido_em }]} style:--i={i}>
        <h2><Icone nome="alfinete" t={17} />{a.titulo}</h2>
        {#if a.texto}<p>{a.texto}</p>{/if}
        <small>{a.de.nome}, {diaFalado(partes(a.criado_em, sessao.fuso).dia, sessao.hoje)}{a.ate ? `. Até ${diaFalado(a.ate, sessao.hoje)}` : ''}</small>
        <footer>
          {#if !a.lido_em}<button class="bt" onclick={() => leu(a)}><Icone nome="certo" t={17} />Li o aviso</button>{:else}{#if a.faltam?.length}<span class="rostos" aria-hidden="true">{#each a.faltam.slice(0, 4) as p (p.id)}<Rosto nome={p.nome} t={26} />{/each}</span>{/if}<span class="apoio"><Icone nome={a.faltam?.length ? 'olho' : 'certo'} t={16} />{a.faltam ? (a.faltam.length ? `Falta ${lista(a.faltam.map((p) => primeiro(p.nome)))}` : 'Todos leram') : `${plural(a.leram, 'pessoa leu', 'pessoas leram')}`}</span>{/if}
          {#if cuida}<button class="bt solto" onclick={() => tira(a)}>Tirar</button>{/if}
        </footer>
      </li>
    {/each}
  </ul>
{:else if v}<Vazio titulo="Mural vazio" texto={cuida ? 'Um aviso aqui aparece na primeira tela de todos, e você vê quem ainda não leu.' : 'Quando a gerência avisar algo para todos, aparece aqui.'} />{/if}
{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{:else if !v}<Osso n={3} alto={90} />{/if}

{#if pop}
  <Pop titulo="Aviso para todos" tipo="gaveta" de={pop} largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <form class="pilha" onsubmit={(e) => publica(e, fecha)}>
        <label class="campo"><span>O aviso em uma frase</span><input class="entrada" maxlength="120" data-foco bind:value={titulo} placeholder="Sexta fechamos ao meio-dia" /></label>
        <label class="campo"><span>Detalhe, se precisar</span><textarea class="entrada" rows="3" maxlength="1000" bind:value={texto}></textarea></label>
        <div class="campo"><span>Fica até</span><div class="linha quebra">{#each [['', 'Eu tirar'], [sessao.hoje, 'Hoje'], [somaDias(sessao.hoje, 7), 'Uma semana'], [somaDias(sessao.hoje, 30), 'Um mês']] as [d, t] (t)}<button type="button" class="pilula" aria-pressed={ate === d} onclick={() => (ate = d!)}>{t}</button>{/each}</div>{#if ate}<small>{alta(diaFalado(ate, sessao.hoje))}</small>{/if}</div>
        {#if falha}<p class="erro" role="alert">{falha}</p>{/if}
        <button class="bt tinta todo" disabled={indo}>Pôr no mural</button>
      </form>
    {/snippet}
  </Pop>
{/if}

<style>
  ul {
    columns: 3 300px;
    column-gap: 16px;
  }
  li {
    display: grid;
    gap: 8px;
    break-inside: avoid;
    margin-bottom: 16px;
    padding: 15px 17px 9px;
  }
  li.novo {
    border-color: var(--cor);
    background: color-mix(in srgb, var(--suave) 45%, #fff);
  }
  h2 {
    display: flex;
    gap: 9px;
    font-size: 15px;
    text-wrap: balance;
  }
  h2 :global(svg) {
    flex: none;
    margin-top: 3px;
    color: var(--tinta-3);
  }
  .novo h2 :global(svg) {
    color: var(--cor);
  }
  .rostos {
    display: flex;
    margin-right: 8px;
  }
  .rostos > :global(* + *) {
    margin-left: -7px;
    box-shadow: 0 0 0 2px #fff;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: var(--alvo-g);
  }
  footer .apoio {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  footer .solto {
    margin-right: -14px;
  }
</style>
