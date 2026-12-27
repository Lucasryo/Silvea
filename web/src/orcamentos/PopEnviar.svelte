<script lang="ts">
  import { onMount } from 'svelte';
  import type { Orcamento, OrcamentoCurto } from '../dinheiro/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { cento } from '../nucleo/dinheiro';
  import { primeiro } from '../nucleo/texto';
  import Chips from '../dinheiro/Chips.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Itens from './Itens.svelte';
  import Mensagem from './Mensagem.svelte';

  /** Conferir a conta do servidor, aprovar o desconto se precisar, copiar a mensagem e dizer que mandou. Só então ele conta como enviado: nada é mandado daqui. */
  interface Props { curto: OrcamentoCurto; de: Origem; onfecha: () => void; onmudou: () => void; oncelular: (o: Orcamento, de: Origem) => void }
  const { curto, de, onfecha, onmudou, oncelular }: Props = $props();
  let o = $state.raw<Orcamento | null>(null);
  let quem = $state<string | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let papel = $state.raw<Origem | null>(null);
  async function carrega(): Promise<void> {
    erro = '';
    try {
      o = await le<Orcamento>(`/orcamentos/${curto.id}`);
      quem = o.aprovacao?.quem[0]?.id ?? null;
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void carrega());
  const pc = $derived(o && o.total ? Math.round((o.desconto * 10_000) / o.total) : 0);
  const aprova = $derived(o?.aprovacao?.quem.find((x) => x.id === quem));
  const pronta = $derived(o?.situacao === 'rascunho' ? o.mensagem : null);

  async function vai(rota: 'aprovar' | 'enviar', mais: Record<string, unknown>): Promise<boolean> {
    if (!o || indo) return false;
    const pin = rota === 'aprovar';
    indo = true;
    erro = '';
    try {
      o = await pede<Orcamento>('POST', `/orcamentos/${o.id}/${rota}`, { versao: o.versao, ...mais }, { repete: !pin });
      onmudou();
      return true;
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'passo_invalido', 'falta_aprovacao')) await carrega();
      // Com PIN, quem mostra o recado é o próprio campo.
      if (pin) throw e;
      erro = recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  async function mandei(fecha: () => void): Promise<void> {
    if (!(await vai('enviar', { como: 'mandei' }))) return;
    fecha();
    avisos.mostra(`Orçamento de ${primeiro(curto.paciente.nome)} enviado`);
  }
  async function noCelular(e: Event): Promise<void> {
    const d = origemDe(e);
    if (await vai('enviar', { como: 'celular' })) oncelular(o!, d);
  }
</script>

<Pop capa="celular" titulo={pronta ? 'A mensagem está pronta' : 'Conferir e enviar'} sub={pronta ? `Copie, mande para ${primeiro(curto.paciente.nome)} e diga aqui que mandou.` : `${curto.titulo}, para ${curto.paciente.nome}`} tipo="centro" largura={460} {de} {onfecha}>
  {#snippet children(fecha)}
    {#if o}
      <Itens {o} />
      {#if o.situacao !== 'rascunho'}<p class="aviso">{o.situacao === 'cancelado' ? 'Este orçamento foi desfeito.' : 'Este orçamento já foi enviado.'}</p>
      {:else if o.aprovacao}
        <div class="aprova sobe">
          <p><b>O desconto é de {cento(pc)}.</b> {o.aprovacao.so_quem_montou ? `Acima de ${cento(o.aprovacao.desconto_livre)} pede aprovação. Não há outra pessoa que aprove aqui, então quem montou aprova, e isso fica no histórico.` : `Acima de ${cento(o.aprovacao.desconto_livre)}, outra pessoa aprova com o PIN dela. Quem montou não aprova.`}</p>
          {#if o.aprovacao.quem.length}
            <Chips nome="Quem aprova" opcoes={o.aprovacao.quem.map((x) => ({ v: x.id, t: x.nome }))} valor={quem} onmuda={(v) => (quem = v)} />
            {#key quem}<Pin acao="Aprovar o desconto" rotulo="PIN de {primeiro(aprova?.nome ?? '')}" foco onassina={(p) => vai('aprovar', { aprovado_por: quem, aprovado_por_pin: p }).then(() => {})} />{/key}
          {:else}<p class="erro">Ninguém na clínica pode aprovar agora. Diminua o desconto ou fale com a gerência.</p>{/if}
        </div>
      {:else if pronta}
        <Mensagem texto={pronta} />
        <button class="bt todo depois" disabled={indo} onclick={() => mandei(fecha)}>Já mandei</button>
        <div class="linha quebra depois"><button class="bt cresce" disabled={indo} onclick={noCelular}>Levar para o celular</button><button class="bt cresce" onclick={(e) => (papel = origemDe(e))}>Ver no papel</button></div>
        <p class="miudo depois">Até você dizer que mandou, ele fica em Por terminar.</p>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {:else if erro}<p class="erro" role="alert">{erro}</p><button class="bt" onclick={carrega}>Tentar de novo</button>
    {:else}<p class="apoio" role="status">Conferindo a conta</p>{/if}
  {/snippet}
</Pop>
{#if papel}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo={curto.titulo} sub="Para {curto.paciente.nome}" folhas={[{ nome: 'Orçamento', caminho: `/orcamentos/${curto.id}/papel` }]} de={papel!} onfecha={() => (papel = null)} />{/await}{/if}

<style>
  .aprova {
    display: grid;
    gap: 16px;
    margin-top: 8px;
    padding: 16px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
  }
  .aprova b {
    font-weight: 600;
  }
  .aprova :global(.chips button:not([aria-checked='true'])) {
    background: var(--papel);
  }
  .aviso {
    margin-top: 8px;
    color: var(--tinta-2);
  }
  .depois {
    margin-top: 12px;
  }
  .erro {
    margin-top: 10px;
  }
</style>
