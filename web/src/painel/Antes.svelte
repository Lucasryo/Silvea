<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { conteudo } from '../atendimento/evolucao';
  import { porQueVeio } from '../atendimento/contou';
  import { antesDesta, leAnterior, linhaDe } from '../atendimento/linha';
  import PopUltima from '../atendimento/PopUltima.svelte';
  import { le } from '../nucleo/api';
  import { naoTem } from '../atendimento/alergia';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, diaLongo, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Alergia, Perguntada, Atendimento, Compromisso, PassoDaLinha, RespostasDele } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';

  /** O que ler no minuto antes de a porta abrir. Só de quem já chegou: ficha aberta deixa registro, e ninguém abre à toa. */
  const { meu }: { meu: string } = $props();
  const chegou = (c: Compromisso): string => c.chegou_em ?? c.inicio;
  const c = $derived(agenda.doDia(sessao.hoje).filter((x) => x.profissional_id === meu && x.situacao === 'chegou').sort((a, b) => (chegou(a) < chegou(b) ? -1 : 1))[0]);
  const id = $derived(c?.id);

  interface Lido { alergias: Alergia[] | null; perguntada: Perguntada | null; passos: PassoDaLinha[]; ultima: Atendimento | null; contou: RespostasDele | null; falhou: boolean }
  let lido = $state.raw<Lido | null>(null);
  $effect(() => {
    if (!id) return;
    const h = id, p = agenda.doDia(sessao.hoje).find((x) => x.id === h)?.paciente.id;
    if (!p) return;
    lido = null;
    let falhou = false;
    const ou = <T, R>(q: Promise<T>, r: R): Promise<T | R> => q.catch(() => ((falhou = true), r));
    void Promise.all([
      ou(le<{ itens: Alergia[]; perguntada?: Perguntada | null }>(`/pacientes/${p}/alergias`), null),
      ou(linhaDe(p).then(async (l) => {
        const passos = antesDesta(l);
        return { passos, ultima: passos[0] ? await leAnterior(passos[0]) : null };
      }), { passos: [], ultima: null }),
      ou(le<RespostasDele>(`/preconsultas/${h}`), null),
    ]).then(([alergias, l, contou]) => id === h && (lido = { alergias: alergias?.itens ?? null, perguntada: alergias?.perguntada ?? null, ...l, contou, falhou }));
  });
  const nome = $derived(primeiro(c?.paciente.nome ?? ''));
  const r = $derived(lido?.contou?.respostas ?? null);
  /** Alergia que a pessoa contou no celular e que ainda não está registrada aqui. */
  const novas = $derived(r?.alergia === 'sim' ? (r.alergias ?? []).filter((n) => !lido?.alergias?.some((a) => a.substancia.toLowerCase() === n.substancia.toLowerCase())) : []);
  const u = $derived(lido?.ultima ? conteudo(lido.ultima.texto) : null);
  const quando = (q: string): string => { const d = partes(q, sessao.fuso).dia; return d === sessao.hoje ? `às ${horaDe(q, sessao.fuso)}` : `${diaFalado(d, sessao.hoje).toLowerCase()}, às ${horaDe(q, sessao.fuso)}`; };
  let ver = $state.raw<Origem | null>(null);
</script>

{#if c && lido}
  <section class="cartao sobe" aria-label="Antes de {nome} entrar">
    <header><h2>Antes de {nome} entrar</h2>{#if lido.passos.length}<button class="bt solto" onclick={(e) => (ver = origemDe(e))}>{lido.passos.length === 1 ? `Ler a ${pal.ato}` : 'Ler as anteriores'}</button>{/if}</header>
    <dl>
      <div class={{ critico: lido.alergias?.length }}>
        <dt>Alergia</dt>
        <dd>
          {#if lido.alergias === null}Não deu para ver. Confira na ficha.
          {:else if lido.alergias.length}<b><Icone nome="alerta" />{lido.alergias.map((a) => a.substancia + (a.reacao ? `, ${a.reacao.toLowerCase()}` : '')).join('. ')}</b>
          {:else if lido.perguntada}Diz não ter <small>{naoTem(lido.perguntada)}</small>
          {:else}Nenhuma registrada{/if}
          {#if novas.length}<small>Contou no celular: {novas.map((n) => n.substancia).join(', ')}. Falta registrar.</small>{/if}
        </dd>
      </div>
      {#if r}
        <div><dt>Por que veio</dt><dd><b>{porQueVeio(lido.contou)}</b>{#if r.conta}<q>{r.conta}</q>{/if}{#if lido.contou?.enviada_em}<small>Contou no celular {quando(lido.contou.enviada_em)}</small>{/if}</dd></div>
        {#if r.sem_remedio || r.remedios?.length}<div><dt>Toma</dt><dd>{r.sem_remedio ? 'Nenhum remédio, segundo a pessoa' : r.remedios!.join(', ')}</dd></div>{/if}
      {/if}
      {#if lido.ultima && u}
        <div>
          <dt>Última vez</dt>
          <dd><b>{alta(diaLongo(partes(lido.ultima.comecou_em, sessao.fuso).dia))}, com {lido.ultima.profissional.nome}</b>{#if u.queixa}<span>{u.queixa}</span>{/if}{#if u.conduta}<span>{u.conduta}</span>{/if}{#if lido.passos[0]?.tipo === 'trazido'}<small>Do sistema antigo</small>{/if}</dd>
        </div>
      {:else if !lido.falhou}<div><dt>Última vez</dt><dd>É a primeira {pal.ato} aqui</dd></div>{/if}
    </dl>
    {#if lido.falhou}<p class="apoio">Uma parte não chegou. Abra a ficha para ver tudo.</p>{/if}
  </section>
  {#if ver}<PopUltima nome={c?.paciente.nome ?? ''} passos={lido.passos} de={ver} leitura onfecha={() => (ver = null)} onpuxa={() => {}} onmarcas={() => {}} />{/if}
{/if}

<style>
  section {
    padding: 18px 24px 8px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 4px;
  }
  h2 {
    font-size: 16px;
  }
  dl {
    margin: 0;
  }
  dl > div {
    display: grid;
    grid-template-columns: 104px minmax(0, 1fr);
    gap: 16px;
    padding: 12px 0;
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-3);
    font-size: 13px;
    line-height: 20px;
  }
  dd {
    display: grid;
    gap: 4px;
    margin: 0;
    line-height: 20px;
    text-wrap: pretty;
  }
  dd b {
    font-weight: 600;
  }
  dd span,
  q {
    color: var(--tinta-2);
    max-width: 68ch;
  }
  q {
    quotes: '“' '”';
  }
  dd small {
    color: var(--tinta-3);
  }
  .critico b {
    display: flex;
    gap: 6px;
    color: var(--critico);
  }
  @media (max-width: 560px) {
    section {
      padding-inline: 16px;
    }
    dl > div {
      grid-template-columns: minmax(0, 1fr);
      gap: 2px;
    }
  }
</style>
