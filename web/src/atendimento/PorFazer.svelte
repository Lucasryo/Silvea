<script lang="ts">
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { Achado } from './evolucao';

  /** O que a consulta encerrada mandou fazer e ainda não saiu. Fica com quem atendeu até ela fazer ou dizer que já resolveu. */
  interface Props { l: (Achado & { sub: string })[]; onfaz: (x: Achado, de: Origem) => void; onresolvi: (x: Achado) => void }
  const { l, onfaz, onresolvi }: Props = $props();
  const NOME: Partial<Record<Achado['tipo'], string>> = { retorno: 'Retorno', atestado: 'Atestado', exame: 'Pedido de exame', encaminha: 'Encaminhamento' };
</script>

{#if l.length}
  <section class="por cartao sobe" aria-label="Ficou por fazer">
    <h3>{l.length === 1 ? 'Você escreveu e ainda não fez' : `Você escreveu ${l.length} coisas e ainda não fez`}</h3>
    <ul>
      {#each l as x (x.chave)}
        <li><p><b>{NOME[x.tipo] ?? x.titulo}</b>{x.sub}</p>
          <div class="linha"><button type="button" class="bt" onclick={(e) => onfaz(x, origemDe(e))}>Fazer agora</button><button type="button" class="bt solto" onclick={() => onresolvi(x)}>Já resolvi</button></div></li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .por {
    display: grid;
    gap: 6px;
    padding: 14px 16px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 14px;
    padding: 10px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  p {
    flex: 1 1 200px;
    min-width: 0;
    color: var(--tinta-2);
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }
  b {
    display: block;
    color: var(--tinta);
    font-size: 14px;
    font-weight: 600;
  }
</style>
