<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { anos, diaCheio, diaFalado, horaDe, idade, partes } from '../nucleo/tempo';
  import type { Atendimento, PacienteCurto } from '../nucleo/tipos';
  import { fichas } from '../pecas/fichas.svelte';
  import Icone from '../pecas/Icone.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** O que dá para fazer com um paciente achado na busca. */
  const { p, onfecha }: { p: PacienteCurto; onfecha: () => void } = $props();
  const nome = $derived(p.nome_social ?? p.nome);
  const f = $derived(fichas.de(p.id));
  let erro = $state('');
  // svelte-ignore state_referenced_locally
  fichas.busca(p.id);
  const vencido = $derived(Boolean(p.convenio_validade && p.convenio_validade < sessao.hoje));

  async function atende(fecha: () => void): Promise<void> {
    try {
      const a = await pede<Atendimento>('POST', '/atendimentos', { id: uuid7(), paciente_id: p.id }, { repete: true });
      fecha();
      rota.vai(`/atendimento/${a.id}`);
    } catch (e) {
      erro = recado(e);
    }
  }
</script>

<Pop titulo={nome} sub={[anos(idade(p.nascimento, sessao.hoje)), p.telefone].filter(Boolean).join(', ')} tipo="centro" {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <div class="dados">
        <p><Icone nome="relogio" />{#if !f}Buscando{:else if f.proximo}Volta {diaFalado(partes(f.proximo.inicio, sessao.fuso).dia, sessao.hoje)}, às {horaDe(f.proximo.inicio, sessao.fuso)}{:else}Nada marcado daqui para a frente{/if}</p>
        <p class={{ erro: vencido }}><Icone nome="nota" />{p.convenio ?? 'Particular'}{vencido ? `, venceu em ${diaCheio(p.convenio_validade!)}` : ''}</p>
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if sessao.pode('EditarAgenda')}
        <button class="bt tinta todo" data-foco onclick={() => { pedidos.marcar = { paciente: { id: p.id, nome } }; fecha(); rota.vai('/agenda'); }}><Icone nome="agenda" />Marcar horário</button>
      {/if}
      {#if sessao.pode('EditarProntuario') && sessao.eu?.usuario.profissional_id}
        <button class="bt tinta todo" data-foco onclick={() => atende(fecha)}><Icone nome="pessoa" />Atender agora</button>
      {/if}
      {#if sessao.pode('Prescrever')}
        <button class="bt todo" onclick={() => { pedidos.receita = { paciente: { id: p.id, nome }, atendimento_id: null, frases: [] }; fecha(); rota.vai('/receita'); }}><Icone nome="receita" />Fazer uma receita</button>
      {/if}
    </div>
  {/snippet}
</Pop>

<style>
  .dados {
    display: grid;
    gap: 10px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .dados p {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 14px;
  }
</style>
