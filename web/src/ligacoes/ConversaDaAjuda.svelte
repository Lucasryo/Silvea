<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { liga } from '../nucleo/rota.svelte';
  import { alta } from '../nucleo/tempo';
  import { pareceDado, VEZ, type Ajuda } from './tipos';

  /** A conversa de um pedido. O que a Silvea escreveu fica de um lado, o que a clínica escreveu do outro. */
  const { a, quando, onmudou }: { a: Ajuda; quando: (t: string) => string; onmudou: (a: Ajuda) => void } = $props();
  let texto = $state('');
  let indo = $state(false);
  let erro = $state('');
  let id = uuid7();
  const cuidado = $derived(pareceDado(texto));
  const respondeu = $derived((a.mensagens ?? []).some((m) => m.de === 'silvea'));
  async function vai(f: () => Promise<Ajuda>): Promise<boolean> {
    indo = true;
    erro = '';
    try {
      onmudou(await f());
      return true;
    } catch (e) {
      erro = recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  async function manda(e?: SubmitEvent): Promise<void> {
    e?.preventDefault();
    if (indo || !texto.trim()) return;
    if (!(await vai(() => pede<Ajuda>('POST', `/ajuda/${a.id}/mensagens`, { id, texto: texto.trim() }, { repete: true })))) return;
    texto = '';
    id = uuid7();
  }
  const resolve = async (nota?: number): Promise<void> => {
    if (await vai(() => pede<Ajuda>('POST', `/ajuda/${a.id}/resolvido`, nota ? { nota } : {}, { repete: false }))) nota ? avisos.mostra('Obrigado. A equipe lê todas as notas.') : festa.mostra('Resolvido', 'Se voltar a acontecer, é só escrever aqui.');
  };
</script>

<section class="conversa" aria-label="Pedido {a.n}">
  <header><a class="bt solto volta" href="/ajuda" {@attach liga}>Voltar</a><div class="cresce"><h2>{a.assunto}</h2><p class="apoio">Pedido {a.n}. {VEZ[a.situacao]}.{a.prazo_em && a.situacao !== 'resolvido' && a.situacao !== 'espera_clinica' ? ` Resposta até ${quando(a.prazo_em)}.` : ''}{a.codigo ? ` Código ${a.codigo.slice(0, 4).toUpperCase()}-${a.codigo.replace('-', '').slice(4).toUpperCase()}.` : ''}</p></div>{#if a.situacao !== 'resolvido' && respondeu}<button class="bt" disabled={indo} onclick={() => resolve()}>Já resolveu</button>{/if}</header>
  <ol>{#each a.mensagens ?? [] as m, i (i)}<li class={[m.de, 'sobe']} style:--i={i}><span><b>{m.de === 'silvea' && !m.quem.includes('Silvea') ? `${m.quem}, da Silvea` : m.quem}</b> <time>{alta(quando(m.quando))}</time></span><p>{m.texto}</p></li>{/each}</ol>
  {#if a.situacao === 'resolvido' && a.meu && respondeu}<div class="nota">{#if a.nota}<p>Você deu nota {a.nota} de 5 para esta ajuda.</p>{:else}<p id="nota">Como foi esta ajuda? <span>1 é ruim, 5 é ótima.</span></p><div class="linha" role="group" aria-labelledby="nota">{#each [1, 2, 3, 4, 5] as n (n)}<button class="bt so" aria-label="Nota {n}" disabled={indo} onclick={() => resolve(n)}>{n}</button>{/each}</div>{/if}</div>{/if}
  <form onsubmit={manda}><textarea rows="3" maxlength="4000" aria-label="Escrever para a Silvea" placeholder={a.situacao === 'resolvido' ? 'Voltou a acontecer? Escreva e o pedido abre de novo' : 'Responder'} bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void manda(); }}></textarea><div class="linha"><small class={['cresce', { mal: cuidado }]}>{cuidado || `Não escreva nome de ${pal.um}.`}</small><button class="bt tinta" disabled={indo || !texto.trim()}>Mandar</button></div></form>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</section>

<style>
  .conversa {
    display: grid;
    gap: 20px;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  h2 {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.3;
  }
  .volta {
    display: none;
  }
  ol {
    display: grid;
    gap: 18px;
  }
  li {
    justify-self: end;
    max-width: min(66ch, 88%);
  }
  li p {
    margin-top: 4px;
    padding: 11px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
    line-height: 1.55;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  li.silvea {
    justify-self: start;
  }
  .silvea p {
    border-color: transparent;
    background: var(--suave);
  }
  li span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  li b {
    color: var(--tinta);
    font-weight: 600;
  }
  .nota {
    display: grid;
    gap: 10px;
  }
  .nota span {
    color: var(--tinta-2);
  }
  form {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  form:focus-within {
    border-color: var(--tinta-2);
  }
  textarea {
    display: block;
    width: 100%;
    padding: 12px 14px 4px;
    border: 0;
    outline: 0;
    line-height: 1.5;
    resize: none;
  }
  form .linha {
    padding: 8px 8px 8px 14px;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .mal {
    color: var(--atencao);
    font-weight: 600;
  }
  @media (max-width: 900px) {
    header {
      flex-wrap: wrap;
    }
    .volta {
      display: inline-flex;
      flex-basis: 100%;
      justify-content: flex-start;
      margin: -8px 0 0 -10px;
    }
  }
</style>
