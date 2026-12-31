<script lang="ts">
  import { le, recado } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../../nucleo/tempo';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import { fichasDaClinica } from '../ficha/lista';
  import Curva from '../ficha/Curva.svelte';
  import type { Ficha as Consulta } from '../../atendimento/ficha.svelte';
  import type Bicho3D from '../animal/corpo/Bicho3D.svelte';
  import { pal } from '../palavras.svelte';
  import type { Ficha, Linha } from '../tipos';
  import { fichasDela } from './regra';
  import type { Vivo } from './vivo.svelte';

  /** No lugar do corpo humano: quem é o animal, e as medidas que esta área acompanha, no tempo. Na odonto, o que a boca pede e o plano. */
  interface Props { f: Consulta; vivo: Vivo; onboca: () => void; nome: string; vez: number; corpo?: Bicho3D | undefined }
  let { f, vivo, onboca, nome, vez, corpo = $bindable() }: Props = $props();
  const daBoca = $derived(vivo.partes.some((x) => x.id === 'boca'));
  const paciente = $derived(f.dados.paciente.id);
  let l = $state.raw<{ f: Ficha; linhas: Linha[] }[] | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ f: string; de: Origem } | null>(null);
  let escalas = $state(0);
  /** O escore só muda a ficha de exame, e o corpo já tem o que acabou de guardar: relê a frase do Exame e as linhas daqui. */
  function mudouEscala(): void {
    vivo.le('exame');
    escalas++;
  }
  $effect(() => {
    void vez;
    void escalas;
    if (daBoca) return;
    fichasDaClinica()
      .then((fs) => Promise.all(fichasDela(vivo.partes, fs).map(async (f) => ({ f, linhas: (await le<{ linhas: Linha[] }>(`/pacientes/${paciente}/avaliacoes/linhas?ficha=${f.id}`)).linhas.filter((x) => x.pontos.length) }))))
      .then((r) => { l = r; erro = ''; }, (e: unknown) => (erro = recado(e)));
  });
  const casasDe = (f: Ficha, chave: string): number => { const i = chave.split('.')[0]; return f.contas.find((c) => c.id === i)?.casas ?? f.partes.flatMap((p) => p.campos).find((c) => c.id === i)?.casas ?? 1; };
  const com = $derived((l ?? []).filter((x) => x.linhas.length));
</script>

{#if daBoca && vivo.boca}{const boca = $derived(vivo.boca)}{#await import('./BocaAoLado.svelte') then { default: BocaAoLado }}<BocaAoLado {boca} onvai={onboca} />{/await}{/if}
{#if pal.bicho}{#await import('../animal/corpo/NaConsulta.svelte') then { default: NaConsulta }}<div class="bicho"><NaConsulta {paciente} atendimento={f.dados.id} marcas={f.marcas} leitura={!f.minha} {vez} onmarcas={(m) => f.marca(m)} onmediu={mudouEscala} bind:corpo /></div>{/await}{#await import('../animal/Cartao.svelte') then { default: Cartao }}<Cartao {paciente} {nome} curva={com[0]?.linhas.find((x) => /peso/i.test(x.id)) ?? null} />{/await}{/if}
{#each com as x (x.f.id)}
  <section class="sobe">
    <header class="linha larga"><h2>{x.f.nome}</h2><button class="bt solto" onclick={(e) => (pop = { f: x.f.id, de: origemDe(e) })}>Ver tudo</button></header>
    {#each x.linhas.filter((s) => !pal.bicho || !/peso/i.test(s.id)).slice(0, 4) as s (s.id)}<Curva {s} casas={casasDe(x.f, s.id)} />{/each}
    <p class="miudo">Desde {diaCheio(partes(x.linhas[0]!.pontos[0]!.em, sessao.fuso).dia)}.</p>
  </section>
{:else}
  {#if l && !pal.bicho}<h2>No tempo</h2><p class="apoio">As medidas de {nome.split(' ')[0]} aparecem aqui como linhas, a partir da primeira ficha preenchida.</p>{/if}
{/each}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if pop}{const de = $derived(pop.de)}{const f = $derived(pop.f)}{#await import('../ficha/PopFicha.svelte') then { default: P }}<P {paciente} {nome} ficha={f} leitura {de} onfecha={() => (pop = null)} />{/await}{/if}

<style>
  .bicho {
    margin-bottom: 18px;
  }
  section + section {
    margin-top: 14px;
    padding-top: 6px;
    border-top: 1px solid var(--linha);
  }
  header .bt {
    margin-right: -10px;
    color: var(--link);
  }
  h2 {
    font-size: 15px;
  }
  .miudo {
    margin-top: 6px;
  }
</style>
