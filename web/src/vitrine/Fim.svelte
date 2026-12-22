<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { hora } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { dia } from './dia.svelte';
  import { EQUIPE } from './regra';

  /** O fechamento conta o que o visitante fez de verdade nesta página, e cada passo volta daqui também. */
  const entrou = $derived(86_000 + (dia.pago ? 32_000 : 0) + (dia.conferido ? 78_900 + (dia.pago ? 0 : 32_000) : 0));
  const lista = $derived([...dia.feitos].reverse());
  const porQuem = $derived(EQUIPE.map((q) => ({ ...q, n: dia.horarios.filter((h) => h.prof === q.id).length })));
</script>

<div class="fecho">
  <dl>
    <div><dt>Atendimentos</dt><dd>{dia.horarios.length}</dd><p>{#each porQuem as q (q.id)}<span><i style:background={q.cor}></i>{q.nome.split(' ')[1]} {q.n}</span>{/each}</p></div>
    <div><dt>Entrou no caixa</dt><dd><small>R$</small>{reais(entrou).replace(/[^\d.,]/g, '')}</dd><p>{dia.conferido ? 'Igual ao extrato do banco' : 'Falta conferir com o extrato'}</p></div>
  </dl>
  <div class="passos">
    <h3>O que você fez hoje</h3>
    {#if lista.length}
      <ol>
        {#each lista as f (f.n)}
          <li class={{ desfeito: f.desfeito }}><time>{hora(f.min)}</time><span>{f.texto}</span><button onclick={() => (f.desfeito ? dia.refaz(f.n) : dia.desfaz(f.n))}>{f.desfeito ? 'Refazer' : 'Desfazer'}</button></li>
        {/each}
      </ol>
      <p class="resumo" role="status">{dia.vivos.length ? `${plural(dia.vivos.length, 'passo valendo', 'passos valendo')}. Desfaça um e veja o dia mudar lá em cima.` : 'Tudo voltou a ser como era às 07:40.'}</p>
    {:else}
      <p class="resumo">Nada ainda. Puxe a Nair para outro horário ou receba a consulta dela, e o passo aparece aqui com o Desfazer ao lado.</p>
      <p><a href="#agenda">Voltar às 08:00</a></p>
    {/if}
  </div>
</div>

<style>
  .fecho {
    display: grid;
    grid-template-columns: minmax(0, 0.8fr) minmax(0, 1.2fr);
    gap: 24px 48px;
    align-items: start;
  }
  dl {
    display: grid;
    gap: 28px;
  }
  dt,
  dl p,
  .resumo {
    color: #c9cacd;
    font-size: 14px;
  }
  dd {
    margin: 2px 0 4px;
    font-size: 44px;
    font-weight: 600;
    letter-spacing: -0.045em;
    line-height: 1.1;
  }
  dd small {
    margin-right: 6px;
    color: #a9abb0;
    font-size: 0.6em;
    font-weight: 500;
  }
  dl span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-right: 14px;
  }
  i {
    width: 3px;
    height: 13px;
    border-radius: 2px;
    filter: brightness(1.5);
  }
  h3 {
    margin-bottom: 8px;
    font-size: 15px;
  }
  ol {
    max-height: 372px;
    margin-bottom: 12px;
    overflow: auto;
    border-top: 1px solid rgb(255 255 255 / 0.16);
  }
  li {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 52px;
    border-bottom: 1px solid rgb(255 255 255 / 0.16);
    animation: surge 220ms backwards;
  }
  li span {
    flex: 1;
    transition: opacity 200ms;
  }
  time {
    color: #a9abb0;
    font-size: 13px;
  }
  .desfeito span {
    opacity: 0.6;
    text-decoration: line-through;
  }
  button {
    min-height: max(36px, var(--alvo));
    padding: 0 12px;
    border: 1px solid rgb(255 255 255 / 0.28);
    border-radius: var(--r);
    font-weight: 550;
  }
  button:hover {
    background: rgb(255 255 255 / 0.1);
  }
  a {
    display: inline-block;
    margin-top: 12px;
    font-weight: 550;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  @media (max-width: 760px) {
    .fecho {
      grid-template-columns: 1fr;
    }
    dl {
      grid-template-columns: 1fr 1fr;
      gap: 16px;
    }
    dd {
      font-size: 32px;
    }
    dl span {
      display: flex;
    }
  }
</style>
