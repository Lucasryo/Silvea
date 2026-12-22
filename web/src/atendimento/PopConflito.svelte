<script lang="ts">
  import Pop from '../pecas/Pop.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { diferenca, junta } from './evolucao';
  import type { Ficha } from './ficha.svelte';

  /** O texto mudou em outro lugar. Mostra os dois e deixa a pessoa escolher. Nada se perde sem ela mandar. */
  const { f, onfecha }: { f: Ficha; onfecha: () => void } = $props();
  const outro = $derived(f.outro);
  const linhas = $derived(outro ? diferenca(f.texto, outro.texto) : []);
  const fechado = $derived(outro?.situacao === 'encerrado');
  const juntas = (): { marcas: typeof f.marcas; exame: typeof f.exame } => ({
    marcas: [...f.marcas, ...(outro?.marcas ?? []).filter((m) => !f.marcas.some((x) => x.id === m.id))],
    exame: { ...outro?.exame, ...f.exame },
  });
  let copiou = $state(false);
</script>

<Pop titulo={fechado ? 'Este atendimento já foi encerrado' : 'O texto mudou em outro lugar'} sub={fechado ? 'O que você escreveu ainda está aqui. Copie antes de seguir.' : 'Pode ser outra aba ou outro computador seu.'} tipo="centro" largura={680} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <p class="linha quebra miudo"><span class="etiqueta cor">só aqui</span><span class="etiqueta atencao">só no servidor</span></p>
      <div class="rola dif" role="region" aria-label="O que mudou" tabindex="-1">
        {#each linhas as l, i (i)}<p class={l.de}>{#if l.de !== 'igual'}<span class="so-leitor">{l.de === 'meu' ? 'Só aqui: ' : 'Só no servidor: '}</span>{/if}{l.t || '\u00a0'}</p>{/each}
      </div>
      {#if fechado}
        <button class="bt tinta todo" data-foco onclick={async () => { await navigator.clipboard.writeText(f.texto).catch(() => {}); copiou = true; }}><Icone nome={copiou ? 'certo' : 'copia'} t={18} />{copiou ? 'Copiado' : 'Copiar o meu texto'}</button>
        <button class="bt todo" onclick={() => { fecha(); f.resolve(null); }}>Ver o que foi encerrado</button>
      {:else}
        <button class="bt tinta todo" data-foco onclick={() => { const g = f.agora(); fecha(); f.resolve({ ...g, ...juntas(), texto: junta(g.texto, outro!.texto) }); }}>Juntar os dois</button>
        <div class="linha quebra">
          <button class="bt cresce" onclick={() => { const g = f.agora(); fecha(); f.resolve(g); }}>Ficar com o meu</button>
          <button class="bt cresce" onclick={() => { fecha(); f.resolve(null); }}>Usar o do servidor</button>
        </div>
      {/if}
      <p class="miudo">Nada é gravado até você escolher.</p>
    </div>
  {/snippet}
</Pop>

<style>
  .dif {
    max-height: 46dvh;
    padding: 14px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .meu,
  .outro {
    margin: 2px -8px;
    padding: 1px 8px;
    border-radius: var(--r-p);
  }
  .meu {
    background: var(--suave);
  }
  .outro {
    background: var(--atencao-suave);
  }
</style>
