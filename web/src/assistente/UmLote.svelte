<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { plural } from '../nucleo/texto';
  import { conversa, type Conteudo, type Fala } from './conversa.svelte';

  /** Um pedido, muita gente: a lista inteira à vista, e quem não deve receber sai com um toque. */
  const { f, c }: { f: Fala; c: Extract<Conteudo, { t: 'lote' }> } = $props();
  const l = $derived(c.fim === 'aberto' ? f.lote : null);
  const n = $derived(l ? l.length - f.tira.length : 0);
</script>

{#if l}
  <section class="mesa surge" aria-label="Pedir confirmação para {plural(n, pal.pessoa, pal.pessoas)}">
    <header><h3>Pedir confirmação</h3><span class="miudo">{n} de {l.length}</span></header>
    <ul>
      {#each l as x, i (x.id)}
        <li class="sobe" style:--i={Math.min(i, 10)}><label><input type="checkbox" checked={!f.tira.includes(x.id)} onchange={(e) => (f.tira = e.currentTarget.checked ? f.tira.filter((y) => y !== x.id) : [...f.tira, x.id])} /><b class="corta cresce">{x.quem.nome}</b><span class="miudo">{x.hora}</span></label></li>
      {/each}
    </ul>
    {#if l[0]}<p class="previa">{l.find((x) => !f.tira.includes(x.id))?.texto ?? l[0].texto}</p>{/if}
    {#if f.erro}<p class="erro" role="alert">{f.erro}</p>{/if}
    <footer>
      <button class="bt tinta" disabled={!n || f.indo} onclick={() => conversa.vaiLote(f)}>{n === 1 ? 'Deixar pronta' : `Deixar as ${n} prontas`}</button>
      <button class="bt solto" disabled={f.indo} onclick={() => conversa.deixa(f)}>Agora não</button>
      <span class="miudo cresce">Nada sai sozinho: elas esperam em A mandar, nos Recados.</span>
    </footer>
  </section>
{:else}
  <section class="pronto">
    <p class="frase">{c.fim === 'feito' ? `${plural(c.prontas, 'mensagem pronta', 'mensagens prontas')} em A mandar.` : 'A confirmação em grupo ficou sem fazer.'}</p>
    <p class="apoio">{c.nomes.slice(0, 6).join(', ')}{c.nomes.length > 6 ? ` e mais ${c.nomes.length - 6}` : ''}</p>
    {#if f.erro}<p class="erro" role="alert">{f.erro}</p>{/if}
    {#if c.fim === 'feito'}<footer><a class="bt" href="/interno/mensagens" {@attach liga}>Abrir A mandar</a></footer>{/if}
  </section>
{/if}

<style>
  .mesa,
  .pronto {
    display: grid;
    gap: 10px;
  }
  .mesa {
    padding: 18px 20px 16px;
    border: 1px solid var(--linha-forte);
    border-radius: 6px 20px 20px;
    background: var(--papel);
    box-shadow: var(--sombra);
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h3 {
    flex: 1;
    font-size: 16px;
    font-weight: 650;
  }
  ul {
    max-height: 300px;
    overflow: auto;
    margin: 0 -8px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: max(38px, var(--alvo));
    padding: 0 8px;
    cursor: pointer;
  }
  input {
    width: 16px;
    height: 16px;
    accent-color: var(--cor);
  }
  b {
    font-weight: 600;
  }
  .previa {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--bandeja);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .frase {
    font-size: 15.5px;
    font-weight: 550;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  footer .miudo {
    flex: 1 1 200px;
  }
</style>
