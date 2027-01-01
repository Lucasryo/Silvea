<script lang="ts">
  import { onMount } from 'svelte';
  import { le, recado } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { partes } from '../../nucleo/tempo';
  import type { Receita } from '../../nucleo/tipos';
  import { criaReceita } from '../../receita/cria';
  import Escreve from '../../receita/Escreve.svelte';
  import { escreve } from '../numero';
  import { faltaOuFaz } from '../tempo';
  import type { Animal } from '../tipos';
  import type { Vivo } from './vivo.svelte';

  /** A receita escrita dentro da consulta, com o peso do dia na mão para a conta da dose. */
  interface Props { paciente: string; nome: string; atendimento: string; leitura: boolean; vivo: Vivo; texto: () => Promise<string>; onmudou: () => void; onsai: () => void }
  const { paciente, nome, atendimento, leitura, vivo, texto, onmudou, onsai }: Props = $props();
  let r = $state.raw<Receita | null>(null);
  let animal = $state.raw<Animal | null>(null);
  let erro = $state('');
  let indo = $state(false);
  const pode = $derived(!leitura && sessao.pode('Prescrever'));
  const vale = $derived(vivo.receitas.filter((x) => x.situacao !== 'cancelada'));
  onMount(() => {
    le<Animal>(`/pacientes/${paciente}/animal`).then((x) => (animal = x), () => {});
    const ja = vale.find((x) => x.situacao === 'rascunho') ?? vale[0];
    if (ja) void abre(ja.id);
  });
  async function abre(id: string): Promise<void> {
    try {
      r = await le<Receita>(`/receitas/${id}`);
    } catch (e) {
      erro = recado(e);
    }
  }
  async function comeca(): Promise<void> {
    indo = true;
    erro = '';
    try {
      ({ receita: r } = await criaReceita({ paciente: { id: paciente, nome }, atendimento_id: atendimento, texto: await texto(), ja: vale.flatMap((x) => x.itens.map((i) => i.nome)) }));
      onmudou();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if r}{#key r.id}<Escreve inicial={r} {texto} folha={{ onmudou, onsai: () => { r = null; onmudou(); onsai(); }, onnova: pode ? () => { r = null; void comeca(); } : undefined }} />{/key}
{:else}
  <div class="comeca">
    {#if animal?.peso}<p class="peso"><strong>{escreve(animal.peso.kg, 2)} kg</strong><span>O peso de {nome}, medido {faltaOuFaz(partes(animal.peso.em, sessao.fuso).dia, sessao.hoje)}. A conta da dose já sai com ele.</span></p>
    {:else if animal}<p class="peso"><span>{nome} ainda não foi pesado. Sem o peso, a dose por quilo fica por sua conta.</span></p>{/if}
    {#if pode}<button class="bt tinta" disabled={indo} onclick={comeca}>Começar a receita</button><p class="miudo">Remédio que você já escreveu na consulta entra como item, para conferir.</p>
    {:else}<p class="apoio">Nenhuma receita nesta consulta.</p>{/if}
  </div>
{/if}

<style>
  .comeca {
    display: grid;
    justify-items: start;
    gap: 14px;
    padding: 12px 0;
  }
  .peso {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px 14px;
    color: var(--tinta-2);
  }
  .peso strong {
    color: var(--tinta);
    font-size: 30px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
</style>
