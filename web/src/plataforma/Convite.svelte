<script lang="ts">
  import { avisos } from '../nucleo/avisos.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { convite, linkDe } from './dados';
  /** O recado como a pessoa vai receber. Sem senha ainda, ele se forma enquanto o cadastro é preenchido. */
  const { nome, slug, responsavel, email, senha }: { nome: string; slug: string; responsavel: string; email: string; senha: string | null } = $props();
  const texto = $derived(convite({ nome: nome || 'clínica', responsavel: responsavel || 'Nome', endereco: linkDe(slug || 'endereco'), email: email || 'e-mail', senha: senha ?? 'aparece quando criar' }));
  const copia = (): Promise<void> => navigator.clipboard.writeText(texto).then(() => avisos.mostra('Convite copiado. Mande só para a pessoa.'), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

<div class="bandeja">
  <header>{senha ? 'O convite está pronto' : 'O convite que a pessoa recebe'}</header>
  <div class={['miolo', { falta: !senha }]}>{#each texto.split('\n\n') as p, i (i)}<p>{#each p.split('\n') as l, k (k)}{#if senha && l.startsWith('Senha: ')}Senha: <b class="surge">{senha}</b>{:else}{l}{/if}{#if k < p.split('\n').length - 1}<br />{/if}{/each}</p>{/each}</div>
</div>
{#if senha}<div class="linha surge"><button class="bt tinta cresce" data-foco onclick={copia}><Icone nome="copia" t={16} />Copiar o convite</button><a class="bt" href="mailto:{email}?subject={encodeURIComponent(`O Silvea da ${nome} está pronto`)}&body={encodeURIComponent(texto)}"><Icone nome="mandar" t={16} />Abrir no e-mail</a></div>{/if}

<style>
  .miolo {
    display: grid;
    gap: 10px;
    line-height: 1.55;
    overflow-wrap: anywhere;
  }
  .falta {
    color: var(--tinta-2);
  }
  b {
    font: 600 14px ui-monospace, monospace;
  }
</style>
