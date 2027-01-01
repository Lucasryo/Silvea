<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { plural } from '../nucleo/texto';
  import { doCadastro, type Guia, type NoCadastro, type Tabelas } from './guia';

  /** O que a guia pede e o cadastro ainda não tem: junto, no lugar em que falta, e uma vez só. */
  interface Props { g: Guia; quantas: number; tabelas: Tabelas; onpronto: () => Promise<void> | void }
  const { g, quantas, tabelas, onpronto }: Props = $props();
  const id = $props.id();
  const campos = $derived(doCadastro(g));
  /** A TUSS é a tabela de quase todo convênio, e o CBO sai da especialidade. Quem confere é a pessoa. */
  const palpite = (c: NoCadastro): string => c.sugere ?? (c.chave === 'tabela' ? '22' : '');
  // svelte-ignore state_referenced_locally
  const v = $state<Record<string, string>>(Object.fromEntries(doCadastro(g).map((c) => [c.chave, palpite(c)])));
  let erro = $state('');
  let indo = $state(false);
  const ONDE: Record<string, () => string> = {
    registro_ans: () => `De ${g.convenio}, 6 números. Está na carteirinha e no contrato.`,
    codigo_na_operadora: () => `O código da clínica em ${g.convenio}. Está no contrato.`,
    tabela: () => 'A da TUSS é a 22. Confira no contrato.',
    codigo: () => `De ${g.servico}, neste convênio. Está na tabela do contrato.`,
  };
  const nomeDoCbo = (x: string): string | undefined => tabelas.cbo?.find(([k]) => k === x)?.[1];
  function diz(c: NoCadastro): string {
    if (c.chave !== 'cbo') return ONDE[c.chave]!();
    const n = nomeDoCbo(v.cbo ?? '');
    return n ? `${n}, ${g.profissional}.${v.cbo === c.sugere ? ' É pela especialidade da ficha. Confira.' : ''}` : `A ocupação de ${g.profissional}, 6 números.`;
  }
  const manda = $derived(Object.fromEntries(campos.flatMap((c) => (v[c.chave]?.trim() ? [[c.chave, v[c.chave]!.trim()]] : []))));
  // Só a tabela suposta não conserta nada.
  const tem = $derived(Object.keys(manda).some((k) => k !== 'tabela' || campos.length === 1));
  async function guarda(): Promise<void> {
    if (indo || !tem) return;
    indo = true;
    erro = '';
    try {
      await pede('PUT', `/guias/${g.id}/cadastro`, manda, { repete: true });
      await onpronto();
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

<form class="completa surge" onsubmit={(e) => { e.preventDefault(); void guarda(); }}>
  <p><b>{plural(campos.length, 'campo falta', 'campos faltam')} no cadastro</b><small>Preencha uma vez, e vale em todas as guias{quantas > 1 ? `, estas ${quantas} e as próximas` : ' daqui para a frente'}.</small></p>
  <div class="campos">
    {#each campos as c (c.chave)}
      {const lista = $derived(c.tabela && c.chave !== 'cbo' ? (tabelas[c.tabela] ?? []) : [])}
      <div>
        <label for="{id}{c.chave}">{c.nome}</label>
        {#if lista.length}<select id="{id}{c.chave}" class="entrada" aria-describedby="{id}{c.chave}d" bind:value={v[c.chave]}>{#each lista as [k, t] (k)}<option value={k}>{k}, {t}</option>{/each}</select>
        {:else}<input id="{id}{c.chave}" class="entrada" maxlength={c.tam} autocomplete="off" inputmode={c.chave === 'cbo' || c.chave === 'registro_ans' ? 'numeric' : undefined} list={c.chave === 'cbo' ? `${id}l` : undefined} aria-describedby="{id}{c.chave}d" bind:value={v[c.chave]} />{/if}
        <small id="{id}{c.chave}d">{diz(c)}</small>
      </div>
    {/each}
  </div>
  {#if tabelas.cbo}<datalist id="{id}l">{#each tabelas.cbo as [k, t] (k)}<option value={k}>{t}</option>{/each}</datalist>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <div class="linha"><button class="bt tinta" disabled={indo || !tem}>Guardar no cadastro</button></div>
</form>

<style>
  .completa {
    display: grid;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--papel);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .campos {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 230px), 1fr));
    gap: 12px 16px;
  }
  .campos > div {
    display: grid;
    align-content: start;
    gap: 4px;
    min-width: 0;
  }
  label {
    font-size: 13px;
    font-weight: 550;
  }
  .entrada {
    width: 100%;
  }
</style>
