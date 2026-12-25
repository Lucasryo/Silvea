<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista } from '../nucleo/texto';
  import type { Clinica, Id } from '../nucleo/tipos';
  import Logo from '../pecas/Logo.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Trecho from '../pecas/Trecho.svelte';
  import { cpf, telefone } from '../pacientes/diz';
  import { DE_QUEM_ASSINA, nomeDoCampo, type FichaBase } from './campos';
  import { gravaComVolta } from './grava';
  import PopCampos from './PopCampos.svelte';
  import PopEspecialidades from './PopEspecialidades.svelte';

  /** O carimbo no papel de verdade. O que falta é um espaço em branco no lugar exato onde vai sair. */
  export interface Rqe { nome: string; rqe: string | null }
  interface Ficha extends FichaBase { nome: string; especialidades: Rqe[] }
  const { id }: { id: Id } = $props();
  let f = $state.raw<Ficha | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: keyof typeof DE_QUEM_ASSINA | 'rqe'; de: Origem } | null>(null);
  const clinica = $derived(sessao.clinica as Clinica);
  const rota = $derived(`/profissionais/${id}/ficha`);
  const busca = (): Promise<void> => le<Ficha>(rota).then((x) => { f = x; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const s = (k: string): string => (typeof f?.[k] === 'string' ? (f[k] as string) : '');
  const faltam = $derived(f?.faltam.documento ?? []);
  const semRqe = $derived((f?.especialidades ?? []).filter((e) => !e.rqe));
  const abre = (q: NonNullable<typeof pop>['q']) => (e: Event): void => void (pop = { q, de: origemDe(e) });
</script>

{#if f}
  <div class="papel sempre-claro">
    <span class="linha larga"><Logo t={17} /><b>{clinica.nome}</b></span>
    <i></i><i></i><i class="curta"></i>
    <div class="carimbo">
      <p class="nome">{f.nome}</p>
      <p><Trecho fraco={!s('numero')} onabre={abre('conselho')}>{s('numero') ? `${s('conselho')} ${s('numero')} ${s('uf')}` : 'Registro no conselho'}</Trecho></p>
      {#each f.especialidades as e (e.nome)}<p><Trecho onabre={abre('rqe')}>{e.nome}{e.rqe ? `, RQE ${e.rqe}` : ', falta o RQE'}</Trecho></p>{:else}<p><Trecho fraco onabre={abre('rqe')}>Especialidade e RQE</Trecho></p>{/each}
      {#if pal.receita || s('cpf')}<p><Trecho fraco={!s('cpf')} onabre={abre('cpf')}>{s('cpf') ? `CPF ${cpf(s('cpf'))}` : 'CPF, na receita de controle'}</Trecho></p>{/if}
      <p><Trecho fraco={!s('endereco')} onabre={abre('contato')}>{[s('endereco'), s('telefone') && telefone(s('telefone'))].filter(Boolean).join(', ') || 'Endereço e telefone'}</Trecho></p>
    </div>
  </div>
  <p class={['diz', { falta: faltam.length || semRqe.length }]}>{faltam.length ? `Falta ${lista(faltam.map(nomeDoCampo))} para toda folha sair completa.` : semRqe.length ? 'Sem o número do RQE, a especialidade não pode sair no papel.' : 'Tudo pronto: a folha sai completa.'}</p>
{:else if erro}<p class="erro" role="alert">{erro}</p>{/if}

{#if pop && f}
  {#if pop.q === 'rqe'}<PopEspecialidades tem={f.especialidades} de={pop.de} onfecha={() => (pop = null)} onguarda={(l) => gravaComVolta(rota, f!, { especialidades: l }, 'Especialidades guardadas.', (n) => (f = n))} />
  {:else}{const b = $derived(DE_QUEM_ASSINA[pop.q])}<PopCampos titulo={b.nome} sub="Sai no papel, junto do nome." campos={b.campos} ficha={f} {faltam} de={pop.de} onfecha={() => (pop = null)} onguarda={(m) => gravaComVolta(rota, f!, m, `${b.nome}: guardado.`, (n) => (f = n))} />{/if}
{/if}

<style>
  .papel {
    display: grid;
    gap: 11px;
    padding: 24px 22px 18px;
    border-radius: 4px;
    background: var(--papel);
    box-shadow: var(--sombra);
    font-size: 13px;
  }
  .linha {
    margin-bottom: 8px;
  }
  i {
    height: 6px;
    border-radius: 3px;
    background: var(--linha);
  }
  .curta {
    width: 60%;
  }
  .carimbo {
    display: grid;
    gap: 9px;
    margin-top: 40px;
    padding-top: 8px;
    border-top: 1px solid var(--tinta);
    text-align: center;
  }
  .nome {
    font-weight: 600;
  }
  .diz {
    margin-top: 14px;
    color: var(--feito);
    font-size: 13px;
  }
  .diz.falta {
    color: var(--atencao);
  }
</style>
