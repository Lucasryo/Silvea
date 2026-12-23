<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import type { Id, Receita } from '../../nucleo/tipos';
  import type { Vivo } from '../atendimento/vivo.svelte';
  import Cuidado from './Cuidado.svelte';

  /** A prescrição escrita dentro da sessão, ao lado do que se conversou. */
  interface Props { paciente: Id; nome: string; atendimento: Id; leitura: boolean; vivo: Vivo; onmudou: () => void; onsai: () => void }
  const { paciente, nome, atendimento, leitura, vivo, onmudou, onsai }: Props = $props();
  let r = $state.raw<Receita | null>(null);
  let erro = $state('');
  let indo = $state(false);
  const pode = $derived(!leitura && sessao.pode('Prescrever'));
  async function faz(q: Promise<Receita>): Promise<void> {
    indo = true;
    erro = '';
    try {
      r = await q;
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const comeca = (): Promise<void> => faz(pede<Receita>('POST', '/receitas', { id: uuid7(), paciente_id: paciente, atendimento_id: atendimento, itens: [] }, { repete: true })).then(onmudou);
  onMount(() => {
    const l = vivo.receitas.filter((x) => x.situacao !== 'cancelada'), ja = l.find((x) => x.situacao === 'rascunho') ?? l[0];
    if (ja) void faz(le<Receita>(`/receitas/${ja.id}`));
  });
</script>

{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if r}{#key r.id}<Cuidado inicial={r} {onmudou} onsai={() => { r = null; onsai(); }} onnova={pode ? () => { r = null; void comeca(); } : undefined} />{/key}
{:else if pode}<div class="comeca"><p class="apoio">O que {nome.split(' ')[0]} leva desta sessão: uma prática, uma orientação, um encaminhamento. Sai numa folha assinada por você.</p><button class="bt tinta" disabled={indo} onclick={comeca}>Começar a prescrição</button></div>
{:else if !indo}<p class="apoio">Nenhuma prescrição nesta sessão.</p>{/if}

<style>
  .comeca {
    display: grid;
    justify-items: start;
    gap: 14px;
    max-width: 460px;
  }
</style>
