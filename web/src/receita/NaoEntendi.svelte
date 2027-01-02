<script lang="ts">
  import { alta } from '../nucleo/tempo';
  import type { Leitura } from './corta';
  import type { Ficou } from './ficou';

  /**
   * O pedaço do texto que fala de remédio e espera a pessoa. Um toque põe na receita, na leitura que ela escolher ou como
   * está escrito; outro diz que não é para a receita. Nada se escreve de novo, e nenhuma linha fecha sem resposta.
   */
  interface Props { l: Ficou[]; onpoe: (x: Ficou, l?: Leitura) => void; onfora: (l: Ficou[]) => void }
  const { l, onpoe, onfora }: Props = $props();
  const TITULO = { corrige: 'Qual vale?', de_quem: 'De qual remédio é isto?', todos: 'Vale para qual?', ou: 'Um ou outro?', nao_sei: 'Não entendi' };
  const titulo = (x: Ficou): string => (x.entendi ? 'Está no texto e não na receita' : TITULO[x.porque ?? 'nao_sei']);
</script>

{#if l.length}
  <ul class="nao sobe" aria-label="Do texto, falta a sua resposta" role="status">
    {#each l as x (x.trecho)}
      <li><p><b>{titulo(x)}</b> “{x.trecho}”</p>
        {#if x.leituras?.length}
          <div class="duas">
            {#each x.leituras as q, n (n)}
              <button type="button" onclick={() => onpoe(x, q)}>{#if q.rotulo}<small>{q.rotulo}</small>{/if}{#each q.itens as i, k (k)}<span><b>{alta(i.nome)}</b> {i.como || 'sem como tomar'}</span>{/each}</button>
            {/each}
          </div>
        {/if}
        <div class="linha">{#if !x.leituras?.length}<button type="button" class="bt" onclick={() => onpoe(x)}>{x.entendi ? 'Pôr na receita' : 'Vai assim'}</button>{/if}<button type="button" class="bt solto" onclick={() => onfora([x])}>Não é para a receita</button></div></li>
    {/each}
    {#if l.length > 1}<li><button type="button" class="bt todo" onclick={() => onfora(l)}>Nenhum dos {l.length} é para a receita</button></li>{/if}
  </ul>
{/if}

<style>
  .nao {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13.5px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 14px;
  }
  li + li {
    padding-top: 10px;
    border-top: 1px solid color-mix(in srgb, var(--atencao) 22%, transparent);
  }
  p {
    flex: 1 1 220px;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  b {
    font-weight: 600;
  }
  .duas {
    display: grid;
    flex: 1 1 100%;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    gap: 8px;
  }
  .duas button {
    display: grid;
    align-content: start;
    gap: 4px;
    min-height: var(--alvo);
    padding: 10px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    color: var(--tinta);
    text-align: left;
    overflow-wrap: anywhere;
  }
  .duas button:hover {
    border-color: var(--cor);
  }
  small {
    color: var(--tinta-2);
  }
</style>
