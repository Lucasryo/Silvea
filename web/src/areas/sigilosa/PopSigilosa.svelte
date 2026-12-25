<script lang="ts">
  import { pal } from '../palavras.svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { alta, diaLongo, horaDe, partes } from '../../nucleo/tempo';
  import type { Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import type { Sigilosa } from '../tipos';

  /**
   * O registro à parte do prontuário. Quem lê e quem não lê fica escrito no alto, sempre. O texto só vem quando a
   * própria pessoa abre, mora só nesta janela e some com ela: nada vai para o resumo, para a busca nem para o papel.
   */
  const { paciente, nome, de, onfecha, onmudou }: { paciente: string; nome: string; de?: Origem | undefined; onfecha: () => void; onmudou?: () => void } = $props();
  let l = $state.raw<Sigilosa[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let v = $state<{ id: string; versao: number; texto: string; antes: string; quando: string } | null>(null);
  let sai = $state(false);
  const escreve = sessao.pode('EditarProntuario');
  async function busca(): Promise<void> {
    try {
      l = (await le<{ itens: Sigilosa[] }>(`/pacientes/${paciente}/sigilosas`)).itens;
    } catch (e) {
      erro = recado(e);
    }
  }
  void busca();
  const dia = (q: string): string => alta(diaLongo(partes(q, sessao.fuso).dia));
  async function abre(s: Sigilosa): Promise<void> {
    erro = '';
    try {
      const x = await le<Sigilosa>(`/sigilosas/${s.id}`);
      v = { id: x.id, versao: x.versao, texto: x.texto ?? '', antes: x.texto ?? '', quando: x.quando };
    } catch (e) {
      erro = recado(e);
    }
  }
  async function faz(f: () => Promise<unknown>, diz: string): Promise<void> {
    indo = true;
    erro = '';
    try {
      await f();
      avisos.mostra(diz);
      v = null;
      sai = false;
      await busca();
      onmudou?.();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const guarda = (): Promise<void> => faz(() => (v!.versao ? pede('PUT', `/sigilosas/${v!.id}`, { versao: v!.versao, texto: v!.texto.trim() }) : pede('POST', `/pacientes/${paciente}/sigilosas`, { id: v!.id, texto: v!.texto.trim() }, { repete: true })), 'Anotação guardada. Só você abre');
  const mudou = $derived(Boolean(v && v.texto.trim() !== v.antes.trim()));
</script>

<Pop titulo="Anotação sigilosa" sub={nome} {de} tipo="gaveta" largura={560} onfecha={() => { v = null; onfecha(); }}>
  {#snippet children()}
    <dl class="quem">
      <div><dt>Quem lê</dt><dd>Só quem escreveu. {sessao.eu?.usuario.nome}, no que é seu.</dd></div>
      <div><dt>Quem não lê</dt><dd>{pal.sozinho ? 'Ninguém além de você, nem a Silvea.' : 'A gerência, os colegas, a recepção e a Silvea. Eles veem que existe, de quem é e o dia.'}</dd></div>
      <div><dt>Onde não aparece</dt><dd>No prontuário, no resumo, na busca, no papel e em nada que vai para o celular.</dd></div>
    </dl>
    {#if v}
      <div class="folha sobe">
        <p class="data">{v.versao ? dia(v.quando) : 'Hoje'}</p>
        <!-- svelte-ignore a11y_autofocus -->
        <textarea aria-label="Anotação" bind:value={v.texto} autofocus rows="14" maxlength="12000" spellcheck="true" placeholder="Escreva como quiser."></textarea>
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if sai}
        <div class="linha larga aviso sobe" role="alert"><span>{mudou ? 'O que mudou aqui não foi guardado.' : 'Apagar esta anotação? Só você pode desfazer isso depois.'}</span><div class="linha"><button class="bt" onclick={() => (sai = false)}>Continuar</button><button class="bt critico" disabled={indo} onclick={() => (mudou ? ((v = null), (sai = false)) : faz(() => pede('DELETE', `/sigilosas/${v!.id}`, { versao: v!.versao }), 'Anotação apagada'))}>{mudou ? 'Sair sem guardar' : 'Apagar'}</button></div></div>
      {:else}
        <div class="linha larga pe"><div class="linha"><button class="bt" onclick={() => (mudou ? (sai = true) : (v = null))}>Voltar</button>{#if v.versao && !mudou}<button class="bt solto" onclick={() => (sai = true)}>Apagar</button>{/if}</div><button class="bt tinta" disabled={indo || !mudou || !v.texto.trim()} onclick={guarda}>Guardar</button></div>
      {/if}
    {:else}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if escreve}<button class="bt tinta" data-foco onclick={() => (v = { id: uuid7(), versao: 0, texto: '', antes: '', quando: '' })}>Escrever</button>{/if}
      {#if !l}<Osso n={2} alto={52} />{:else}
        <ul>{#each l as s, i (s.id)}<li class="sobe" style:--i={i}>{#if s.minha}<button onclick={() => abre(s)}><b>{dia(s.quando)}</b><small>Às {horaDe(s.quando, sessao.fuso)}. Sua</small></button><span class="vai">Abrir</span>{:else}<div><b>{dia(s.quando)}</b><small>De {s.de.nome}. Só {s.de.nome.split(' ').slice(0, 2).join(' ')} abre</small></div><span class="nao">Fechada</span>{/if}</li>{:else}<li><p class="apoio">Nenhuma anotação ainda.</p></li>{/each}</ul>
      {/if}
      <p class="miudo">Registro à parte do prontuário, conforme a Resolução CFP 1/2009. O texto fica cifrado.</p>
    {/if}
  {/snippet}
</Pop>

<style>
  .quem {
    margin-bottom: 16px;
    padding: 4px 16px;
    border-left: 3px solid var(--tinta);
    background: var(--bandeja);
  }
  .quem > div {
    display: grid;
    grid-template-columns: 124px minmax(0, 1fr);
    gap: 12px;
    padding: 8px 0;
  }
  .quem > div + div {
    border-top: 1px solid var(--linha);
  }
  dt {
    font-weight: 600;
  }
  dd {
    color: var(--tinta-2);
  }
  .folha {
    padding: 16px 20px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
  }
  .data {
    margin-bottom: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  textarea {
    width: 100%;
    border: 0;
    outline: 0;
    background: none;
    font-size: max(var(--campo), 15px);
    line-height: 1.6;
    resize: vertical;
  }
  .folha:focus-within {
    border-color: var(--tinta);
  }
  .pe,
  .aviso {
    margin-top: 12px;
  }
  .aviso {
    flex-wrap: wrap;
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  ul {
    margin: 12px 0;
  }
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 54px;
    border-top: 1px solid var(--linha);
  }
  li button {
    flex: 1;
    min-height: 54px;
    text-align: left;
  }
  li:hover .vai {
    text-decoration: underline;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small,
  .nao {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .vai {
    color: var(--link);
    font-weight: 600;
    font-size: 13px;
    pointer-events: none;
  }
  @media (max-width: 480px) {
    .quem > div {
      grid-template-columns: minmax(0, 1fr);
      gap: 0;
    }
  }
</style>
