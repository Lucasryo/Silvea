<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { ate, enviados } from './enviados.svelte';
  import type { Anexo } from './exames';

  /** O que a pessoa acabou de mandar e não consegue abrir. Por 15 minutos ela tira e traz de volta. */
  const { paciente, onmudou }: { paciente: Id; onmudou: () => void } = $props();
  const l = $derived(enviados.de(paciente).filter((a) => a.tipo !== 'documento' && !sessao.pode('VerProntuario')));
  let indo = $state('');
  async function vira(a: Anexo): Promise<void> {
    indo = a.id;
    // O Desfazer do recado fala da versão de antes: some junto.
    avisos.fecha();
    try {
      const n = a.excluido_em ? await pede<Anexo>('POST', `/anexos/${a.id}/voltar`, { versao: a.versao }) : await pede<Anexo>('POST', `/anexos/${a.id}/excluir`, { versao: a.versao, motivo: 'Tirado por quem enviou, logo depois do envio' });
      enviados.guarda([n]);
      onmudou();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = '';
  }
</script>

{#if l.length}
  <section class="sobe" aria-label="Enviados há pouco">
    <h3>Você acabou de enviar</h3>
    <ul>{#each l as a (a.id)}<li>
      <Icone nome="documento" t={18} />
      <span class={["cresce", { fora: a.excluido_em }]}><b>{a.titulo}</b><small>{a.excluido_em ? 'Tirado da ficha' : 'Está no prontuário'}. Dá para {a.excluido_em ? 'trazer de volta' : 'tirar'} até {horaDe(new Date(ate(a)).toISOString(), sessao.fuso)}.</small></span>
      <button class="bt" disabled={indo === a.id} aria-label="{a.excluido_em ? 'Trazer de volta' : 'Tirar'} {a.titulo}" onclick={() => vira(a)}>{a.excluido_em ? 'Trazer de volta' : 'Tirar'}</button>
    </li>{/each}</ul>
  </section>
{/if}

<style>
  section {
    margin-bottom: 18px;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    padding: 8px 14px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li > :global(svg) {
    color: var(--tinta-3);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 550;
    overflow-wrap: anywhere;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .fora b {
    color: var(--tinta-2);
    text-decoration: line-through;
  }
</style>
