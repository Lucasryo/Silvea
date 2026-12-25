<script lang="ts">
  import type { OrcamentoCurto } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import Gota from '../pecas/Gota.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Mensagem from './Mensagem.svelte';
  import { chamar, conversa } from './regra';
  /** As mensagens sugeridas, uma por vez: a pessoa lê, ajusta, copia e segue. */
  const { fila, de, onfecha, onresposta }: { fila: OrcamentoCurto[]; de: Origem; onfecha: () => void; onresposta: (o: OrcamentoCurto, de: Origem) => void } = $props();
  let i = $state(0);
  let copiadas = $state<string[]>([]);
  // A fila fica como estava ao abrir: não anda debaixo da mão de quem lê.
  // svelte-ignore state_referenced_locally
  const v = fila;
  const o = $derived(v[i]!);
</script>

<Pop capa="aviso" titulo={o.paciente.nome} sub="{o.titulo}, {reais(o.a_pagar)}. {chamar(o, sessao.hoje).t}." tipo="centro" largura={480} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if v.length > 1}<div class="passos" role="img" aria-label="Mensagem {i + 1} de {v.length}, {copiadas.length} copiadas">{#each v as x, n (x.id)}<i class={{ aqui: n === i, foi: copiadas.includes(x.id) }}></i>{/each}</div>{/if}
      {#key o.id}<div class="sobe"><Mensagem texto={conversa(o, sessao.clinica?.nome ?? 'clínica', sessao.hoje)} oncopia={() => (copiadas = [...new Set([...copiadas, o.id])])} /></div>{/key}
      {#if o.chance_motivos?.length}<p class="porque"><Gota t={16} /><span><b>Por que assim:</b> {o.chance_motivos.map((m) => m.texto.toLowerCase()).join(', ')}. Isso é só para você, não vai na mensagem.</span></p>{/if}
      <div class="linha">
        <button class="bt cresce" onclick={(e) => { const d = origemDe(e); const x = o; fecha(); setTimeout(() => onresposta(x, d), 160); }}>Já respondeu</button>
        {#if v.length > 1}<button class="bt cresce" onclick={() => (i + 1 < v.length ? i++ : fecha())}>{i + 1 < v.length ? 'Próxima pessoa' : 'Terminar'}</button>{/if}
      </div>
    </div>
  {/snippet}
</Pop>

<style>
  .passos {
    display: flex;
    gap: 6px;
  }
  i {
    flex: 1;
    max-width: 60px;
    height: 6px;
    border-radius: 6px;
    background: var(--linha);
    transition: background-color 180ms;
  }
  .foi {
    background: var(--feito);
  }
  .aqui {
    background: var(--ambar);
  }
  .porque {
    display: flex;
    gap: 9px;
    font-size: 13px;
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
    color: var(--tinta);
  }
</style>
