<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import { diaClaro } from '../faz/quando';
  import { conversa, type Conteudo, type Fala } from './conversa.svelte';

  /** Um pedido, muita gente: a lista inteira à vista, e quem não entra sai com um toque. Serve à mensagem e à mudança de dia. */
  const { f, c }: { f: Fala; c: Extract<Conteudo, { t: 'lote' }> } = $props();
  const l = $derived(c.fim === 'aberto' ? f.lote : null);
  const n = $derived(l ? l.length - f.tira.length : 0);
  const para = $derived(c.muda ? diaClaro(c.muda, sessao.hoje).toLowerCase() : '');
</script>

{#if l}
  <section class="mesa surge" aria-label={c.muda ? `Mudar ${plural(n, 'horário', 'horários')} para ${para}` : `Pedir confirmação para ${plural(n, pal.pessoa, pal.pessoas)}`}>
    <header><h3>{c.muda ? `Mudar para ${para}` : 'Pedir confirmação'}</h3><span class="miudo">{n} de {l.length}</span></header>
    <ul>
      {#each l as x, i (x.id)}
        <li class="sobe" style:--i={Math.min(i, 10)}><label><input type="checkbox" checked={!f.tira.includes(x.id)} onchange={(e) => (f.tira = e.currentTarget.checked ? f.tira.filter((y) => y !== x.id) : [...f.tira, x.id])} /><b class="corta cresce">{x.quem.nome}</b><span class="miudo">{x.hora}</span></label></li>
      {/each}
    </ul>
    {#if c.nao?.length}<p class="apoio">Sem vaga {para}, e {c.nao.length > 1 ? 'ficam onde estão' : 'fica onde está'}: {c.nao.join('; ')}.</p>{/if}
    {#if l[0]?.texto}<p class="previa">{l.find((x) => !f.tira.includes(x.id))?.texto ?? l[0].texto}</p>{/if}
    {#if f.erro}<p class="erro" role="alert">{f.erro}</p>{/if}
    <footer>
      <button class="bt tinta" disabled={!n || f.indo} onclick={() => conversa.vaiLote(f)}>{c.muda ? (n === 1 ? 'Mudar o horário' : `Mudar os ${n} horários`) : n === 1 ? 'Deixar pronta' : `Deixar as ${n} prontas`}</button>
      <button class="bt solto" disabled={f.indo} onclick={() => conversa.deixa(f)}>Agora não</button>
      <span class="miudo cresce">{c.muda ? 'Nada mudou ainda. Depois, avise cada pessoa.' : 'Nada sai sozinho: elas esperam em Mensagens prontas, nos Recados.'}</span>
    </footer>
  </section>
{:else}
  <section class="pronto">
    <p class="frase">{c.muda ? (c.fim === 'feito' ? `${plural(c.prontas, 'horário mudou', 'horários mudaram')} para ${para}.` : 'Ninguém mudou de dia.') : c.fim === 'feito' ? `${plural(c.prontas, 'mensagem pronta', 'mensagens prontas')}, nos Recados.` : 'A confirmação em grupo ficou sem fazer.'}</p>
    <p class="apoio">{c.nomes.slice(0, 6).join(', ')}{c.nomes.length > 6 ? ` e mais ${c.nomes.length - 6}` : ''}</p>
    {#if f.erro}<p class="erro" role="alert">{f.erro}</p>{/if}
    {#if c.fim === 'feito'}<footer>{#if c.muda}<a class="bt" href="/agenda?dia={c.muda}" {@attach liga}>Ver na agenda</a>{:else}<a class="bt" href="/interno/mensagens" {@attach liga}>Abrir as mensagens</a>{/if}</footer>{/if}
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
