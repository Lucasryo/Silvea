<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import Pede from '../agenda/Pede.svelte';
  import { espera } from '../agenda/grade';
  import { deOnde, type Passou } from '../caixa/gaveta';
  import { formaDe } from '../caixa/rio';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { cria } from '../interno/tarefas';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso, Dia, Profissional } from '../nucleo/tipos';
  import { disca, telefone } from '../pacientes/diz';
  import { fichas } from '../pecas/fichas.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import FaltaReceber from '../pix/FaltaReceber.svelte';
  import { quanto, saida } from '../pix/saida.svelte';
  import { porQuem, semConta, type Fim } from './fim';

  /** O fim do dia em paradas: quem ficou sem desfecho, a consulta que ninguém encerrou, quem saiu sem pagar, a gaveta e quem vem no próximo dia. */
  interface Gaveta { so_minha: boolean; formas: { forma: string; quantos: number; soma: number }[]; dinheiro: number; passou: Passou; conferida: { quando: string; contado: number; esperado: number } | null }
  interface Grade { profissionais: Profissional[]; compromissos: Compromisso[] }
  interface Props { de: Origem | undefined; onfecha: () => void; onabre: (c: Compromisso, de: Origem) => void; onmensagens: (de: Origem) => void }
  const { de, onfecha, onabre, onmensagens }: Props = $props();

  const recebe = sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro');
  const fila = sessao.pode('MovimentarFila');
  const meu = sessao.eu?.usuario.profissional_id;
  let g = $state.raw<Gaveta | null>(null);
  let fim = $state.raw<Fim | null>(null);
  /** A quem já se pediu para encerrar, nesta janela. */
  let pedidas = $state<string[]>([]);
  let contado = $state<number | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let depois = $state<Dia | null>(null);
  let leu = $state(false);
  let falhou = $state(false);

  const devem = $derived(saida.itens.reduce((s, x) => s + quanto(x.conta), 0));
  // Receber por aqui muda a gaveta: o valor esperado é lido de novo.
  let antes = -1;
  $effect(() => {
    const n = devem;
    if (antes >= 0 && antes !== n && recebe) void le<Gaveta>('/caixa/gaveta').then((x) => (g = x), () => {});
    antes = saida.leu ? n : -1;
  });
  async function carrega(): Promise<void> {
    falhou = false;
    try {
      const [f, gaveta, vem] = await Promise.all([
        le<Fim>('/painel/fim'),
        recebe ? le<Gaveta>('/caixa/gaveta') : null,
        le<Grade>(`/agenda?de=${somaDias(sessao.hoje, 1)}&ate=${somaDias(sessao.hoje, 5)}`),
      ]);
      fim = f;
      g = gaveta;
      for (const c of vem.compromissos) agenda.aplica(c);
      depois = vem.compromissos.filter((c) => c.situacao !== 'cancelado').map((c) => partes(c.inicio, sessao.fuso).dia).sort()[0] ?? null;
      leu = true;
    } catch {
      falhou = true;
    }
  }
  onMount(() => {
    void carrega();
    // O servidor conta de novo quando a agenda, uma consulta ou o caixa muda: a janela não fica com a conta de antes.
    let t: ReturnType<typeof setTimeout>;
    const logo = (): void => {
      clearTimeout(t);
      t = setTimeout(() => void le<Fim>('/painel/fim').then((f) => (fim = f), () => {}), 300);
    };
    const solta = [aoVivo.ouve('compromisso', logo), aoVivo.ouve('atendimento', logo), vigia(['caixa', 'orcamento', 'pacote_vendido', 'clube'], logo)];
    return () => {
      clearTimeout(t);
      solta.forEach((x) => x());
    };
  });
  $effect(() => saida.liga());

  const hoje = $derived(agenda.doDia(sessao.hoje));
  /** A lista é do servidor. O que esta janela acabou de resolver some na hora, sem esperar a volta. */
  const soltos = $derived((fim?.soltos ?? []).filter((x) => { const c = agenda.comps.get(x.id); return !c || !['finalizado', 'faltou', 'cancelado'].includes(c.situacao); }));
  const abertas = $derived(fim?.abertas ?? []);
  const quem = $derived(porQuem(abertas, meu));
  const semNada = $derived(semConta(fim, saida.itens));
  const porVir = $derived(hoje.filter((c) => espera(c) && partes(c.fim, sessao.fuso).min > sessao.minuto).length);
  const amanha = $derived(depois ? agenda.doDia(depois) : []);
  const calados = $derived(amanha.filter((c) => c.situacao === 'marcado'));
  const quando = $derived(depois ? diaFalado(depois, sessao.hoje) : '');
  $effect(() => {
    if (aberta === 'amanha') for (const c of calados.slice(0, 12)) fichas.busca(c.paciente.id);
  });

  /** Mexeram no dinheiro depois de contar, como num recebimento desfeito: a conferência não vale mais. */
  const mudou = $derived(Boolean(g?.conferida && g.conferida.esperado !== g.dinheiro));
  const bate = (d: number): string => (d === 0 ? 'Bateu' : d > 0 ? `Sobraram ${reais(d)}` : `Faltaram ${reais(-d)}`);
  type Parada = 'soltos' | 'abertas' | 'devem' | 'gaveta' | 'amanha';
  const paradas = $derived<{ id: Parada; ok: boolean; titulo: string; diz: string }[]>([
    { id: 'soltos', ok: !soltos.length, titulo: 'Quem ficou sem desfecho', diz: soltos.length ? `${plural(soltos.length, 'horário já passou e segue', 'horários já passaram e seguem')} em aberto` : 'Todo horário que passou tem desfecho' },
    { id: 'abertas', ok: !abertas.length, titulo: 'Consultas sem encerrar', diz: abertas.length ? `${plural(abertas.length, 'consulta aberta', 'consultas abertas')}, sem assinatura` : 'Nenhuma consulta aberta, nem sem horário' },
    ...(recebe ? [{ id: 'devem' as const, ok: saida.leu && !saida.itens.length && !semNada.length, titulo: 'Quem saiu sem pagar', diz: [saida.itens.length && `${plural(saida.itens.length, 'pessoa', 'pessoas')}, ${reais(devem)}`, semNada.length && plural(semNada.length, 'atendimento sem cobrança', 'atendimentos sem cobrança')].filter(Boolean).join('. ') || (saida.leu ? 'Nenhum atendimento particular de hoje sem receber' : '') }] : []),
    ...(recebe ? [{ id: 'gaveta' as const, ok: Boolean(g?.conferida) && !mudou, titulo: 'A gaveta do dia', diz: mudou ? 'O dinheiro mudou depois da contagem' : g?.conferida ? bate(g.conferida.contado - g.conferida.esperado) : g ? `${reais(g.dinheiro)} em dinheiro para conferir` : '' }] : []),
    { id: 'amanha', ok: !calados.length, titulo: depois ? `Quem vem ${quando}` : 'Quem vem nos próximos dias', diz: !depois ? 'Ninguém marcado nos próximos cinco dias' : calados.length ? `${plural(calados.length, 'pessoa ainda não confirmou', 'pessoas ainda não confirmaram')}, de ${amanha.length}` : `${plural(amanha.length, 'pessoa confirmada', 'pessoas confirmadas')}` },
  ]);
  const feitas = $derived(paradas.filter((x) => x.ok).length);
  let toque = $state<Parada | '' | null>(null);
  const aberta = $derived(toque ?? paradas.find((x) => !x.ok)?.id ?? '');
  const sobra = $derived(contado === null || !g ? null : contado - g.dinheiro);

  async function pedeEncerrar(o: { id: string; nome: string; usuario: string | null; v: { paciente: string }[] }): Promise<void> {
    pedidas = [...pedidas, o.id];
    const nomes = o.v.slice(0, 5).map((a) => a.paciente).join(', ');
    try {
      await cria({ texto: o.v.length === 1 ? `Encerrar a consulta de ${nomes}` : `Encerrar ${o.v.length} consultas abertas: ${nomes}${o.v.length > 5 ? ' e outras' : ''}`, para: o.usuario ?? undefined });
      avisos.mostra(`Tarefa criada para ${o.nome}.`);
    } catch (e) {
      pedidas = pedidas.filter((x) => x !== o.id);
      avisos.ruim(recado(e));
    }
  }
  async function confere(): Promise<void> {
    if (contado === null) return void (erro = 'Escreva quanto há na gaveta. Se não há nada, escreva 0.');
    indo = true;
    erro = '';
    try {
      g = await pede<Gaveta>('POST', '/caixa/gaveta', { contado });
      toque = null;
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  function encerra(fecha: () => void): void {
    fecha();
    const foram = hoje.filter((c) => c.situacao === 'finalizado').length;
    festa.mostra('Dia fechado', [`${plural(foram, 'pessoa atendida', 'pessoas atendidas')}`, g?.conferida ? `na gaveta ${bate(g.conferida.contado - g.conferida.esperado).replace(/^./, (l) => l.toLowerCase())}` : '', amanha.length ? `${amanha.length - calados.length} de ${amanha.length} confirmadas ${quando}` : ''].filter(Boolean).join('. ').replace(/\. ./g, (t) => t.toUpperCase()) + '.');
  }
</script>

<Pop capa="soma" titulo="Fechar o dia" sub={porVir ? `Ainda ${porVir === 1 ? `vem 1 ${pal.pessoa}` : `vêm ${porVir} ${pal.pessoas}`} hoje. Dá para adiantar.` : alta(diaFalado(sessao.hoje, sessao.hoje)) + ', última conferida antes de sair.'} {de} tipo="centro" largura={560} {onfecha}>
  {#snippet children(fecha)}
    {#if falhou}
      <p class="apoio" role="alert">Não deu para juntar o dia agora.</p>
      <button class="bt" onclick={carrega}>Tentar de novo</button>
    {:else}
      <div class="fio" aria-hidden="true">{#each paradas as x (x.id)}<i class={{ ok: leu && x.ok }}></i>{/each}</div>
      <ol aria-busy={!leu}>
        {#each paradas as x, i (x.id)}
          <li class={['sobe', { ok: leu && x.ok, aberta: aberta === x.id }]} style:--i={i}>
            <button class="topo" aria-expanded={aberta === x.id} onclick={() => (toque = aberta === x.id ? '' : x.id)}>
              <span class="bola">{#if leu && x.ok}<Icone nome="certo" />{:else}{i + 1}{/if}</span>
              <span class="cresce"><b>{x.titulo}</b><small>{leu ? x.diz : 'Conferindo'}</small></span>
              <Icone nome={aberta === x.id ? 'cima' : 'baixo'} />
            </button>
            {#if (aberta === x.id || (x.id === 'devem' && saida.recebendo)) && leu}
              <div class="dentro">
                {#if x.id === 'soltos'}
                  {#each soltos as c (c.id)}
                    <div class="linha">
                      <span class="hora">{horaDe(c.inicio, sessao.fuso)}</span>
                      <span class="cresce corta"><b>{c.paciente}</b><small>{c.profissional}</small></span>
                      {#if fila && (c.situacao === 'marcado' || c.situacao === 'confirmado')}<button class="bt" onclick={() => agenda.passa(c.id, 'faltou')}>Faltou</button>{/if}
                      <button class="bt" onclick={(e) => { const o = origemDe(e.currentTarget); const x = agenda.comps.get(c.id); fecha(); setTimeout(() => (x ? onabre(x, o) : rota.vai(`/agenda?dia=${sessao.hoje}`)), 150); }}>Abrir</button>
                    </div>
                  {:else}<p class="apoio">Nada esquecido na agenda de hoje.</p>{/each}
                {:else if x.id === 'abertas'}
                  {#each quem.minhas as a (a.id)}
                    <div class="linha">
                      <span class="hora">{a.dia ?? horaDe(a.comecou_em, sessao.fuso)}</span>
                      <span class="cresce corta"><b>{a.paciente}</b><small>{a.compromisso_id ? 'Falta encerrar' : 'Sem horário na agenda. Falta encerrar'}</small></span>
                      <button class="bt" aria-label="Continuar com {a.paciente}" onclick={() => { fecha(); rota.vai(`/atendimento/${a.id}`); }}>Continuar</button>
                    </div>
                  {/each}
                  {#each quem.outros as o (o.id)}
                    <div class="linha">
                      <span class="cresce"><b>{o.nome}</b><small>{o.v.slice(0, 4).map((a) => `${a.paciente}${a.dia ? `, ${a.dia}` : ''}`).join('. ')}{o.v.length > 4 ? `. E mais ${o.v.length - 4}` : ''}</small></span>
                      {#if o.usuario && sessao.tem('recados')}<button class="bt" disabled={pedidas.includes(o.id)} onclick={() => void pedeEncerrar(o)}>{pedidas.includes(o.id) ? 'Pedido' : 'Pedir para encerrar'}</button>{/if}
                    </div>
                  {/each}
                  {#if !abertas.length}<p class="apoio">Toda consulta dos últimos sete dias está encerrada.</p>{:else if quem.outros.length}<p class="miudo">Só quem abriu encerra e assina.</p>{/if}
                {:else if x.id === 'devem'}
                  <FaltaReceber cabem={8} />
                  {#each semNada as s (s.compromisso_id ?? s.paciente_id)}
                    <div class="linha">
                      <span class="hora">{horaDe(s.quando, sessao.fuso)}</span>
                      <span class="cresce corta"><b>{s.paciente}</b><small>{s.tipo}. Nada cobrado</small></span>
                      <button class="bt" aria-label="Receber de {s.paciente}" onclick={(e) => (pedidos.receber = { id: s.paciente_id, nome: s.paciente, de: origemDe(e) })}>Receber</button>
                    </div>
                  {/each}
                  {#if !saida.itens.length && !semNada.length}<p class="apoio">Ninguém ficou devendo a visita de hoje.</p>{:else}<p class="miudo">Quem ficou para depois continua na ficha de cada um.</p>{/if}
                {:else if x.id === 'gaveta' && g}
                  {#if g.formas.length}
                    <dl>
                      {#each g.formas as f (f.forma)}
                        <div><dt>{formaDe(f.forma)}{f.forma === 'dinheiro' ? ' na gaveta' : g.so_minha ? ' que você recebeu' : ''}</dt><dd>{reais(f.soma)}<small>{plural(f.quantos, 'recebimento', 'recebimentos')}</small></dd></div>
                        {#if f.forma === 'dinheiro'}{#each deOnde(g.passou) as [diz, valor] (diz)}<div class="parte"><dt>{diz}</dt><dd>{comSinal(valor)}</dd></div>{/each}{/if}
                      {/each}
                    </dl>
                  {:else}<p class="apoio">{g.so_minha ? 'Você não recebeu nada hoje, e a gaveta não mudou.' : 'Nada entrou hoje.'}</p>{/if}
                  <form onsubmit={(e) => { e.preventDefault(); void confere(); }}>
                    <CampoReais rotulo="Dinheiro contado na gaveta" valor={contado} onmuda={(v) => { contado = v; erro = ''; }} apoio="Sem contar o fundo de troco" />
                    <button class="bt tinta" disabled={indo}>{g.conferida ? 'Contar de novo' : 'Conferir'}</button>
                  </form>
                  {#if erro}<p class="erro" role="alert">{erro}</p>
                  {:else if sobra !== null}<p class={['conta', { bateu: sobra === 0 }]} role="status">{bate(sobra)}.{sobra ? ' Vai escrito na folha do dia, e nenhum lançamento muda.' : ''}</p>
                  {:else if mudou && g.conferida}<p class="conta">Às {horaDe(g.conferida.quando, sessao.fuso)} você contou {reais(g.conferida.contado)}. Agora deve haver {reais(g.dinheiro)}. Conte de novo.</p>
                  {:else if g.conferida}<p class={['conta', { bateu: g.conferida.contado === g.conferida.esperado }]}>Conferida às {horaDe(g.conferida.quando, sessao.fuso)}: {reais(g.conferida.contado)}. {bate(g.conferida.contado - g.conferida.esperado)}.</p>{/if}
                {:else}
                  {#each calados as c (c.id)}
                    {const fone = $derived(fichas.de(c.paciente.id)?.telefone)}
                    <div class="linha">
                      <span class="hora">{horaDe(c.inicio, sessao.fuso)}</span>
                      <span class="cresce corta"><b>{c.paciente.nome}</b>{#if fone}<a href="tel:{disca(fone)}">{telefone(fone)}</a>{:else}<small>{agenda.prof(c.profissional_id)?.curto ?? ''}</small>{/if}</span>
                      {#if fone}<Pede {c} {fone} />{/if}
                      {#if fila}<button class="bt" onclick={() => agenda.passa(c.id, 'confirmado')}>Confirmou</button>{/if}
                    </div>
                  {:else}<p class="apoio">{depois ? 'Todo mundo confirmou.' : 'Ninguém para confirmar.'}</p>{/each}
                  {#if calados.length > 1 && sessao.pode('EditarAgenda')}<button class="bt" onclick={(e) => { const o = origemDe(e.currentTarget); fecha(); setTimeout(() => onmensagens(o), 150); }}>Chamar por mensagem</button>{/if}
                {/if}
              </div>
            {/if}
          </li>
        {/each}
      </ol>
    {/if}
  {/snippet}
  {#snippet pe(fecha)}
    <span class="cresce miudo">{leu ? (feitas === paradas.length ? 'Tudo conferido.' : `${feitas} de ${paradas.length} prontas. O resto fica para amanhã.`) : ''}</span>
    <button class={['bt', { tinta: feitas === paradas.length }]} disabled={!leu} onclick={() => encerra(fecha)}>Fechar o dia</button>
  {/snippet}
</Pop>

<style>
  .fio {
    display: flex;
    gap: 6px;
    margin-bottom: 6px;
  }
  .fio i {
    flex: 1;
    height: 4px;
    border-radius: 4px;
    background: linear-gradient(var(--feito) 0 0) no-repeat 0 / 0 100% var(--linha);
    transition: background-size 480ms var(--curva);
  }
  .fio .ok {
    background-size: 100% 100%;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 60px;
    text-align: left;
  }
  .topo > :global(svg) {
    color: var(--tinta-3);
  }
  .bola {
    display: grid;
    place-items: center;
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 1px solid var(--linha-forte);
    font-size: 13px;
    font-weight: 600;
    transition: 220ms var(--curva);
    transition-property: background-color, border-color, color;
  }
  .ok .bola {
    background: var(--feito-suave);
    border-color: transparent;
    color: var(--feito);
  }
  b {
    font-weight: 600;
  }
  small,
  .linha a {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .linha a {
    color: var(--link);
  }
  .dentro {
    display: grid;
    gap: 10px;
    padding: 0 0 16px 40px;
    animation: sobe 220ms var(--curva);
  }
  .dentro > .bt {
    justify-self: start;
  }
  .hora {
    flex: none;
    width: 44px;
    font-variant-numeric: tabular-nums;
    color: var(--tinta-2);
  }
  dl {
    display: grid;
    gap: 6px;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  dt {
    color: var(--tinta-2);
  }
  .parte {
    padding-left: 12px;
    font-size: 13px;
  }
  .parte dd {
    font-weight: 400;
    color: var(--tinta-2);
  }
  dd {
    display: flex;
    flex-direction: row-reverse;
    align-items: baseline;
    gap: 10px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  dd small {
    font-weight: 400;
  }
  form {
    display: flex;
    align-items: start;
    gap: 10px;
  }
  form > :global(.campo) {
    flex: 1;
  }
  form .bt {
    margin-top: 25px;
  }
  .conta {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 12px;
    border-radius: 9px;
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .bateu {
    background: var(--feito-suave);
    color: var(--feito);
  }
  @media (max-width: 760px) {
    .dentro {
      padding-left: 0;
    }
  }
</style>
