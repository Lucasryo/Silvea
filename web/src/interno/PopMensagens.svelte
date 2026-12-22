<script lang="ts">
  import { onMount } from 'svelte';
  import type { Mensagem } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Mensagens prontas, uma por vez: copiar, mandar pelo telefone da clínica e dizer que foi. */
  const { de, onfecha }: { de: Origem; onfecha: () => void } = $props();
  let fila = $state.raw<Mensagem[] | null>(null);
  let total = $state(0);
  let copiou = $state(false);
  let erro = $state('');
  let indo = $state(false);
  const m = $derived(fila?.[0]);
  const quem = $derived(m?.paciente?.nome ?? 'paciente');

  onMount(async () => {
    try {
      const [a, b] = await Promise.all([le<Lista<Mensagem>>('/mensagens'), le<Lista<Mensagem>>('/mensagens?situacao=aprovada')]);
      fila = [...a.itens, ...b.itens];
      total = fila.length;
    } catch (e) {
      erro = recado(e);
    }
  });
  function segue(): void {
    fila = fila!.slice(1);
    copiou = false;
    erro = '';
    if (!fila.length) festa.mostra('Mensagens em dia', 'Ninguém mais espera recado da clínica.');
  }
  async function copia(): Promise<void> {
    try {
      await navigator.clipboard.writeText(m!.texto);
      copiou = true;
    } catch {
      erro = 'O navegador não deixou copiar. Selecione o texto e copie pelo teclado.';
    }
  }
  /** Mandar por fora é também aprovar: um toque só faz os dois. */
  async function passa(como: 'enviada' | 'cancelar'): Promise<void> {
    const x = m!;
    indo = true;
    erro = '';
    try {
      let { versao } = x;
      if (como === 'enviada' && x.situacao === 'pronta') versao = (await pede<Mensagem>('POST', `/mensagens/${x.id}/aprovar`, { versao })).versao;
      await pede('POST', `/mensagens/${x.id}/${como}`, { versao });
      segue();
      if (fila!.length) avisos.mostra(como === 'enviada' ? `Anotado: ${quem} recebeu.` : 'Mensagem descartada.');
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) segue();
      else erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={m ? `Para ${primeiro(quem)}` : 'Mensagens'} sub={m ? `${total - fila!.length + 1} de ${total}. O sistema não manda sozinho.` : ''} {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if m}
      {#key m.id}
        <div class="pilha sobe">
          <p class="linha larga">{#if m.paciente?.id}<b><Pessoa id={m.paciente.id} nome={quem} /></b>{/if}{#if m.telefone}<a class="bt solto" href="tel:{m.telefone.replace(/\D/g, '')}"><Icone nome="telefone" t={18} />{m.telefone}</a>{/if}</p>
          <p class="balao">{m.texto}</p>
          {#if m.paciente_aceita === null}<p class="miudo">Ninguém perguntou a {primeiro(quem)} se aceita mensagens. Aproveite para perguntar.</p>{/if}
          {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
          <button class={['bt todo', { tinta: !copiou }]} data-foco onclick={copia}><Icone nome={copiou ? 'certo' : 'copia'} t={18} />{copiou ? 'Copiada' : 'Copiar mensagem'}</button>
          <button class={['bt todo', { tinta: copiou }]} disabled={indo} onclick={() => passa('enviada')}>Já mandei</button>
          <button class="bt solto todo" disabled={indo} onclick={() => passa('cancelar')}>Não precisa mandar</button>
        </div>
      {/key}
    {:else if erro}<p class="erro" role="alert">{erro}</p>
    {:else if fila}<div class="pilha"><p class="apoio">Nenhuma mensagem esperando.</p><button class="bt todo" onclick={fecha}>Fechar</button></div>
    {:else}<p class="apoio">Buscando as mensagens</p>{/if}
  {/snippet}
</Pop>

<style>
  .balao {
    padding: 14px 16px;
    border-radius: var(--r-g) var(--r-g) var(--r-g) 4px;
    background: var(--suave);
    font-size: 14px;
    user-select: text;
  }
  b {
    font-weight: 600;
  }
</style>
