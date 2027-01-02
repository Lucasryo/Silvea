<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { combinado } from './regra';
  import type { LinhaDele } from './tipos';

  /** O caminho de uma linha do extrato: do dia do atendimento até o dinheiro entrar. */
  const { l, de, onfecha }: { l: LinhaDele; de: Origem; onfecha: () => void } = $props();
  const passos = $derived([
    { t: 'Atendimento', s: `${diaCheio(l.dia)}, com ${l.profissional}`, ok: true },
    // Pago sem envio anotado: dizer "por enviar" mandaria alguém cobrar de novo.
    ...(l.enviada_em || l.situacao === 'feito' || l.situacao === 'enviado' ? [{ t: l.enviada_em ? 'Enviado' : 'Por enviar', s: [l.enviada_em && diaCheio(l.enviada_em), l.protocolo && `protocolo ${l.protocolo}`].filter(Boolean).join(', '), ok: Boolean(l.enviada_em) }] : []),
    l.situacao === 'negado'
      ? { t: 'Negado', s: `${reais(l.negado)} não vieram`, ok: true, ruim: true }
      : l.situacao === 'pago'
        ? { t: `Entrou ${reais(l.recebido)}`, s: [l.recebido_em && diaCheio(l.recebido_em), l.negado > 0 && `faltaram ${reais(l.negado)}`].filter(Boolean).join(', '), ok: true, ruim: l.negado > 0 }
        : { t: 'Pagamento', s: l.paga_ate ? `${l.paga_ate < sessao.hoje ? 'Era para vir até' : 'Pagam até'} ${diaCurto(l.paga_ate)}` : '', ok: false, ruim: Boolean(l.paga_ate && l.paga_ate < sessao.hoje) },
  ]);
</script>

<Pop titulo={l.paciente.nome} sub="{l.servico}, {combinado(l.valor)}" {de} largura={380} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <ol>{#each passos as p, i (i)}<li class={{ ok: p.ok, ruim: p.ruim }} style:--i={i}><b>{p.t}</b>{#if p.s}<small>{p.s}</small>{/if}</li>{/each}</ol>
      {#if l.senha}<p class="apoio">Senha {l.senha}</p>{/if}
      {#if sessao.pode('VerFichaPaciente')}<button class="bt todo" onclick={() => { fecha(); rota.vai(`/pacientes/${l.paciente.id}`); }}>Abrir a ficha {pal.bicho ? 'do animal' : ''}</button>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  li {
    position: relative;
    padding: 0 0 16px 24px;
  }
  li:last-child {
    padding-bottom: 2px;
  }
  li::before,
  li::after {
    position: absolute;
    content: '';
  }
  li::before {
    top: 6px;
    left: 2px;
    width: 10px;
    height: 10px;
    border: 2px solid var(--linha-forte);
    border-radius: 50%;
    background: var(--papel);
  }
  li::after {
    top: 19px;
    bottom: -3px;
    left: 6px;
    width: 2px;
    background: var(--linha-forte);
    transform-origin: 50% 0;
  }
  li:last-child::after {
    display: none;
  }
  .ok::before {
    border-color: var(--cor);
    background: var(--cor);
  }
  .ok:has(+ .ok)::after {
    background: var(--cor);
    animation: desce 380ms var(--curva) backwards;
    animation-delay: calc(120ms + var(--i) * 160ms);
  }
  .ruim.ok::before {
    border-color: var(--critico);
    background: var(--critico);
  }
  @keyframes desce {
    from {
      transform: scaleY(0);
    }
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ruim small {
    color: var(--critico);
  }
</style>
