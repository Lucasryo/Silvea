<script lang="ts">
  import { tick } from 'svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { primeiro } from '../nucleo/texto';
  import type { CodigoPix } from '../pix/chave';
  import Frase from './Frase.svelte';
  import Canhoto from './Canhoto.svelte';
  import FraseViva from './FraseViva.svelte';
  import { conversa, type Conteudo, type Fala } from './conversa.svelte';

  /** Um pedido na conversa: na mesa, feito, levado para a tela dele ou deixado. */
  const { f, c }: { f: Fala; c: Extract<Conteudo, { t: 'pedido' }> } = $props();
  const k = $derived(c.fim === 'aberto' ? f.caso : null);
  const desfeito = $derived(Boolean(c.passo && passos.desfeitos.has(c.passo)));
  /** O que se guardou sozinho diz a data, para quem pediu conferir na hora. O horário já diz a dele no canhoto. */
  const feitoQuando = $derived(c.horario ? '' : (c.campos.find((x) => /\d\d\/\d\d/.test(x.v))?.v.replace(/^./, (l) => l.toLowerCase()) ?? ''));
  let botao = $state<HTMLButtonElement>();
  let codigo = $state.raw<CodigoPix | null>(null);
  let pix = $state<HTMLElement>();
  let pago = $state(false);
  /** O desenho chega depois do cartão: sem descer de novo, nascia atrás da caixa. */
  async function veio(x: CodigoPix): Promise<void> {
    codigo = x;
    await tick();
    const rola = f.fresca && pix?.closest('.rola');
    if (rola) rola.scrollTo({ top: rola.scrollHeight, behavior: 'smooth' });
  }
  const passou = $derived(conversa.mudouDepois(f));
  const nome = $derived(primeiro(c.quem?.nome ?? ''));
  /** O que costuma vir depois de marcar. Um toque, e a conversa segue. */
  const depois = $derived(c.fim === 'feito' && !desfeito && c.horario && (c.faz === 'marcar' || c.faz === 'remarcar') && conversa.pode('mensagem') ? `Mandar mensagem de confirmação para ${c.quem?.nome ?? ''}` : '');
</script>

{#if k}
  <section class="mesa surge" aria-label="Pedido: {k.r.titulo(k)}">
    {#if c.ia}<p class="miudo">Foi a IA que leu esta frase. Confira cada parte antes.</p>{/if}
    <FraseViva c={k} onrespondeu={(x) => { void conversa.mexeu(f, x); if (!k.falta) botao?.focus(); }} />
    <footer>
      {#if k.saida}<button class="bt tinta" disabled={k.indo} onclick={() => conversa.outra(f)}>{k.saida.t}</button>
      {:else}<button class={['bt tinta', { vai: k.indo }]} bind:this={botao} disabled={!k.pronto || k.indo} onclick={() => conversa.vai(f)}>{k.r.botao(k)}</button>{/if}
      {#if k.r.aqui && k.r.leva && k.faz !== 'pix'}<button class="bt" disabled={k.vendo || k.indo || Boolean(k.nao)} onclick={() => conversa.leva(f)}>Ver na agenda antes</button>{/if}
      <button class="bt solto" disabled={k.indo} onclick={() => conversa.deixa(f)}>Agora não</button>
      {#if k.r.diz(k)}<span class="miudo cresce">{k.r.diz(k)}</span>{/if}
    </footer>
  </section>
{:else}
  <section class="pronto surge" aria-label="{c.titulo}{c.fim === 'feito' ? ', feito' : ''}">
    {#if passou && !desfeito}<p class="apoio">{c.titulo}{nome ? `, ${nome}` : ''}: feito, e mudou logo abaixo.</p>
    {:else if c.fim === 'feito'}
      {const t = $derived(desfeito ? (c.faz === 'remarcar' || c.faz === 'desmarcar') && c.horario ? `Desfeito. ${nome} continua na agenda, como era antes.` : `Desfeito. ${c.titulo} não vale mais.` : c.faz === 'marcar' ? `Marcado para ${nome}.` : c.faz === 'remarcar' ? `${nome} está no horário novo.` : c.faz === 'pix' ? pago ? `O Pix de ${nome} caiu.` : `O Pix de ${nome} está pronto.` : c.diz || `${c.titulo}: feito${feitoQuando ? `, ${feitoQuando}` : ''}.`)}
      {#key t}<p class="frase"><Frase {t} viva={f.fresca} /></p>{/key}
    {:else if c.fim === 'levado'}<p class="frase">Abri {c.titulo.toLowerCase()}{nome ? `, de ${nome},` : ''} com tudo preenchido. Terminar é com você.</p>
    {:else}<p class="apoio">{c.titulo}{nome ? `, ${nome}` : ''}: ficou sem fazer.</p>{/if}
    {#if c.horario && c.fim === 'feito' && !passou}<Canhoto horario={c.horario} campos={c.campos} {desfeito} nasceu={c.faz === 'marcar'} />{/if}
    {#if c.conta && c.fim === 'feito' && !desfeito}{#await import('../pix/Codigo.svelte') then { default: Codigo }}<div class="pix" bind:this={pix}><Codigo id={c.conta} onveio={veio} onpago={() => (pago = true)} /></div>{/await}{/if}
    <footer>
      {#if passou}{''}
      {:else if c.fim === 'feito' && !desfeito}
        {#if c.horario}<button class="bt" onclick={() => conversa.comprovante(c.horario!)}>Comprovante</button>{/if}
        {#if codigo && c.quem && !pago}
          {#if conversa.pode('mensagem')}<button class="bt" disabled={conversa.indo} onclick={() => conversa.mandaPix(c.quem!, codigo!.codigo, reais(codigo!.valor))}>Mandar para {nome}</button>{/if}
          <button class="bt" disabled={conversa.indo} onclick={() => conversa.manda(`Recebe o pix de ${reais(codigo!.valor)} de ${c.quem!.nome}`)}>Vi o Pix cair</button>
        {/if}
        {#if depois}<button class="bt" disabled={conversa.indo} onclick={() => conversa.manda(depois)}>Avisar {nome}</button>{/if}
        <!-- O dinheiro já entrou: voltar atrás é no Caixa, com PIN e motivo. -->
        {#if c.passo && !pago}<button class="bt solto" onclick={() => conversa.desfaz(f)}>Desfazer</button>{/if}
      {:else if c.fim === 'aberto' || c.fim === 'deixado' || c.fim === 'levado'}<button class="bt" disabled={conversa.indo} onclick={() => conversa.manda(c.frase)}>{c.fim === 'levado' ? 'Abrir de novo' : 'Pedir de novo'}</button>{/if}
    </footer>
  </section>
{/if}

<style>
  .mesa {
    display: grid;
    gap: 14px;
    padding: 18px 20px 16px;
    border: 1px solid var(--linha-forte);
    border-radius: 6px 20px 20px;
    background: var(--papel);
    box-shadow: var(--sombra);
  }
  .pix {
    max-width: 440px;
  }
  .pronto {
    display: grid;
    gap: 10px;
  }
  .frase {
    max-width: 62ch;
    font-size: 15.5px;
    font-weight: 550;
    overflow-wrap: anywhere;
    text-wrap: pretty;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  /* Internet lenta: o botão mostra que está indo. Rápida, nem dá tempo de ver. */
  .vai {
    position: relative;
    overflow: hidden;
  }
  .vai::after {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    height: 3px;
    background: currentColor;
    content: '';
    animation: vai-indo 1s ease-in-out 250ms infinite backwards;
  }
  @keyframes vai-indo {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(100%);
    }
  }
  footer:empty {
    display: none;
  }
  footer .miudo {
    flex: 1 1 200px;
  }
</style>
