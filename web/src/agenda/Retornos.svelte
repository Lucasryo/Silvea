<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso, Id } from '../nucleo/tipos';
  import Chips from '../dinheiro/Chips.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { agenda } from './estado.svelte';
  import { marcaRetorno, type Retorno } from './retorno';

  /** Quem precisa voltar e ainda não marcou: o pedido de quem atendeu chega aqui, e some quando o horário nasce. */
  const { so = null }: { so?: Id | null } = $props();
  let itens = $state.raw<Retorno[]>([]);
  let todos = $state(false);
  let pop = $state.raw<{ r: Retorno; de: Origem } | null>(null);
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  let vez = 0;
  /** A última leitura chegou inteira e nenhuma está a caminho: só assim dá para dizer que um aviso não muda a lista. */
  let certa = false;
  let tarde: ReturnType<typeof setTimeout> | undefined;
  function busca(): void {
    const v = ++vez;
    certa = false;
    clearTimeout(tarde);
    tarde = undefined;
    le<{ itens: Retorno[] }>(`/agenda/retornos${so ? `?profissional_id=${so}` : ''}`).then((r) => {
      if (v !== vez) return;
      itens = r.itens;
      certa = true;
    }, () => {});
  }
  /**
   * A regra é a de `retornos.rs`: entra quem terminou, e volta quem perdeu o horário que o tirava daqui, porque desmarcou,
   * faltou ou ele mudou de hora ou de profissional. Só sai quem já está. Marcar, confirmar, chegar e atender são quase
   * todos os avisos do dia, e não mudam nada. Sem saber como o horário estava antes, relê.
   */
  function muda(c: Compromisso): boolean {
    if (!certa || !(c.versao === 1 || agenda.parado(c))) return true;
    if (so && c.profissional_id !== so) return false;
    return ['finalizado', 'cancelado', 'faltou'].includes(c.situacao) || itens.some((r) => r.paciente.id === c.paciente.id && r.profissional_id === c.profissional_id);
  }
  function avisou(c: Compromisso): void {
    if (muda(c)) logo(500 + Math.random() * 700);
    // O que muda sem aviso, como a virada do dia, chega na leitura de garantia: uma só, sem pressa.
    else tarde ??= setTimeout(busca, 900_000 + Math.random() * 90_000);
  }
  let t: ReturnType<typeof setTimeout> | undefined;
  /** O que foi feito aqui volta duas vezes, na resposta e no aviso ao vivo: a mesma busca, que ainda não saiu, serve aos dois. */
  let daqui = false;
  function logo(ms: number, meu = false): void {
    if (daqui && !meu) return;
    clearTimeout(t);
    daqui = meu;
    t = setTimeout(() => {
      daqui = false;
      busca();
    }, ms);
  }
  $effect(() => {
    busca();
    const soltas = [aoVivo.ouve('compromisso', (d) => avisou(d as Compromisso)), aoVivo.ouve('recarregue', busca)];
    return () => {
      clearTimeout(t);
      clearTimeout(tarde);
      tarde = undefined;
      daqui = false;
      soltas.forEach((s) => s());
    };
  });
  let vista = passos.vez;
  $effect(() => {
    if (passos.vez === vista) return;
    vista = passos.vez;
    logo(300, true);
  });
  const deHoje = (r: Retorno): boolean => partes(r.atendido_em, sessao.fuso).dia === sessao.hoje;
  /** Quem acabou de sair da sala vem primeiro: ainda está na clínica para marcar. */
  const lista = $derived([...itens.filter(deHoje), ...itens.filter((r) => !deHoje(r))]);
  const quando = (r: Retorno): string => (r.atrasado_dias ? `Era para voltar até ${diaCurto(r.retorno_em)}, há ${plural(r.atrasado_dias, 'dia', 'dias')}` : `Voltar até ${diaCurto(r.retorno_em)}`);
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
          <button class="bt" aria-label="Marcar o retorno de {r.paciente.nome}" onclick={() => marcaRetorno(r)}>Marcar</button>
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
