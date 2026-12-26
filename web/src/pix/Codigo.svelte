<script lang="ts">
  import { ehErro, le, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { reais } from '../nucleo/dinheiro';
  import { aoVivo } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import Osso from '../pecas/novas/Osso.svelte';
  import type { CodigoPix } from './chave';

  /** O QR de uma conta a receber. Vira a tela para a pessoa, ou copia e manda. O dinheiro cai direto na clínica, e quando a conta fecha, por quem for, o código se recolhe e diz que caiu. */
  const { id, onsem, onveio, onpago }: { id: Id; onsem?: () => void; onveio?: (c: CodigoPix) => void; /** Fechou enquanto a tela estava aberta, ou já estava paga ao abrir. */ onpago?: (agora: boolean) => void } = $props();
  let c = $state.raw<CodigoPix | null>(null);
  let erro = $state('');
  let copiou = $state(false);
  let pago = $state(false);
  $effect(() => {
    const de = id;
    let vale = true;
    c = null;
    erro = '';
    pago = false;
    const busca = (primeira: boolean): void =>
      void le<CodigoPix>(`/caixa/${de}/pix`).then((x) => {
        if (!vale) return;
        c = x;
        if (primeira) onveio?.(x);
      }, (e: unknown) => {
        if (!vale || pago) return;
        if (ehErro(e, 'ja_entrou')) {
          pago = true;
          onpago?.(!primeira);
        } else if (!primeira) return;
        else if (ehErro(e, 'sem_pix') && onsem) onsem();
        else erro = recado(e);
      });
    busca(true);
    const para = [
      aoVivo.ouve('mudou', (d) => void ((d as Mudou).tipo === 'caixa' && (d as Mudou).id === de && busca(false))),
      aoVivo.ouve('recarregue', () => busca(false)),
    ];
    // Nem todo cargo tem o fio ao vivo. Com o banco ligado, a pergunta também o mantém atento.
    const t = setInterval(() => void (c?.sozinho && !pago && !document.hidden && busca(false)), 15_000);
    return () => {
      vale = false;
      clearInterval(t);
      para.forEach((f) => f());
    };
  });
  const copia = (): void => void navigator.clipboard.writeText(c!.codigo).then(() => (copiou = true), () => (erro = 'O navegador não deixou copiar.'));
</script>

{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if pago}<p class="caiu" role="status"><i aria-hidden="true"></i><b>{c ? `${reais(c.valor)} na conta` : 'Esta conta já foi paga'}</b>{#if c}<span>{c.nome}</span>{/if}</p>
{:else if c}
  <div class="pix">
    <svg class="sempre-claro" viewBox="-2 -2 {c.qr.lado + 4} {c.qr.lado + 4}" role="img" aria-label="QR do Pix de {reais(c.valor)} para {c.nome}" shape-rendering="crispEdges"><path d={c.qr.traco} fill="var(--tinta)" /></svg>
    <div class="ao">
      <p class="valor">{reais(c.valor)}</p>
      <p class="miudo">Vai para {c.nome}. Peça para apontar a câmera do banco.</p>
      {#if c.sozinho}<p class="espera"><i aria-hidden="true"></i>Quando cair, esta tela avisa.</p>{/if}
      <button type="button" class="bt" onclick={copia}>{copiou ? 'Copiado' : 'Copiar código'}</button>
    </div>
  </div>
{:else if !erro}<Osso n={1} alto={168} />{/if}

<style>
  .pix {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  svg {
    flex: none;
    width: 168px;
    height: 168px;
    border-radius: var(--r);
    /* Claro também na tela escura: preto no escuro nenhuma câmera lê. */
    background: var(--papel);
    /* O código se abre do meio, como a gota. */
    animation: abre 420ms var(--curva) backwards;
  }
  @keyframes abre {
    from {
      clip-path: circle(0 at 50% 50%);
    }
    to {
      clip-path: circle(75% at 50% 50%);
    }
  }
  .ao {
    display: grid;
    gap: 8px;
    justify-items: start;
  }
  .caiu {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
    padding: 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--feito-suave);
    font-size: 16px;
    animation: assenta 420ms var(--curva) backwards;
  }
  i {
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 50% 50% 50% 0;
    background: var(--cor);
    transform: rotate(135deg);
  }
  /* A gota cai no lugar do código, e a frase assenta em volta dela. */
  .caiu i {
    width: 13px;
    height: 13px;
    animation: cai 520ms var(--curva) backwards;
  }
  .espera {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .espera i {
    animation: pulsa 1.8s var(--curva) infinite;
  }
  @keyframes cai {
    from {
      opacity: 0;
      transform: translateY(-26px) rotate(135deg);
    }
  }
  @keyframes assenta {
    from {
      opacity: 0;
      transform: scale(0.96);
    }
  }
  @keyframes pulsa {
    50% {
      transform: rotate(135deg) scale(0.6);
      opacity: 0.5;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    i,
    .caiu,
    .caiu i {
      animation: none !important;
    }
  }
  @media (max-width: 460px) {
    .pix {
      flex-direction: column;
      text-align: center;
    }
    .ao {
      justify-items: center;
    }
    svg {
      width: 220px;
      height: 220px;
    }
  }
</style>
