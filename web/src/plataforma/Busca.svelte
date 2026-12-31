<script lang="ts">
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { busca as comBusca, le } from '../nucleo/api';
  import { semAcento } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { tituloDe } from './explica';
  import { ACOES, TELAS } from './menu';
  import { posso } from './posso.svelte';
  import { lugar, type Erro } from './console';

  /** Um campo para o painel inteiro: o que fazer, tela, clínica, recurso, erro, e o código que a pessoa leu na tela dela. */
  interface Item { g: string; t: string; s: string; h: string }
  const { casas, de, onfecha }: { casas: ClinicaDaPlataforma[]; de?: Origem | undefined; onfecha: () => void } = $props();
  let q = $state('');
  let em = $state(0);
  let recursos = $state.raw<{ id: string; nome: string }[]>([]);
  let erros = $state.raw<Erro[]>([]);
  void le<{ itens: typeof recursos }>('/plataforma/recursos').then((r) => (recursos = r.itens), () => {});
  $effect(() => {
    const t = q.trim();
    if (t.length < 3) return void (erros = []);
    const x = setTimeout(() => void le<{ itens: Erro[] }>(`/plataforma/erros${comBusca({ estado: 'todos', busca: t })}`).then((r) => t === q.trim() && (erros = r.itens.slice(0, 5)), () => {}), 220);
    return () => clearTimeout(x);
  });
  const codigo = $derived(/^\s*([0-9a-f]{4})-?([0-9a-f]{4})\s*$/i.exec(q));
  const itens = $derived.by((): Item[] => {
    const t = semAcento(q.trim());
    // Do começo de uma palavra, e não do meio dela: "ipe" é a Ipê, não a Equipe.
    const casa = (s: string): boolean => ` ${semAcento(s)}`.includes(` ${t}`);
    const telas = TELAS.filter((x) => !x.so || posso(x.so));
    const acoes = ACOES.filter((a) => posso(...a.de));
    if (!t) return [...acoes.slice(0, 4).map((a) => ({ g: 'Fazer', t: a.t, s: '', h: a.h })), ...telas.map((x) => ({ g: 'Telas', t: x.t, s: '', h: `#${x.v}` }))];
    return [
      ...(codigo ? [{ g: 'Pedido', t: `Código ${codigo[1]}-${codigo[2]}`.toUpperCase().replace('CÓDIGO', 'Código'), s: 'Achar o que aconteceu com a pessoa', h: lugar('registros', { busca: `${codigo[1]}-${codigo[2]}`, periodo: '30d' }) }] : []),
      ...casas.filter((c) => casa(c.nome)).slice(0, 6).map((c) => ({ g: 'Clínicas', t: c.nome, s: c.plano.nome, h: `#clinicas/${c.id}` })),
      ...acoes.filter((a) => casa(`${a.t} ${a.p}`)).map((a) => ({ g: 'Fazer', t: a.t, s: '', h: a.h })),
      ...telas.filter((x) => casa(`${x.t} ${x.p ?? ''}`)).map((x) => ({ g: 'Telas', t: x.t, s: '', h: `#${x.v}` })),
      ...recursos.filter((r) => casa(r.nome)).slice(0, 5).map((r) => ({ g: 'Recursos', t: r.nome, s: '', h: `#recursos/${r.id}` })),
      ...erros.map((e) => ({ g: 'Erros', t: tituloDe(e), s: e.titulo, h: `#erros/${e.id}` })),
      { g: 'Registros', t: `Procurar "${q.trim()}" nos registros`, s: '', h: lugar('registros', { busca: q.trim(), periodo: '7d' }) },
      { g: 'Registros', t: `Procurar "${q.trim()}" na auditoria`, s: '', h: lugar('auditoria', { busca: q.trim() }) },
    ];
  });
  $effect(() => {
    void itens;
    em = 0;
  });
  function tecla(e: KeyboardEvent, fecha: () => void): void {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      em = (em + (e.key === 'ArrowDown' ? 1 : -1) + itens.length) % itens.length;
      document.getElementById(`achado-${em}`)?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter' && itens[em]) {
      e.preventDefault();
      location.hash = itens[em]!.h;
      fecha();
    }
  }
</script>

<Pop titulo="Procurar ou fazer" {de} tipo="centro" largura={560} {onfecha}>{#snippet children(fecha)}
  <input class="entrada" type="search" role="combobox" aria-expanded="true" aria-controls="achados" aria-activedescendant="achado-{em}" aria-label="Procurar ou fazer" placeholder="Clínica, erro, recurso ou o código que a pessoa leu" data-foco autocomplete="off" bind:value={q} onkeydown={(e) => tecla(e, fecha)} />
  <ul id="achados" role="listbox" aria-label="O que achou">{#each itens as x, i (x.h + x.t)}{#if x.g !== itens[i - 1]?.g}<li class="grupo" role="presentation">{x.g}</li>{/if}<li role="option" id="achado-{i}" aria-selected={i === em}><a href={x.h} tabindex="-1" onclick={fecha} onpointermove={() => (em = i)}><span class="corta">{x.t}</span>{#if x.s}<small class="corta">{x.s}</small>{/if}</a></li>{/each}</ul>
{/snippet}</Pop>

<style>
  .entrada::-webkit-search-cancel-button {
    display: none;
  }
  ul {
    max-height: min(52vh, 420px);
    margin: 8px -8px 0;
    overflow-y: auto;
  }
  .grupo {
    padding: 10px 10px 4px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  a {
    display: flex;
    align-items: baseline;
    gap: 12px;
    min-height: var(--alvo);
    padding: 7px 10px;
    border-radius: var(--r);
  }
  [aria-selected='true'] a {
    background: var(--suave);
  }
  small {
    margin-left: auto;
    max-width: 50%;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
