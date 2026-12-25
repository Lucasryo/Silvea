<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import type { Centavos, Id } from '../nucleo/tipos';
  import type { Origem as Ponto } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { espera, mostraFone, nomePasso } from './regra';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Contato, Nome, Origem } from './tipos';

  /** Contato novo, ou os dados de um que já existe. Avisa na hora se o telefone já é de alguém. */
  interface Props { c: Contato | null; de: Ponto; onfecha: () => void; onpronto: (c: Contato, novo: boolean) => void; onabre: (id: Id) => void }
  const { c, de, onfecha, onpronto, onabre }: Props = $props();
  // svelte-ignore state_referenced_locally
  const ini = c;
  const id = ini?.id ?? uuid7();
  let nome = $state(ini?.nome ?? '');
  let telefone = $state(ini?.telefone ? mostraFone(ini.telefone) : '');
  let interesse = $state(ini?.interesse ?? '');
  let valor = $state<Centavos | null>(ini?.valor ?? null);
  let origem = $state<string | null>(ini?.origem?.id ?? null);
  let origens = $state.raw<Origem[]>([]);
  let outra = $state<string | null>(null);
  let iguais = $state.raw<{ contatos: Contato[]; pacientes: Nome[] }>({ contatos: [], pacientes: [] });
  let erro = $state('');
  let indo = $state(false);
  let t: ReturnType<typeof setTimeout> | undefined;
  onMount(() => {
    void le<{ itens: Origem[] }>('/origens').then((r) => (origens = r.itens.filter((o) => o.ativa || o.id === origem)), () => {});
    return () => clearTimeout(t);
  });
  function confereFone(): void {
    clearTimeout(t);
    const n = telefone.replace(/\D/g, '');
    if (n.length < 10) return void (iguais = { contatos: [], pacientes: [] });
    t = setTimeout(() => void le<typeof iguais>(`/contatos/parecidos?telefone=${n}`).then((r) => (iguais = { ...r, contatos: r.contatos.filter((x) => x.id !== id) }), () => {}), 300);
  }
  const vale = $derived(nome.trim().length > 1 && !indo);
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      let da = origem;
      if (outra?.trim()) {
        da = uuid7();
        await pede('PUT', `/origens/${da}`, { nome: outra.trim() });
      }
      const corpo = { id, versao: ini?.versao, nome: nome.trim(), telefone: telefone || null, email: ini?.email ?? null, origem_id: da, indicado_por: ini?.indicado_por?.id ?? null, interesse: interesse.trim() || null, valor, chamar_em: ini?.chamar_em ?? null, responsavel: ini?.responsavel?.id ?? null };
      const r = await (ini ? pede<Contato>('PUT', `/contatos/${id}`, corpo) : pede<Contato>('POST', '/contatos', corpo, { repete: true }));
      fecha();
      onpronto(r, !ini);
    } catch (x) {
      erro = recado(x);
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="ficha" titulo={ini ? 'Dados do contato' : 'Quem está falando?'} sub={ini ? '' : 'O nome já basta para começar.'} tipo="centro" largura={460} {de} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => manda(e, fecha)}>
      <label class="campo"><span>Nome</span><input class="entrada" data-foco maxlength="160" autocomplete="off" bind:value={nome} /></label>
      <label class="campo"><span>Telefone</span><input class="entrada" type="tel" inputmode="tel" maxlength="20" autocomplete="off" placeholder="(11) 90000-0000" bind:value={telefone} oninput={confereFone} /></label>
      {#each iguais.contatos as x (x.id)}
        <button type="button" class="igual sobe" onclick={() => { fecha(); setTimeout(() => onabre(x.id), 160); }}><span class="cresce"><b>{x.nome}</b> já falou com este telefone há {espera(x.criado_em, sessao.agora)}. {nomePasso(x.passo)}.</span></button>
      {/each}
      {#each iguais.pacientes as p (p.id)}<p class="igual sobe"><span><b>{p.nome}</b> já {pal.bicho ? 'tem ficha' : 'é paciente'} com este telefone.</span></p>{/each}
      <label class="campo"><span>O que procura</span><input class="entrada" maxlength="200" placeholder={pal.bicho ? 'Consulta, vacina do ano' : `${pal.Ato}, avaliação`} bind:value={interesse} /></label>
      <CampoReais rotulo="Quanto vale, se fechar" {valor} onmuda={(v) => (valor = v)} />
      {#if outra === null}<Chips nome="Como chegou até aqui" opcoes={[...origens.map((o) => ({ v: o.id, t: o.nome })), { v: 'outra', t: 'Outra' }]} valor={origem} onmuda={(v) => (v === 'outra' ? (outra = '') : (origem = v === origem ? null : v))} />
      {:else}<label class="campo sobe"><span>Como chegou até aqui</span><input class="entrada" maxlength="60" placeholder="Nome da origem" bind:value={outra} /></label><button type="button" class="bt solto" onclick={() => (outra = null)}>Voltar para a lista</button>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>{ini ? 'Guardar' : 'Começar a conversa'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  .igual {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: var(--alvo-g);
    padding: 8px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13px;
  }
  b {
    font-weight: 600;
  }
</style>
