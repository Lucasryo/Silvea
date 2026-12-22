<script lang="ts">
  import { le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Tela } from '../nucleo/telas';
  import { anos, idade } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Lista, PacienteCurto } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import { andou, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  export interface Acao { nome: string; icone: NomeIcone; faz: () => void }
  interface Props { telas: Tela[]; acoes: Acao[]; de: Origem | undefined; onfecha: () => void; onpaciente: (p: PacienteCurto) => void }
  const { telas, acoes, de, onfecha, onpaciente }: Props = $props();

  let texto = $state('');
  let pessoas = $state.raw<PacienteCurto[]>([]);
  let vez = $state(0);
  let t: ReturnType<typeof setTimeout> | undefined;
  let corta: AbortController | undefined;
  let lista = $state<HTMLElement>();

  interface Item { k: string; nome: string; sub: string; icone?: NomeIcone; faz: () => void }
  const casa = (n: string): boolean => {
    const palavras = semAcento(n).split(' ');
    return semAcento(texto).split(/\s+/).filter(Boolean).every((b) => palavras.some((p) => p.startsWith(b)));
  };
  const itens = $derived<Item[]>([
    ...pessoas.map((p) => ({ k: p.id, nome: p.nome_social ?? p.nome, sub: [anos(idade(p.nascimento, sessao.hoje)), p.telefone].filter(Boolean).join(', '), faz: () => onpaciente(p) })),
    ...acoes.filter((a) => casa(a.nome)).map((a) => ({ k: a.nome, nome: a.nome, sub: 'Ação', icone: a.icone, faz: a.faz })),
    ...telas.filter((x) => casa(x.nome)).map((x) => ({ k: x.raiz, nome: x.nome, sub: 'Tela', icone: x.icone, faz: () => rota.vai(`/${x.raiz}`) })),
  ]);

  function digita(): void {
    vez = 0;
    clearTimeout(t);
    corta?.abort();
    const b = texto.trim();
    if (b.length < 2 || !sessao.pode('VerFichaPaciente')) return void (pessoas = []);
    t = setTimeout(async () => {
      const c = (corta = new AbortController());
      try {
        pessoas = (await le<Lista<PacienteCurto>>(`/pacientes?busca=${encodeURIComponent(b)}`, { sinal: c.signal })).itens.slice(0, 6);
      } catch {
        /* sem rede a busca ainda acha telas e ações */
      }
    }, 200);
  }
  function tecla(e: KeyboardEvent, fecha: () => void): void {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      vez = (vez + (e.key === 'ArrowDown' ? 1 : -1) + itens.length) % Math.max(1, itens.length);
      lista?.children[vez]?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter' && itens[vez]) {
      e.preventDefault();
      escolhe(itens[vez]!, fecha);
    }
  }
  function escolhe(i: Item, fecha: () => void): void {
    fecha();
    setTimeout(i.faz, 150);
  }
</script>

<Pop titulo="Buscar" limpo tipo="centro" largura={560} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="topo">
      <Icone nome="busca" t={22} />
      <input
        bind:value={texto}
        oninput={digita}
        onkeydown={(e) => tecla(e, fecha)}
        placeholder="Paciente, tela ou ação"
        aria-label="Buscar paciente, tela ou ação"
        role="combobox"
        aria-expanded="true"
        aria-controls="achados"
        aria-activedescendant={itens[vez] ? `ach${vez}` : undefined}
        autocomplete="off"
        spellcheck="false"
        data-foco
      />
    </div>
    <ul id="achados" role="listbox" aria-label="Resultados" bind:this={lista}>
      {#each itens as i, n (i.k)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li class={{ vez: n === vez }} id="ach{n}" role="option" aria-selected={n === vez} onclick={() => escolhe(i, fecha)} onpointermove={(e) => andou(e) && (vez = n)}>
          {#if i.icone}<span class="ico"><Icone nome={i.icone} /></span>{:else}<Rosto nome={i.nome} />{/if}
          <b class="cresce corta">{i.nome}</b><span class="miudo">{i.sub}</span>
        </li>
      {:else}<li class="apoio" role="option" aria-selected="false">Nada com esse nome.</li>{/each}
    </ul>
  {/snippet}
</Pop>

<style>
  .topo {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 0 14px;
    border-bottom: 1px solid var(--linha);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 44px;
    border: 0;
    outline: 0;
    background: none;
    font-size: 19px;
  }
  ul {
    height: min(380px, 50dvh);
    margin: 0 -10px -10px;
    padding-top: 8px;
    overflow: auto;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 54px;
    padding: 6px 12px;
    border-radius: 12px;
    cursor: pointer;
  }
  .vez {
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  .ico {
    display: grid;
    place-items: center;
    width: 36px;
  }
</style>
