<script lang="ts">
  import { ehErro, recado } from '../nucleo/api';
  import { telefone, TELEFONE_PEDE, telefoneCerto } from '../pacientes/diz';
  import type { Snippet } from 'svelte';
  import type { Capa } from '../pecas/capas/capas';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Def, FichaBase } from './campos';
  import Cidade from './Cidade.svelte';
  import { leEndereco } from './endereco';

  /**
   * Uma pergunta da ficha, do tamanho de uma conversa de balcão. Nunca o formulário inteiro.
   * Endereço se escreve ou se cola numa linha só, e cada parte vai para o lugar à vista da pessoa.
   */
  interface Props {
    titulo: string;
    sub?: string;
    capa?: Capa;
    campos: Def[];
    ficha: FichaBase;
    /** Os que alguém está esperando: vêm marcados. */
    faltam?: string[];
    sugere?: Record<string, string[]>;
    /** O campo que a pessoa tocou: é nele que o cursor cai. */
    foca?: string | undefined;
    de: Origem;
    /** O que mais se pergunta conforme o que a pessoa mudou. */
    junto?: Snippet<[Record<string, string | null>]>;
    onguarda: (mudou: Record<string, string | null>) => Promise<void>;
    onfecha: () => void;
  }
  const { titulo, sub = '', capa = 'ficha', campos, ficha, faltam = [], sugere = {}, foca, de, junto, onguarda, onfecha }: Props = $props();
  const texto = (c: Def): string => {
    const v = ficha[c.id];
    return typeof v === 'string' ? (c.arruma ? c.arruma(v) : v) : '';
  };
  // svelte-ignore state_referenced_locally
  let v = $state<Record<string, string>>(Object.fromEntries(campos.map((c) => [c.id, texto(c)])));
  let linha = $state('');
  let veio = $state<string[]>([]);
  let erro = $state('');
  /** O que está errado, no campo certo. Some quando a pessoa mexe nele. */
  let ruins = $state<Record<string, string>>({});
  let indo = $state(false);
  const deLugar = $derived(campos.some((c) => c.id === 'rua'));
  const novo = $derived(deLugar && campos.every((c) => !ficha[c.id]));
  // svelte-ignore state_referenced_locally
  const foco = foca && campos.some((c) => c.id === foca) ? foca : novo ? 'linha' : (campos.find((c) => faltam.includes(c.id) && !ficha[c.id]) ?? campos.find((c) => !ficha[c.id]) ?? campos[0]!).id;
  function espalha(): void {
    const e = leEndereco(linha);
    veio = [];
    for (const c of campos) {
      const x = e[c.id as keyof typeof e];
      if (x === undefined) continue;
      v[c.id] = c.arruma ? c.arruma(x) : x;
      veio.push(c.id);
    }
  }
  const mudou = $derived(Object.fromEntries(campos.filter((c) => v[c.id]!.trim() !== texto(c)).map((c) => [c.id, v[c.id]!.trim() || null])));
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (!Object.keys(mudou).length) return fecha();
    ruins = Object.fromEntries(campos.filter((c) => c.arruma === telefone && mudou[c.id] && !telefoneCerto(mudou[c.id]!)).map((c) => [c.id, TELEFONE_PEDE]));
    const primeiro = Object.keys(ruins)[0];
    if (primeiro) return void document.getElementById(`c-${primeiro}`)?.focus();
    indo = true;
    erro = '';
    try {
      await onguarda(mudou);
      fecha();
    } catch (x) {
      erro = ehErro(x, 'versao_antiga') ? 'Outra pessoa mudou isto agora. Feche, confira e tente de novo.' : recado(x);
    }
    indo = false;
  }
</script>

<Pop {capa} {titulo} {sub} {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form onsubmit={(e) => manda(e, fecha)}>
      {#if deLugar}
        <label class="campo larga"><span>Escreva ou cole numa linha</span><input class="entrada" autocomplete="off" placeholder="Rua, número, bairro, cidade e estado" data-foco={foco === 'linha' || undefined} bind:value={linha} oninput={espalha} /></label>
      {/if}
      {#each campos as c (c.id)}
        {#if c.id === 'cidade'}<Cidade {v} falta={['cidade', 'uf', 'ibge'].some((x) => faltam.includes(x))} foco={['cidade', 'uf', 'ibge'].includes(foco)} />
        {:else if c.id !== 'uf' && c.id !== 'ibge' || !deLugar}
        <div class={['campo', { larga: c.largo, veio: veio.includes(c.id), curto: c.id === 'uf' || c.id === 'numero' }]}>
          <label for="c-{c.id}">{c.nome}{#if faltam.includes(c.id) && !v[c.id]}<em>falta</em>{/if}</label>
          {#if c.tipo === 'opcao'}
            <div class="linha quebra" role="radiogroup" aria-label={c.nome} id="c-{c.id}">
              {#each c.opcoes! as o (o.v)}<button type="button" class="pilula" role="radio" aria-checked={v[c.id] === o.v} onclick={() => (v[c.id] = v[c.id] === o.v ? '' : o.v)}>{o.t}</button>{/each}
            </div>
          {:else if c.tipo === 'longo'}<textarea id="c-{c.id}" class="entrada" rows="4" maxlength={c.maximo} data-foco={foco === c.id || undefined} bind:value={v[c.id]}></textarea>
          {:else}
            <input id="c-{c.id}" class="entrada" type={c.tipo ?? 'text'} maxlength={c.maximo} autocomplete="off" data-foco={foco === c.id || undefined} bind:value={v[c.id]} aria-invalid={ruins[c.id] ? 'true' : undefined} aria-describedby={ruins[c.id] ? `e-${c.id}` : undefined} oninput={() => { if (c.arruma) v[c.id] = c.arruma(v[c.id]!); delete ruins[c.id]; }} />
            {#if ruins[c.id]}<small id="e-{c.id}" class="erro" role="alert">{ruins[c.id]}</small>{/if}
          {/if}
          {#if sugere[c.id] && !v[c.id]}<div class="linha quebra ideias">{#each sugere[c.id]! as s (s)}<button type="button" class="pilula" onclick={() => (v[c.id] = s)}>{s}</button>{/each}</div>{/if}
          {#if c.dica}<small class="apoio">{c.dica}</small>{/if}
        </div>
        {/if}
      {/each}
      {@render junto?.(mudou)}
      {#if erro}<p class="erro larga" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo larga" disabled={indo}>{#if indo}<span class="girando"></span>{/if}Guardar</button>
    </form>
  {/snippet}
</Pop>

<style>
  form {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px 12px;
  }
  .campo {
    align-content: start;
    min-width: 0;
  }
  .larga {
    grid-column: 1 / -1;
  }
  em {
    margin-left: 8px;
    color: var(--atencao);
    font-size: 12.5px;
    font-style: normal;
  }
  textarea {
    resize: vertical;
  }
  .veio .entrada {
    animation: chegou 900ms var(--curva);
  }
  @keyframes chegou {
    from {
      background: var(--suave);
      border-color: var(--cor);
    }
  }
  .ideias {
    gap: 6px;
  }
</style>
