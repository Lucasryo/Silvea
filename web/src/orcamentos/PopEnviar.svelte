<script lang="ts">
  import { onMount } from 'svelte';
  import type { Orcamento, OrcamentoCurto } from '../dinheiro/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { cento } from '../nucleo/dinheiro';
  import { primeiro } from '../nucleo/texto';
  import Chips from '../dinheiro/Chips.svelte';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Itens from './Itens.svelte';
  import Mensagem from './Mensagem.svelte';

  /** Conferir a conta do servidor, aprovar o desconto se precisar, e sair com a mensagem pronta. Nada é mandado daqui. */
  interface Props { curto: OrcamentoCurto; de: Origem; onfecha: () => void; onmudou: () => void; oncelular: (o: Orcamento, de: Origem) => void }
  const { curto, de, onfecha, onmudou, oncelular }: Props = $props();
  let o = $state.raw<Orcamento | null>(null);
  let mensagem = $state('');
  let quem = $state<string | null>(null);
  let erro = $state('');
  let indo = $state(false);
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

  async function envia(pin?: string): Promise<void> {
    if (!o || indo) return;
    indo = true;
    erro = '';
    try {
      const { mensagem: m, ...novo } = await pede<Orcamento & { mensagem: string }>('POST', `/orcamentos/${o.id}/enviar`, { versao: o.versao, ...(pin && { aprovado_por: quem, aprovado_por_pin: pin }) }, { repete: !pin });
      o = novo;
      mensagem = m;
      onmudou();
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'passo_invalido', 'falta_aprovacao')) await carrega();
      // Com PIN, quem mostra o recado é o próprio campo.
      if (pin) throw e;
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

<Pop titulo={mensagem ? 'A mensagem está pronta' : 'Conferir e enviar'} sub={mensagem ? `Copie e mande para ${primeiro(curto.paciente.nome)}. O sistema não manda nada sozinho.` : `${curto.titulo}, para ${curto.paciente.nome}`} tipo="centro" largura={460} {de} {onfecha}>
  {#snippet children(fecha)}
    {#if mensagem && o}
      {const x = $derived(o)}
      <Mensagem texto={mensagem} />
      <div class="linha quebra depois"><button class="bt cresce" onclick={(e) => { const alvo = e.currentTarget.getBoundingClientRect(); oncelular(x, { x: alvo.x, y: alvo.y, w: alvo.width, h: alvo.height }); }}><Icone nome="celular" t={18} />Levar para o celular</button><button class="bt solto" onclick={fecha}>Pronto</button></div>
    {:else if o}
      <Itens {o} />
      {#if o.situacao !== 'rascunho'}<p class="aviso">Este orçamento já foi enviado.</p>
      {:else if o.aprovacao}
        <div class="aprova sobe">
          <p><b>O desconto é de {cento(pc)}.</b> Acima de {cento(o.aprovacao.desconto_livre)}, outra pessoa aprova com o PIN dela.</p>
          {#if o.aprovacao.quem.length}
            <Chips nome="Quem aprova" opcoes={o.aprovacao.quem.map((x) => ({ v: x.id, t: x.nome }))} valor={quem} onmuda={(v) => (quem = v)} />
            {#key quem}<Pin acao="Aprovar e enviar" rotulo="PIN de {primeiro(aprova?.nome ?? '')}" foco onassina={(p) => envia(p)} />{/key}
          {:else}<p class="erro">Ninguém na clínica pode aprovar agora. Diminua o desconto ou fale com a gerência.</p>{/if}
        </div>
      {:else}<button class="bt tinta todo" data-foco disabled={indo} onclick={() => envia()}>Está certo, preparar a mensagem</button>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {:else if erro}<p class="erro" role="alert">{erro}</p><button class="bt" onclick={carrega}>Tentar de novo</button>
    {:else}<p class="apoio" role="status">Conferindo a conta</p>{/if}
  {/snippet}
</Pop>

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
    background: #fff;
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
