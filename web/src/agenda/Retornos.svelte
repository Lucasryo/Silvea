<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Id, Instante } from '../nucleo/tipos';
  import Chips from '../dinheiro/Chips.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { agenda } from './estado.svelte';

  /** Quem precisa voltar e ainda não marcou: o pedido de quem atendeu chega aqui, e some quando o horário nasce. */
  interface Retorno { id: Id; paciente: { id: Id; nome: string }; profissional_id: Id; tipo_id: Id; atendido_em: Instante; retorno_em: Dia; atrasado_dias: number; versao: number }
  const { so = null }: { so?: Id | null } = $props();
  let itens = $state.raw<Retorno[]>([]);
  let todos = $state(false);
  let pop = $state.raw<{ r: Retorno; de: Origem } | null>(null);
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  const busca = (): void => void le<{ itens: Retorno[] }>(`/agenda/retornos${so ? `?profissional_id=${so}` : ''}`).then((r) => (itens = r.itens), () => {});
  $effect(() => {
    void passos.vez;
    busca();
    let t: ReturnType<typeof setTimeout>;
    const soltas = [aoVivo.ouve('compromisso', () => { clearTimeout(t); t = setTimeout(busca, 500 + Math.random() * 700); }), aoVivo.ouve('recarregue', busca)];
    return () => {
      clearTimeout(t);
      soltas.forEach((s) => s());
    };
  });
  const deHoje = (r: Retorno): boolean => partes(r.atendido_em, sessao.fuso).dia === sessao.hoje;
  /** Quem acabou de sair da sala vem primeiro: ainda está na clínica para marcar. */
  const lista = $derived([...itens.filter(deHoje), ...itens.filter((r) => !deHoje(r))]);
  const quando = (r: Retorno): string => (r.atrasado_dias ? `Era para voltar até ${diaCurto(r.retorno_em)}, há ${plural(r.atrasado_dias, 'dia', 'dias')}` : `Voltar até ${diaCurto(r.retorno_em)}`);
  function marca(r: Retorno): void {
    const tipo = agenda.tipos.find((t) => /retorno/i.test(t.nome))?.id ?? r.tipo_id;
    pedidos.marcar = { paciente: { id: r.paciente.id, nome: r.paciente.nome }, tipo_id: tipo, desde: r.retorno_em < sessao.hoje ? sessao.hoje : r.retorno_em };
    rota.vai('/agenda');
  }
  async function dispensa(e: SubmitEvent, r: Retorno, fecha: () => void): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = '';
    try {
      await pede('POST', `/agenda/compromissos/${r.id}/retorno`, { versao: r.versao, dispensa: motivo.trim() });
      itens = itens.filter((x) => x.id !== r.id);
      fecha();
      avisos.mostra(`${r.paciente.nome} saiu dos retornos`);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

{#if lista.length}
  <section class="cartao sobe" aria-labelledby="t-ret">
    <header><h2 id="t-ret">Retornos para marcar</h2></header>
    <ul>
      {#each todos ? lista : lista.slice(0, 5) as r, i (r.id)}
        <li class="sobe" style:--i={Math.min(i, 8)}>
          <div class="cresce"><b><Pessoa id={r.paciente.id} nome={r.paciente.nome} /></b><small class={{ tarde: r.atrasado_dias }}>{quando(r)}{so ? '' : `, com ${agenda.prof(r.profissional_id)?.curto ?? 'quem atendeu'}`}{deHoje(r) ? `. Saiu da ${pal.ato} hoje` : ''}</small></div>
          <button class="bt solto depois" aria-label="{r.paciente.nome} não precisa voltar" onclick={(e) => { motivo = ''; erro = ''; pop = { r, de: origemDe(e) }; }}>Não precisa</button>
          <button class="bt" aria-label="Marcar o retorno de {r.paciente.nome}" onclick={() => marca(r)}>Marcar</button>
        </li>
      {/each}
    </ul>
    {#if lista.length > 5 && !todos}<button class="mais" onclick={() => (todos = true)}>Mostrar os outros {lista.length - 5}</button>{/if}
  </section>
{/if}
{#if pop}{const x = $derived(pop)}
  <Pop titulo="Não precisa voltar?" sub={x.r.paciente.nome} de={x.de} largura={380} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <form class="pilha" onsubmit={(e) => dispensa(e, x.r, fecha)}>
        <label class="campo"><span>Por quê</span><input class="entrada" data-foco bind:value={motivo} maxlength="300" /></label>
        <Chips nome="Por quê" mostra={false} opcoes={['Já resolveu', 'Vai em outro lugar', 'Não quer marcar'].map((t) => ({ v: t, t }))} valor={motivo} onmuda={(v) => (motivo = v)} />
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={motivo.trim().length < 3 || indo}>Tirar da lista</button>
      </form>
    {/snippet}
  </Pop>
{/if}

<style>
  section {
    overflow: hidden;
  }
  header {
    padding: 14px 16px 10px;
  }
  h2 {
    font-size: 16px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 54px;
    padding: 8px 14px 8px 16px;
    border-top: 1px solid var(--linha);
  }
  .cresce {
    min-width: 0;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .tarde {
    color: var(--atencao);
  }
  .mais {
    width: 100%;
    min-height: var(--alvo-g);
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
  }
  /* No bolso, os botões descem: do lado, eles espremiam o texto numa coluna de duas palavras. */
  @media (max-width: 440px) {
    li {
      flex-wrap: wrap;
      justify-content: flex-end;
    }
    li > .cresce {
      flex-basis: 100%;
    }
  }
  @media (hover: hover) {
    .depois {
      opacity: 0;
    }
    li:hover .depois,
    li:focus-within .depois {
      opacity: 1;
    }
  }
</style>
