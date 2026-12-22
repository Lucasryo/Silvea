<script lang="ts">
  import { untrack } from 'svelte';
  import { busca, le } from '../nucleo/api';
  import { semAcento } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';

  /** Cidade, estado e o código que a nota pede, num campo só. Quem escreve a cidade nunca precisa saber o código. */
  interface Municipio { ibge: string; nome: string; uf: string }
  interface Props { v: Record<string, string>; falta?: boolean; foco?: boolean }
  const { v, falta = false, foco = false }: Props = $props();
  const escrito = (): string => [v.cidade, v.uf].filter(Boolean).join(', ');
  let texto = $state(untrack(escrito));
  let itens = $state.raw<Municipio[]>([]);
  let vez = $state(0);
  let aberto = $state(false);
  let naoAchou = $state(false);
  let t: ReturnType<typeof setTimeout> | undefined;
  const id = $props.id();
  function escolhe(m: Municipio): void {
    v.cidade = m.nome;
    v.uf = m.uf;
    v.ibge = m.ibge;
    texto = `${m.nome}, ${m.uf}`;
    aberto = naoAchou = false;
  }
  async function procura(cidade: string, uf: string, sozinho: boolean): Promise<void> {
    if (cidade.length < 2) return void (itens = []);
    try {
      const l = (await le<{ itens: Municipio[] }>(`/municipios${busca({ busca: cidade, uf })}`)).itens;
      if (v.cidade !== cidade) return;
      itens = l;
      vez = 0;
      const certo = l.filter((m) => semAcento(m.nome) === semAcento(cidade) && (!uf || m.uf === uf));
      naoAchou = !l.length;
      if (sozinho && certo.length === 1) escolhe(certo[0]!);
      else aberto = l.length > 0;
    } catch {
      // Sem a lista, o que foi escrito vale do mesmo jeito. Só o código fica para depois.
      itens = [];
    }
  }
  function digita(): void {
    const m = /^(.*?)(?:[\s,/-]+([A-Za-z]{2}))?$/.exec(texto.trim());
    const uf = m?.[2] && m[2] === m[2].toUpperCase() ? m[2] : '';
    v.cidade = uf ? m![1]!.trim() : texto.trim();
    v.uf = uf;
    v.ibge = '';
    clearTimeout(t);
    t = setTimeout(() => void procura(v.cidade!, v.uf!, false), 180);
  }
  // Veio do endereço colado numa linha: o código se acha sozinho.
  $effect(() => {
    const agora = escrito();
    untrack(() => {
      if (agora === texto || document.activeElement?.id === id) return;
      texto = agora;
      // O código antigo é da cidade antiga: some antes de procurar o novo.
      v.ibge = '';
      if (v.cidade) void procura(v.cidade, v.uf ?? '', true);
    });
  });
  function tecla(e: KeyboardEvent): void {
    if (!aberto) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') vez = (vez + (e.key === 'ArrowDown' ? 1 : -1) + itens.length) % itens.length;
    else if (e.key === 'Enter') escolhe(itens[vez]!);
    else if (e.key === 'Escape') aberto = false;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<div class="campo larga">
  <label for={id}>Cidade{#if falta && !v.ibge}<em>falta</em>{/if}</label>
  <span class="cx">
    <input {id} class="entrada" role="combobox" aria-expanded={aberto} aria-controls="{id}-l" aria-activedescendant={aberto ? `${id}-${vez}` : undefined} autocomplete="off" maxlength="90" data-foco={foco || undefined} bind:value={texto} oninput={digita} onkeydown={tecla} onblur={() => setTimeout(() => (aberto = false), 160)} />
    {#if v.ibge}<span class="ok surge"><Icone nome="certo" t={16} /></span>{/if}
  </span>
  {#if aberto}<ul id="{id}-l" role="listbox" class="surge">{#each itens.slice(0, 6) as m, i (m.ibge)}<li id="{id}-{i}" role="option" aria-selected={i === vez}><button type="button" tabindex="-1" onclick={() => escolhe(m)}>{m.nome}<small>{m.uf}</small></button></li>{/each}</ul>
  {:else}<small class="apoio">{v.ibge ? `Código ${v.ibge}, pronto para a nota.` : naoAchou ? 'Não está na lista do IBGE. Confira como se escreve.' : 'Escolha na lista e o código da nota vem junto.'}</small>{/if}
</div>

<style>
  .larga {
    grid-column: 1 / -1;
  }
  em {
    margin-left: 8px;
    color: var(--atencao);
    font-size: 12.5px;
    font-style: normal;
  }
  .cx {
    position: relative;
  }
  .ok {
    position: absolute;
    top: 14px;
    right: 14px;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--feito-suave);
    color: var(--feito);
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r);
    overflow: hidden;
  }
  li button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    min-height: var(--alvo);
    padding: 6px 14px;
  }
  li[aria-selected='true'],
  li:hover {
    background: var(--suave);
  }
  li small {
    color: var(--tinta-2);
  }
</style>
