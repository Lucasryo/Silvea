<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { voltaAoCadastro } from '../acesso/deixada.svelte';
  import { daFala } from '../modulos/regra';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista } from '../nucleo/texto';
  import type { Modulo } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { leva, noDia, type Conta } from './assinatura';
  import ListaDePlanos from './ListaDePlanos.svelte';
  import { aoEscolher, comeca, dizPlano, linhasDa, maximo, nadaMuda, noBotao, PARA, perde, precisa, semAsMais, ultima, valeu, vende, type ContaDaTroca, type Escolha } from './mudar';

  /** Trocar de plano ou comprar pessoas a mais. A cada escolha o servidor faz a conta, e ela aparece inteira antes do botão. */
  interface Props { c: Conta; /** Veio porque a equipe não cabe mais. */ gente: boolean; de: Origem | undefined; onfecha: () => void; onmudou: (c: Conta) => void; onpergunta: () => Promise<Conta>; oncartao: () => void; ontermos: (de: Origem) => void }
  const { c, gente, de, onfecha, onmudou, onpergunta, oncartao, ontermos }: Props = $props();
  // svelte-ignore state_referenced_locally
  let e = $state.raw<Escolha | null>(comeca(c, gente));
  let r = $state.raw<ContaDaTroca | null>(null);
  /** A conta na tela ainda é a da escolha de antes: continua à vista, apagada, e não se paga por ela. */
  let velha = $state(true);
  let erro = $state('');
  let recusou = $state(false);
  let parou = $state(false);
  let indo = $state(false);
  let modulos = $state.raw<Modulo[] | null>(null);
  let leu = $state(false);
  const p = $derived(c.planos.find((x) => x.id === e?.plano));
  const nada = $derived(!e || nadaMuda(c, e));
  const minimo = $derived((p && precisa(c, p)) ?? 0);
  const some = $derived(e && perde(c, e.plano, modulos));
  const conta = ultima<Escolha, ContaDaTroca>(
    (q, sinal) => pede('POST', '/assinatura/mudar/conta', q, { repete: true, sinal }),
    (v) => { r = v; velha = false; },
    (x) => {
      r = null;
      erro = recado(x);
      if (ehErro(x, ...PARA)) void para();
    },
  );
  function refaz(ja = false): void {
    velha = true;
    if (e && !nadaMuda(c, e)) conta.pede(e, ja);
    else {
      conta.larga();
      r = null;
    }
  }
  function escolhe(n: Escolha): void {
    e = n;
    erro = '';
    recusou = false;
    refaz();
  }
  /** A clínica já não está como a tela mostrava. O recado fica, e atrás dele a página se acerta. */
  async function para(): Promise<void> {
    parou = true;
    await onpergunta().catch(() => {});
  }
  onMount(() => {
    refaz(true);
    void le<{ itens: Modulo[] }>('/modulos').then((v) => (modulos = v.itens.map(daFala)), () => {}).then(() => (leu = true));
  });
  onDestroy(conta.larga);
  function pronto(n: Conta, fecha: () => void): void {
    onmudou(n);
    fecha();
    if (n.mudando) return;
    if (n.troca) return void avisos.mostra(`Marcado. O plano muda em ${noDia(n.troca.em)}.`);
    festa.mostra('Plano mudado', `${n.assinatura?.plano.nome ?? ''}: ${leva({ ate: r?.ate ?? null }).toLowerCase()}.`);
    void sessao.abre().catch(() => {}).then(voltaAoCadastro);
  }
  async function muda(fecha: () => void): Promise<void> {
    if (indo || velha || !r || !e) return;
    const q = e;
    indo = true;
    erro = '';
    recusou = false;
    try {
      // Uma vez só: um pedido que cobra não se repete sozinho.
      pronto(await pede<Conta>('POST', '/assinatura/mudar', { ...q, em: r.em, agora: r.agora, por_mes: r.por_mes, termos: c.termos.versao }, { repete: false, tentativas: 1 }), fecha);
    } catch (x) {
      erro = recado(x);
      if (ehErro(x, 'cartao_recusou')) recusou = true;
      else if (ehErro(x, ...PARA)) await para();
      else {
        // Pode ter valido e a resposta ter se perdido no caminho: quem sabe é o servidor.
        const n = ehErro(x, 'conta_mudou') ? null : await onpergunta().catch(() => null);
        if (n && (n.mudando || valeu(n, q))) pronto(n, fecha);
        else refaz(true);
      }
    }
    indo = false;
  }
</script>

<Pop capa="preco" titulo="Mudar o plano" sub="A conta aparece antes, e nada muda sem o seu toque." tipo="centro" largura={520} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if parou}
        <p class="erro" role="alert">{erro}</p>
      {:else if !e || !p}
        <p>A equipe não cabe nos planos daqui. Uma pessoa da Silvea resolve com você.</p>
        <div class="linha"><button class="bt tinta" onclick={(x) => { const o = origemDe(x); fecha(); ajuda.abre({ assunto: 'Mudar o plano', de: o }); }}>Falar com a Silvea</button></div>
      {:else}
        <ListaDePlanos planos={c.planos} valor={e.plano} nome="mudar-plano" preso={indo} cabe={(x) => precisa(c, x) !== null} diz={(x) => dizPlano(c, x)} onmuda={(x) => escolhe(aoEscolher(c, x))}>
          {#snippet preco(x)}{reais(x.so_plano ?? x.cheio ?? x.valor)}{/snippet}
        </ListaDePlanos>
        {#if maximo(c, p)}
          <div class="mais linha larga">
            <span><b id="a-mais">Pessoas a mais</b><small>{vende(c, p) ? `${reais(p.pessoa!)} por mês cada uma, além ${semAsMais(c, p) === 1 ? 'da que o plano já leva' : `das ${semAsMais(c, p)} do plano`}.` : 'Dá para tirar. Comprar outras, por aqui não.'}{minimo ? ` Com menos de ${minimo}, a equipe não cabe.` : ''}</small></span>
            <span class="linha" role="group" aria-labelledby="a-mais"><button type="button" class="bt so" aria-label="Menos uma pessoa" disabled={indo || e.a_mais <= minimo} onclick={() => escolhe({ ...e!, a_mais: e!.a_mais - 1 })}><Icone nome="menos" /></button><b class="quantas" aria-live="polite">{e.a_mais}</b><button type="button" class="bt so" aria-label="Mais uma pessoa" disabled={indo || e.a_mais >= maximo(c, p)} onclick={() => escolhe({ ...e!, a_mais: Math.max(minimo, e!.a_mais + 1) })}><Icone nome="mais" /></button></span>
          </div>
        {/if}
        {#if nada}<p class="apoio">É como a clínica está hoje. Escolha outro plano{maximo(c, p) ? ', ou mude as pessoas a mais' : ''}, e a conta aparece aqui.</p>
        {:else}
          {#if leu && !some}<p class="leva">Não deu para conferir o que o {p.nome} não leva. Antes de mudar, fale com a Silvea.</p>
          {:else if some?.length}<p class="leva"><b>O {p.nome} não leva:</b> {lista(some)}.{#if r?.quando && !velha}{' '}Até {noDia(r.quando)}, tudo continua. O que já foi feito fica guardado.{:else}{' '}O que já foi feito fica guardado.{/if}</p>{/if}
          <div aria-live="polite" aria-busy={velha && !erro}>
            {#if r}<dl class={{ velha }}>{#each linhasDa(r, c) as l (l.t)}<div><dt>{l.t}</dt><dd><b>{l.v}</b>{#if l.s}<small>{l.s}</small>{/if}</dd></div>{/each}</dl>
            {:else if !erro}<span class="so-leitor">Fazendo a conta.</span><Osso n={4} />{/if}
          </div>
        {/if}
        {#if erro}<div class="linha quebra" role="alert"><p class="erro cresce">{erro}</p>{#if recusou}<button type="button" class="bt" onclick={() => { fecha(); oncartao(); }}>Trocar o cartão</button>{:else if !r}<button type="button" class="bt" onclick={() => { erro = ''; refaz(true); }}>Tentar de novo</button>{/if}</div>{/if}
      {/if}
    </div>
  {/snippet}
  {#snippet pe(fecha)}
    {#if parou || !e || nada}<button class="bt" onclick={fecha}>Fechar</button>
    {:else}
      <div class="pe">
        <button class="bt tinta todo" disabled={indo || velha || !r} onclick={() => muda(fecha)}>{#if indo}<span class="girando"></span>{r?.agora && !r.quando ? 'Pagando' : 'Mudando'}{:else if r && !velha}{noBotao(r)}{:else if erro}Mudar{:else}<span class="girando"></span>Fazendo a conta{/if}</button>
        <p class="apoio">Ao mudar, você aceita os <button type="button" class="trecho" onclick={(x) => ontermos(origemDe(x))}>termos de uso</button> em nome da clínica.</p>
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  b {
    font-weight: 600;
  }
  .mais {
    gap: 14px;
  }
  .mais > :first-child {
    flex: 1;
    min-width: 0;
  }
  .mais .linha {
    gap: 6px;
  }
  .mais small,
  dd :is(b, small) {
    display: block;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .quantas {
    min-width: 3ch;
    font-variant-numeric: tabular-nums;
    text-align: center;
  }
  .leva {
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    line-height: 1.5;
  }
  dl {
    margin: 0;
    transition: opacity 160ms;
  }
  .velha {
    opacity: 0.45;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 9px 0;
    border-top: 1px solid var(--linha);
  }
  dt {
    flex: none;
    color: var(--tinta-2);
  }
  dd {
    max-width: 36ch;
    margin: 0;
    text-align: right;
  }
  .pe {
    display: grid;
    gap: 8px;
    width: 100%;
  }
  @media (pointer: coarse) {
    .trecho {
      margin-block: -13px;
      padding-block: 13px;
    }
  }
</style>
