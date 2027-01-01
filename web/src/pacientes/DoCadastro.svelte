<script lang="ts">
  import { untrack } from 'svelte';
  import DoPaciente from '../cadastro/DoPaciente.svelte';
  import { comeco } from '../primeiro/chegada.svelte';
  import { falaDeConvenio } from '../primeiro/enxuto';
  import NaFicha from '../convenios/NaFicha.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Paciente } from '../nucleo/tipos';
  import { pal } from '../areas/palavras.svelte';
  import Autoriza from './Autoriza.svelte';
  import Campo from './Campo.svelte';
  import DoAntigo from './DoAntigo.svelte';
  import { cpf, telefone, TELEFONE_PEDE, telefoneCerto } from './diz';

  /** A aba Cadastro: o que a clínica sabe da pessoa e o que ela autorizou. Cada linha se edita no lugar. */
  type Chave = 'nome' | 'nome_social' | 'nascimento' | 'telefone' | 'email' | 'cpf';
  const { p, nome, completa, onmudou }: { p: Paciente; nome: string; completa?: string | null; onmudou: (p: Paciente) => void } = $props();
  const edita = $derived(sessao.pode('EditarPaciente'));
  let carteirinha = $state<string | null>(null);
  let convenio = $state<ReturnType<typeof NaFicha>>();
  const campos = $state<Partial<Record<Chave, ReturnType<typeof Campo>>>>({});
  $effect(() => {
    // Só o pedido abre o campo: o que se digita nele não pode abrir de novo.
    if (completa) untrack(() => void (completa === 'convenio' ? convenio?.abre() : campos[completa as Chave]?.abre()));
  });

  async function manda(k: Chave, v: string | null, de: Paciente): Promise<Paciente> {
    try {
      return await pede<Paciente>('PATCH', `/pacientes/${de.id}`, { versao: de.versao, [k]: v });
    } catch (e) {
      // Outra pessoa mexeu em outro campo: com a ficha nova, este ainda vale.
      if (!ehErro(e, 'versao_antiga')) throw e;
      const nova = await le<Paciente>(`/pacientes/${de.id}`);
      if (nova[k] !== de[k]) {
        onmudou(nova);
        throw new Error('Outra pessoa mudou isto agora. Confira e tente de novo.');
      }
      return pede<Paciente>('PATCH', `/pacientes/${de.id}`, { versao: nova.versao, [k]: v });
    }
  }
  const DIZ: Record<Chave, string> = { nome: 'Nome', nome_social: 'Nome social', nascimento: 'Nascimento', telefone: 'Telefone', email: 'E-mail', cpf: 'CPF' };
  /** Bicho não tem CPF nem telefone: esses são do tutor, e o banco repete os dele aqui. */
  const DO_TUTOR: Chave[] = ['nome_social', 'telefone', 'email', 'cpf'];
  const quais = $derived((Object.keys(DIZ) as Chave[]).filter((k) => !pal.bicho || !DO_TUTOR.includes(k)));
  const guarda = (k: Chave) => async (v: string | null): Promise<string> => {
    const antes = p[k];
    if (k === 'telefone' && v && !telefoneCerto(v)) return TELEFONE_PEDE;
    try {
      const n = await manda(k, v, p);
      onmudou(n);
      avisos.mostra(`${DIZ[k]} guardado.`, () => void manda(k, antes, n).then(onmudou, (e: unknown) => avisos.ruim(recado(e))));
      return '';
    } catch (e) {
      return e instanceof Error && !('codigo' in e) ? e.message : recado(e);
    }
  };
</script>

<div class="duas">
  <section class="cartao" aria-label="Dados de {primeiro(nome)}">
    {#each quais as k (k)}
      {#if edita || p[k]}
        <Campo
          bind:this={campos[k]}
          nome={DIZ[k]}
          valor={p[k]}
          pode={edita}
          tipo={k === 'nascimento' ? 'date' : k === 'telefone' || k === 'cpf' ? 'tel' : k === 'email' ? 'email' : 'text'}
          mostra={k === 'nascimento' ? (p[k] ? diaCheio(p[k]!) : '') : k === 'telefone' && p.telefone ? telefone(p.telefone) : k === 'cpf' && p.cpf ? cpf(p.cpf) : undefined}
          vazio={k === 'nome_social' ? 'Usar outro nome' : 'Completar'}
          maximo={k === 'telefone' ? 21 : k === 'cpf' ? 14 : 160}
          arruma={k === 'telefone' ? telefone : k === 'cpf' ? cpf : undefined}
          onguarda={guarda(k)}
        />
      {/if}
    {/each}
    {#if falaDeConvenio(comeco.recebe, Boolean(sessao.eu?.convenios), p.convenio)}<NaFicha bind:this={convenio} {p} {carteirinha} onmudou={(n, c) => { carteirinha = c; onmudou(n); }} />{/if}
    {#if pal.bicho}<p class="apoio">Telefone, e-mail e CPF são do tutor. Mude pelo cartão dele, na aba Tudo.</p>{/if}
  </section>
  <div class="lado">
    <section class="cartao"><h2>Endereço, contatos e recados</h2><DoPaciente id={p.id} {nome} onleu={(f) => (carteirinha = typeof f.carteirinha === 'string' ? f.carteirinha : null)} /></section>
    <DoAntigo id={p.id} />
    {#if sessao.tem('consentimentos')}<section class="cartao"><h2>{pal.bicho ? 'O que o tutor autorizou' : `O que ${primeiro(nome)} autorizou`}</h2><Autoriza paciente={p.id} /></section>{/if}
  </div>
</div>

<style>
  .duas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 380px), 1fr));
    gap: 16px;
    align-items: start;
  }
  .lado {
    display: grid;
    gap: 16px;
    min-width: 0;
  }
  .cartao {
    min-width: 0;
    padding: 14px 18px;
  }
  h2 {
    margin-bottom: 6px;
  }
</style>
