<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { conteudo } from '../atendimento/evolucao';
  import { porQueVeio } from '../atendimento/contou';
  import { alergiasDe, consultasDe, leAnterior } from '../atendimento/linha';
  import PopUltima from '../atendimento/PopUltima.svelte';
  import { Fonte } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { estaEscrita, naoTem, semAlergia } from '../atendimento/alergia';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, diaLongo, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Atendimento, Compromisso, PassoDaLinha, RespostasDele } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';

  /** O que ler no minuto antes de a porta abrir. Só de quem já chegou: ficha aberta deixa registro, e ninguém abre à toa. */
  const { meu }: { meu: string } = $props();
  const chegou = (c: Compromisso): string => c.chegou_em ?? c.inicio;
  const c = $derived(agenda.doDia(sessao.hoje).filter((x) => x.profissional_id === meu && x.situacao === 'chegou').sort((a, b) => (chegou(a) < chegou(b) ? -1 : 1))[0]);
  const id = $derived(c?.id);

  const p = $derived(c?.paciente.id);
  /** Uma leitura por pessoa que chega. Outra pessoa na vez, outra leitura: resposta atrasada da anterior não entra aqui. */
  const lido = $derived.by(() => {
    if (!id || !p) return null;
    const h = id, q = p;
    const antes: Fonte<{ passos: PassoDaLinha[]; ultima: Atendimento | null }> = new Fonte(async () => {
      const passos = await consultasDe(q), ja = antes.dado?.ultima;
      // Consulta encerrada não muda: a mesma não se lê duas vezes.
      return { passos, ultima: !passos[0] ? null : ja?.id === passos[0].id ? ja : await leAnterior(passos[0]) };
    });
    return { paciente: q, antes, alergias: new Fonte(() => alergiasDe(q)), contou: new Fonte(() => le<RespostasDele>(`/preconsultas/${h}`)) };
  });
  $effect(() => {
    const l = lido;
    if (!l) return;
    let t: ReturnType<typeof setTimeout> | undefined, historia = true;
    const busca = (): void => {
      t = undefined;
      void l.alergias.busca();
      void l.contou.busca();
      if (historia) void l.antes.busca();
      historia = false;
    };
    // Junta avisos seguidos e sorteia a espera: a equipe toda ouve junto.
    const logo = (tudo: boolean): void => {
      historia ||= tudo;
      t ??= setTimeout(busca, 200 + Math.random() * 500);
    };
    busca();
    const soltas = [
      // Registrar alergia e responder no celular nem sempre avisam: qualquer passo do dia confere os dois. O histórico, só o desta pessoa.
      aoVivo.ouve('compromisso', (d) => logo((d as Compromisso).paciente.id === l.paciente)),
      aoVivo.ouve('mudou', (d) => void ((d as Mudou).tipo === 'aviso' && logo(false))),
      // Este não diz de quem é.
      aoVivo.ouve('atendimento', () => logo(true)),
      aoVivo.ouve('recarregue', () => logo(true)),
    ];
    return () => {
      clearTimeout(t);
      soltas.forEach((s) => s());
    };
  });
  const partesDele = $derived(lido ? [lido.alergias, lido.contou, lido.antes] : []);
  const pronto = $derived(partesDele.length > 0 && partesDele.every((x) => x.dado || x.erro));
  const falhou = $derived(partesDele.some((x) => x.erro));
  /** Sem conseguir conferir, a que já se sabia continua, mas "nenhuma" não se afirma. */
  const alergias = $derived(lido?.alergias.erro && !lido.alergias.dado?.itens.length ? null : (lido?.alergias.dado?.itens ?? null));
  const passos = $derived(lido?.antes.dado?.passos ?? []);
  const ultima = $derived(lido?.antes.dado?.ultima ?? null);
  const contou = $derived(lido?.contou.dado ?? null);
  const nome = $derived(primeiro(c?.paciente.nome ?? ''));
  const r = $derived(contou?.respostas ?? null);
  /** Alergia que a pessoa contou no celular e que ainda não está registrada aqui. */
  const novas = $derived(r?.alergia === 'sim' ? (r.alergias ?? []).filter((n) => !alergias?.some((a) => a.substancia.toLowerCase() === n.substancia.toLowerCase())) : []);
  const fora = $derived(lido?.alergias.dado?.escritas ?? []);
  const u = $derived(ultima ? conteudo(ultima.texto) : null);
  const quando = (q: string): string => { const d = partes(q, sessao.fuso).dia; return d === sessao.hoje ? `às ${horaDe(q, sessao.fuso)}` : `${diaFalado(d, sessao.hoje).toLowerCase()}, às ${horaDe(q, sessao.fuso)}`; };
  let ver = $state.raw<Origem | null>(null);
</script>

{#if c && pronto}
  <section class="cartao sobe" aria-label="Antes de {nome} entrar">
    <header><h2>Antes de {nome} entrar</h2>{#if passos.length}<button class="bt solto" onclick={(e) => (ver = origemDe(e))}>{passos.length === 1 ? `Ler a ${pal.ato}` : 'Ler as anteriores'}</button>{/if}</header>
    <dl>
      <div class={{ critico: alergias?.length }}>
        <dt>Alergia</dt>
        <dd>
          {#if alergias === null}Não deu para ver. Confira na ficha.
          {:else if alergias.length}<b><Icone nome="alerta" />{alergias.map((a) => a.substancia + (a.reacao ? `, ${a.reacao.toLowerCase()}` : '')).join('. ')}</b>
          {:else if lido?.alergias.dado?.perguntada}{semAlergia(lido.alergias.dado.perguntada, novas.length + fora.length > 0)} <small>{naoTem(lido.alergias.dado.perguntada)}</small>
          {:else}{semAlergia(null, novas.length + fora.length > 0, lido?.alergias.dado?.negada_no_texto)}{/if}
          {#each fora as x (x.substancia)}<small>{estaEscrita(x)}. Falta conferir.</small>{/each}
          {#if novas.length}<small>Contou no celular: {novas.map((n) => n.substancia).join(', ')}. Falta registrar.</small>{/if}
        </dd>
      </div>
      {#if r}
        <div><dt>Por que veio</dt><dd><b>{porQueVeio(contou)}</b>{#if r.conta}<q>{r.conta}</q>{/if}{#if contou?.enviada_em}<small>Contou no celular {quando(contou.enviada_em)}</small>{/if}</dd></div>
        {#if r.sem_remedio || r.remedios?.length}<div><dt>Toma</dt><dd>{r.sem_remedio ? 'Nenhum remédio, segundo a pessoa' : r.remedios!.join(', ')}</dd></div>{/if}
      {/if}
      {#if ultima && u}
        <div>
          <dt>Última vez</dt>
          <dd><b>{alta(diaLongo(partes(ultima.comecou_em, sessao.fuso).dia))}, com {ultima.profissional.nome}</b>{#if u.queixa}<span>{u.queixa}</span>{/if}{#if u.conduta}<span>{u.conduta}</span>{/if}{#if passos[0]?.tipo === 'trazido'}<small>Do sistema antigo</small>{/if}</dd>
        </div>
      {:else if !falhou}<div><dt>Última vez</dt><dd>É a primeira {pal.ato} aqui</dd></div>{/if}
    </dl>
    {#if falhou}<p class="apoio">Uma parte não chegou. Abra a ficha para ver tudo.</p>{/if}
  </section>
  {#if ver}<PopUltima nome={c?.paciente.nome ?? ''} {passos} de={ver} leitura onfecha={() => (ver = null)} onpuxa={() => {}} onmarcas={() => {}} />{/if}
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
