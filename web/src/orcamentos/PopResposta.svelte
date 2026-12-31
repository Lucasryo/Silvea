<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import type { Orcamento, OrcamentoCurto, Resposta } from '../dinheiro/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { viraPacote } from '../pacotes/regra';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { divide, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, somaDias } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  const { o, de, inicial = null, onfecha, onmudou, onpacote, onpagahoje }: { /** Fechou, e a primeira parcela é para hoje: a pessoa ainda está na frente. */ onpagahoje?: (o: Orcamento) => void; /** Fechou mais de uma vez do mesmo serviço: as sessões podem ser contadas num pacote. */ onpacote?: ((o: Orcamento) => void) | undefined; o: OrcamentoCurto; de: Origem; inicial?: Resposta | null; onfecha: () => void; onmudou: () => void } = $props();
  const TODAS: { v: Resposta; t: string; s: string;  }[] = [
    { v: 'fechou', t: 'Fechou', s: 'quer fazer',  },
    { v: 'pensando', t: 'Está pensando', s: 'volta a falar',  },
    { v: 'sem_resposta', t: 'Não respondeu', s: 'tentar de novo',  },
    { v: 'recusou', t: 'Não quer', s: 'dizer por quê',  },
  ];
  const MOTIVOS = ['Preço', 'Vai esperar', 'Fez em outro lugar', 'Não precisa mais', 'Outro'];
  // svelte-ignore state_referenced_locally
  let r = $state<Resposta | null>(inicial);
  let motivo = $state<string | null>(null);
  let texto = $state('');
  let quando = $state<Dia | '' | null>(null);
  let indo = $state(false);
  let erro = $state('');
  const h = $derived(sessao.hoje);
  const DIAS = $derived<Record<Resposta, { nome: string; v: { v: Dia | ''; t: string }[] }>>({
    fechou: { nome: 'Primeira parcela', v: [{ v: h, t: 'Hoje' }, { v: somaDias(h, 1), t: 'Amanhã' }, { v: somaDias(h, 7), t: 'Em uma semana' }] },
    pensando: { nome: 'Falar de novo', v: [{ v: somaDias(h, 1), t: 'Amanhã' }, { v: somaDias(h, 3), t: 'Em 3 dias' }, { v: somaDias(h, 7), t: 'Em uma semana' }] },
    sem_resposta: { nome: 'Tentar de novo', v: [{ v: somaDias(h, 1), t: 'Amanhã' }, { v: somaDias(h, 2), t: 'Em 2 dias' }, { v: somaDias(h, 7), t: 'Em uma semana' }] },
    recusou: { nome: 'Falar de novo um dia?', v: [{ v: '', t: 'Não chamar mais' }, { v: somaDias(h, 30), t: 'Em um mês' }, { v: somaDias(h, 90), t: 'Em três meses' }] },
  });
  const PADRAO: Record<Resposta, number> = { fechou: 0, pensando: 1, sem_resposta: 0, recusou: 0 };
  const dia = $derived<Dia | ''>(quando ?? (r ? DIAS[r].v[PADRAO[r]]!.v : ''));
  const parcelas = $derived(divide(o.a_pagar, o.parcelas));
  const dito = $derived([motivo && motivo !== 'Outro' ? motivo : '', texto.trim()].filter(Boolean).join(': '));
  const vale = $derived(Boolean(r) && !indo && (r !== 'recusou' || dito.length > 0));

  async function grava(fecha: () => void): Promise<void> {
    if (!r || !vale) return;
    indo = true;
    erro = '';
    try {
      const feito = await pede<Orcamento>('POST', `/orcamentos/${o.id}/resposta`, { versao: o.versao, resposta: r, ...(dito && { texto: dito }), ...(r === 'fechou' ? { primeira_em: dia } : dia && { chamar_em: dia }) }, { repete: true });
      fecha();
      onmudou();
      const p = primeiro(o.paciente.nome);
      if (r === 'fechou') festa.mostra(`${p} fechou`, `${reais(o.a_pagar)} já estão previstos no caixa`);
      if (r === 'fechou' && onpacote && viraPacote(feito)) onpacote(feito);
      else if (r === 'fechou' && dia === h) onpagahoje?.(feito);
      if (r !== 'fechou') avisos.mostra(r === 'recusou' ? `Anotado. ${dia ? `${p} volta para a lista ${diaFalado(dia, h)}` : `Ninguém chama ${p} de novo`}` : `Anotado. ${p} volta para a lista ${diaFalado(dia as Dia, h)}`);
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) {
        erro = 'Alguém mexeu neste orçamento agora. Feche e abra de novo para ver como está.';
        onmudou();
      }
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="celular" titulo="O que {primeiro(o.paciente.nome)} disse?" sub="{o.titulo}, {reais(o.a_pagar)}" {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void grava(fecha); }}>
      <div class="quatro" role="radiogroup" aria-label="Resposta">
        {#each TODAS as x, i (x.v)}<button type="button" class={['sobe', { ok: x.v === 'fechou' }]} style:--i={i} role="radio" aria-checked={r === x.v} data-foco={(r ? r === x.v : i === 0) || undefined} onclick={() => { r = x.v; quando = null; erro = ''; }}><b>{x.t}</b><small>{x.s}</small></button>{/each}
      </div>
      {#if r}
        {#key r}
          <div class="pilha sobe">
            {#if r === 'recusou'}<Chips nome="Por quê?" opcoes={MOTIVOS.map((m) => ({ v: m, t: m }))} valor={motivo} onmuda={(m) => (motivo = m)} />{/if}
            {#if r !== 'fechou'}<label class="campo"><span>{r === 'recusou' ? (motivo === 'Outro' ? 'Conte o motivo' : 'Algo mais?') : 'O que combinou'}</span><input class="entrada" maxlength="400" placeholder={r === 'pensando' ? 'Perguntou se dá para dividir' : ''} bind:value={texto} /></label>{/if}
            <Quando nome={DIAS[r].nome} opcoes={DIAS[r].v} valor={dia} min={r === 'fechou' ? undefined : h} onmuda={(d) => (quando = d)} />
            {#if r === 'fechou'}
              <div class="previa"><b>{o.parcelas === 1 ? `${reais(o.a_pagar)} em uma vez` : `${o.parcelas} parcelas, a primeira de ${reais(parcelas[0]!)}`}</b><small>Entram no caixa como previstas. O dinheiro só conta quando alguém confirmar.</small></div>
            {/if}
          </div>
        {/key}
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !vale && !indo}<p class="miudo" role="status">{!r ? 'Escolha o que a pessoa disse.' : motivo === 'Outro' ? 'Conte o motivo.' : 'Escolha o motivo.'}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>{r === 'fechou' ? 'Fechar o orçamento' : 'Guardar a resposta'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  .quatro {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .quatro button {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0 10px;
    align-items: center;
    min-height: 54px;
    padding: 10px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    transition: transform 220ms var(--curva), border-color 180ms, background-color 180ms;
  }
  .quatro button:hover {
    transform: translateY(-2px);
  }
  .quatro button > :global(svg) {
    grid-row: 1 / 3;
    color: var(--tinta-2);
  }
  [aria-checked='true'] {
    background: var(--suave);
    border-color: var(--cor);
  }
  .ok[aria-checked='true'] {
    background: var(--feito-suave);
    border-color: var(--feito);
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .previa {
    display: grid;
    gap: 3px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--feito-suave);
  }
</style>
