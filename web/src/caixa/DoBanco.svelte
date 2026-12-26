<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { quandoFoi } from '../ligacoes/tipos';
  import { plural } from '../nucleo/texto';
  import { venceEm, type DoBanco, type PixEstranho } from '../pix/chave';

  /** O que o banco contou e não bateu com a conta, e o aviso de quando ele para de contar. Com tudo certo, não aparece. */
  const { onacha }: { onacha: (p: PixEstranho) => void } = $props();
  let v = $state.raw<DoBanco | null>(null);
  let indo = $state<string | null>(null);
  const busca = (): void => void le<DoBanco>('/pix/conferir').then((x) => (v = x), () => {});
  onMount(() => {
    busca();
    return vigia(['caixa'], busca);
  });
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  const vence = $derived(venceEm(v?.certificado_ate ?? null, sessao.agora));
  const muda = $derived(sessao.pode('ConfigurarFaturamento'));
  const diz = (p: PixEstranho): string =>
    ({
      valor: `A conta era ${reais(p.era)}, e ela continua aberta.`,
      ja_paga: 'A conta já estava paga. Pode ter sido pago duas vezes.',
      cancelada: 'A conta tinha sido cancelada.',
      devolvido: 'O banco já devolveu este Pix a quem pagou.',
      mes_fechado: 'O mês desta conta já estava fechado.',
    })[p.porque];
  async function confere(p: PixEstranho): Promise<void> {
    indo = p.id;
    try {
      await pede('POST', `/pix/conferir/${p.id}`, { versao: p.versao }, { repete: true });
      avisos.mostra('Pix conferido.');
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = null;
    busca();
  }
</script>

{#if v?.parou}<p class="parou sobe" role="status"><b>O banco parou de avisar.</b> {v.parou} Confira o Pix no aplicativo do banco até voltar.{#if muda}{' '}<a href="/clinica?em=banco" {@attach liga}>Ver a ligação</a>{/if}</p>
{:else if vence !== null}<p class="parou sobe" role="status"><b>{vence ? `O certificado do banco vence em ${plural(vence, 'dia', 'dias')}.` : 'O certificado do banco venceu.'}</b> Sem ele o Pix volta a esperar alguém confirmar.{#if muda}{' '}<a href="/clinica?em=banco" {@attach liga}>Trocar</a>{/if}</p>{/if}
{#if v?.itens.length}
  <section class="sobe" aria-labelledby="t-estranhos">
    <h2 id="t-estranhos">{plural(v.itens.length, 'Pix caiu e não bateu', 'Pix caíram e não bateram')} com a conta</h2>
    <ul>{#each v.itens as p (p.id)}
      <li><span class="cresce"><b>{reais(p.valor)}, de {p.paciente?.nome ?? p.descricao}</b><small>{diz(p)} Caiu {quando(p.entrou_em)}.</small></span>
        <span class="linha"><button class="bt solto" onclick={() => onacha(p)}>Achar a conta</button>{#if sessao.pode('EditarFinanceiro')}<button class="bt" disabled={indo === p.id} aria-label="Já conferi: {reais(p.valor)}, {p.paciente?.nome ?? p.descricao}" onclick={() => confere(p)}>Já conferi</button>{/if}</span></li>
    {/each}</ul>
  </section>
{/if}

<style>
  .parou {
    margin-bottom: 14px;
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  a {
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  .parou b {
    color: var(--atencao);
  }
  section {
    margin-bottom: 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
    overflow: hidden;
  }
  h2 {
    padding: 12px 16px;
    font-size: 15px;
    font-weight: 600;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
    padding: 10px 16px;
    border-top: 1px solid var(--linha);
  }
  .cresce {
    min-width: min(100%, 240px);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
