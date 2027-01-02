<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { tick } from 'svelte';
  import { abre, legenda } from '../areas/legenda.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado, horaDe, instante, partes, duracao, somaDias } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Compromisso, Id, Situacao } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import NoPlano from '../clube/NoPlano.svelte';
  import Falta from '../pix/Falta.svelte';
  import Chamar from '../sala/Chamar.svelte';
  import Ajusta from './Ajusta.svelte';
  import { agenda } from './estado.svelte';
  import { passos as feitos } from '../desfazer/passos.svelte';
  import { antesDaHora, CAMINHO, espera, movel, NOME, passos, proximo } from './grade';
  import PorQue from './PorQue.svelte';
  import { ehPrimeira } from './servico';
  import DaPessoa from '../atendimento/DaPessoa.svelte';
  import { comeca } from '../atendimento/comeca.svelte';

  interface Props { id: Id; de: Origem; onfecha: () => void; onmuda: (id: Id) => void; oncelular: (c: Compromisso) => void }
  const { id, de, onfecha, onmuda, oncelular }: Props = $props();
  const c = $derived(agenda.comps.get(id));
  $effect(() => abre(id));
  const edita = $derived(sessao.pode('EditarAgenda'));
  const anda = $derived(edita || sessao.pode('MovimentarFila'));
  const meu = $derived(sessao.pode('EditarProntuario') && c?.profissional_id === sessao.eu?.usuario.profissional_id);
  /** Chegada, atendimento e falta são do dia. No dia, antes da hora, a falta pede confirmação. */
  const cedo = $derived(c ? antesDaHora(c, sessao.agora, sessao.hoje, sessao.fuso) : '');
  const pode = $derived(c && anda ? passos(c.situacao, edita, cedo === 'dia') : []);
  let parte = $state<'' | 'cancela' | 'falta' | 'ajusta' | 'nota' | 'historia'>('');
  let nota = $state('');
  const PARTES = { cancela: 'Por que cancelar', falta: 'Por que faltou', ajusta: agenda.temSala ? 'Trocar serviço, sala ou quem paga' : 'Trocar serviço ou quem paga', nota: pal.sozinho ? 'Anotação do horário' : 'Recado para a equipe', historia: 'O que já aconteceu aqui' };
  let corpo = $state<HTMLElement>();
  let trocou = false;
  /** Trocar de parte tira da tela o botão tocado: o foco segue para a parte nova, e volta ao horário na saída. */
  $effect(() => {
    const p = parte;
    if (!p && !trocou) return;
    trocou = true;
    void tick().then(() => corpo?.querySelector<HTMLElement>(p === 'nota' ? 'textarea' : p ? '.parte' : '[data-foco], button')?.focus({ preventScroll: true }));
  });
  /** Este horário e os irmãos dele, quando foram marcados juntos. */
  let irmaos = $state.raw<Compromisso[]>([]);
  // svelte-ignore state_referenced_locally
  if (agenda.comps.get(id)?.serie_id) void agenda.serie(agenda.comps.get(id)!.serie_id!).then((v) => (irmaos = v), () => {});
  const faltam = $derived(irmaos.filter((x) => movel(x.situacao)));
  const adiante = $derived(faltam.filter((x) => (x.serie_n ?? 0) >= (c?.serie_n ?? 0)));
  const ultimo = $derived(c && irmaos.length > 1 && adiante.length <= 1);
  type Quais = 'este' | 'adiante' | 'todos';
  let quais = $state<Quais>('este');
  const alcance = $derived([{ v: 'este', t: 'Só este' }, ...(adiante.length > 1 ? [{ v: 'adiante', t: `Daqui em diante, ${adiante.length}` }] : []), ...(faltam.length > adiante.length ? [{ v: 'todos', t: `Todos, ${faltam.length}` }] : [])] as { v: Quais; t: string }[]);
  function cancela(m: { motivo?: string; motivo_id?: Id }, fecha: () => void): void {
    if (quais === 'este' || !c) return void passa('cancelado', fecha, m);
    fecha();
    void agenda.cancelaSerie(c, quais === 'adiante' ? c.id : undefined, m);
  }
  /** A última da série é a hora de perguntar se continua: uma semana depois, na mesma hora, já repetindo. A primeira conversa não se repete: quem segue volta com a sessão. */
  function continua(fecha: () => void): void {
    if (!c) return;
    const p = partes(c.inicio, sessao.fuso);
    const quem = { paciente: { id: c.paciente.id, nome: c.paciente.nome }, ...(!ehPrimeira(agenda.nomeTipo(c.tipo_id)) && { tipo_id: c.tipo_id }), repete: true, vaga: { inicio: instante(somaDias(p.dia, 7), p.min, sessao.fuso), profissional_id: c.profissional_id } };
    fecha();
    setTimeout(() => (pedidos.marcar = quem), 150);
  }
  let papel = $state(false);
  let indo = $state(false);

  /** O passo que quase sempre vem agora. Quem atende abre o atendimento, não muda a situação à mão. */
  const primeiroPasso = $derived.by(() => {
    const p = c && proximo(c.situacao, cedo === 'dia');
    return p && pode.includes(p[0]) && !(meu && p[0] === 'atendimento') ? p : undefined;
  });
  function nomeDo(p: Situacao): string {
    if (c?.situacao === 'chegou' && p === 'confirmado') return 'Desfazer chegada';
    if (c?.situacao === 'atendimento' && p === 'chegou') return pal.sozinho ? 'Ainda está esperando' : 'Voltar à recepção';
    if (c?.situacao === 'finalizado' && p === 'atendimento') return 'Reabrir o atendimento';
    return { chegou: 'Já chegou', faltou: 'Faltou', confirmado: 'Confirmou que vem', marcado: 'Ainda não confirmou', atendimento: 'Já entrou', finalizado: 'Atendimento feito', cancelado: 'Cancelar' }[p];
  }
  const outros = $derived(pode.filter((p) => p !== primeiroPasso?.[0] && p !== 'cancelado' && !(meu && p === 'atendimento') && !(p === 'marcado' && c?.situacao === 'chegou')));

  /** Os botões que andam para trás, e o passo que cada um desfaz. */
  const ATRAS: Partial<Record<`${Situacao}>${Situacao}`, string>> = { 'chegou>confirmado': 'chegou', 'atendimento>chegou': 'comecou', 'finalizado>atendimento': 'finalizou', 'faltou>marcado': 'faltou' };

  async function passa(p: Situacao, fecha: () => void, m?: { motivo?: string; motivo_id?: Id; antes_da_hora?: boolean }): Promise<void> {
    if (!c) return;
    const nome = c.paciente.nome;
    const atras = ATRAS[`${c.situacao}>${p}`];
    fecha();
    if (atras && (await feitos.voltaDe(id, atras, de))) return;
    if ((await agenda.passa(id, p, m)) && p === 'finalizado') festa.mostra('Atendimento feito', nome);
  }
  /** Quem avisou que atrasa pode dar o lugar a quem já está na recepção. */
  const atraso = $derived(c && espera(c) ? (c.atraso_min ?? 0) : 0);
  const nolugar = $derived(atraso && edita && c ? agenda.doDia(partes(c.inicio, sessao.fuso).dia).find((x) => x.situacao === 'chegou' && x.profissional_id === c.profissional_id && x.inicio > c.inicio) : undefined);
  async function troca(fecha: () => void): Promise<void> {
    if (!c || !nolugar) return;
    const quem = nolugar.paciente.nome;
    indo = true;
    try {
      const r = await pede<{ itens: Compromisso[] }>('POST', '/agenda/trocar', { a: { id: c.id, versao: c.versao }, b: { id: nolugar.id, versao: nolugar.versao } });
      r.itens.forEach((x) => agenda.aplica(x));
      fecha();
      avisos.mostra(`${primeiro(quem)} entra primeiro.`);
    } catch (e) {
      indo = false;
      avisos.ruim(recado(e));
    }
  }
  async function atende(fecha: () => void): Promise<void> {
    indo = true;
    const abriu = await comeca.abre({ compromisso_id: id }, de);
    if (abriu || comeca.duvida) fecha();
    indo = false;
  }
</script>

{#if c && papel}{#await import('./PopComprovante.svelte') then { default: PopComprovante }}<PopComprovante {c} {de} {onfecha} />{/await}
{:else if c}
  <Pop titulo={c.paciente.nome} sub="{alta(diaFalado(partes(c.inicio, sessao.fuso).dia, sessao.hoje))}, {horaDe(c.inicio, sessao.fuso)} às {horaDe(c.fim, sessao.fuso)}" {de} largura={400} {onfecha}>
    {#snippet children(fecha)}
      <div class="pilha" bind:this={corpo}>
        <p class="apoio">{agenda.nomeTipo(c.tipo_id)} com {agenda.prof(c.profissional_id)?.curto ?? ''}{#if agenda.temSala}, {agenda.nomeSala(c.sala_id).toLowerCase()}{/if}{#if c.equipamento_id}, com {agenda.nomeAparelho(c.equipamento_id).toLowerCase()}{/if}{#if c.por_video && sessao.tem('telemedicina')}. Por vídeo{/if}{#if c.encaixe}. Encaixe{/if}{#if c.particular}. Particular desta vez{/if}{#if c.marcou_sozinho}. Marcou pelo celular{/if}</p>
        {#if legenda.dono.get(c.paciente.id)}<p class="apoio">{alta(legenda.dono.get(c.paciente.id)!)}</p>{/if}
        {#if legenda.sessao.get(c.id)}{const s = $derived(legenda.sessao.get(c.id)!)}<p class="sessao"><b>Sessão {s.n} de {s.total}</b><span class="apoio">{[s.nome, s.n === s.total ? 'É a última' : s.n === s.total - 1 && 'Falta uma depois desta'].filter(Boolean).join('. ')}</span><i style:--v={s.n / s.total}></i></p>{/if}
        {#if irmaos.length > 1}<p class="serie"><b>Horário {c.serie_n} de {irmaos.length}</b><span class="apoio">{ultimo ? 'É o último da série' : `Vai até ${diaCurto(partes(adiante.at(-1)!.inicio, sessao.fuso).dia)}`}</span>{#if ultimo && edita && c.situacao !== 'cancelado'}<button class="bt" onclick={() => continua(fecha)}>Continuar a série</button>{/if}</p>{/if}
        {#if sessao.pode('VerProntuario')}<DaPessoa paciente={c.paciente.id} nome={c.paciente.nome} />{/if}
        <div class="via" aria-hidden="true">{#each [1, 2, 3, 4, 5] as n (n)}<i class={{ feito: n <= CAMINHO[c.situacao] }} style:--i={n}></i>{/each}</div>
        <div class="linha larga estado">
          <b class={c.situacao}>{NOME[c.situacao]}{c.situacao === 'chegou' && c.chegou_em ? ` às ${horaDe(c.chegou_em, sessao.fuso)}` : c.situacao === 'atendimento' && c.comecou_em ? ` desde ${horaDe(c.comecou_em, sessao.fuso)}` : ''}</b>
          {#if c.situacao === 'chegou' && c.chegou_em}<span class="miudo">espera há {duracao(Math.max(0, Math.round((sessao.agora - Date.parse(c.chegou_em)) / 60_000)))}</span>{/if}
        </div>

        {#if parte}<div class="parte pilha" tabindex="-1" role="group" aria-label={PARTES[parte]}>
        {#if parte === 'cancela' || parte === 'falta'}<Falta compromisso={c.id} so_veio />{/if}
        {#if parte === 'cancela'}
          {#if alcance.length > 1}<Segmento nome="Quais cancelar" cheio opcoes={alcance} valor={quais} onmuda={(v) => (quais = v)} />{/if}
          <PorQue uso="cancelamento" onvolta={() => (parte = '')} onpronto={(m) => cancela(m, fecha)} />
        {:else if parte === 'falta'}
          <PorQue uso="falta" cedo={cedo ? `O horário é às ${horaDe(c.inicio, sessao.fuso)}, e ainda não deu a hora.` : ''} onvolta={() => (parte = '')} onpronto={(m) => passa('faltou', fecha, { ...m, ...(cedo && { antes_da_hora: true }) })} />
        {:else if parte === 'ajusta'}<Ajusta {c} onvolta={() => (parte = '')} />
        {:else if parte === 'nota'}
          <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); parte = ''; void agenda.anota(id, nota.trim() || null); }}>
            <label class="campo"><span>{pal.sozinho ? 'Anotação' : 'Recado para a equipe'}, sem dado de saúde</span><textarea class="entrada" rows="3" maxlength="500" bind:value={nota}></textarea></label>
            <div class="linha"><button type="button" class="bt cresce" onclick={() => (parte = '')}>Voltar</button><button class="bt tinta cresce">Guardar</button></div>
          </form>
        {:else if parte === 'historia'}
          <div class="sobe">
            {#await import('../desfazer/Historia.svelte') then { default: Historia }}<Historia filtro="compromisso_id={c.id}" vazio="Nada mudou neste horário desde que ele foi marcado." />{/await}
          </div>
          <button class="bt todo" onclick={() => (parte = '')}>Voltar ao horário</button>
        {/if}</div>
        {:else}
          {#if anda}<NoPlano paciente={c.paciente.id} compromisso={c.id} />{/if}
          {#if sessao.eu?.convenios && !c.particular && c.situacao !== 'cancelado' && c.situacao !== 'faltou'}{#await import('../convenios/Aviso.svelte') then { default: AvisoConvenio }}<AvisoConvenio compromisso={c.id} vez={`${c.situacao}${c.tipo_id}${c.convenio_id ?? ''}`} />{/await}{/if}
          {#if anda || sessao.pode('EditarFinanceiro')}<Falta compromisso={c.id} so_veio={c.situacao === 'cancelado' || c.situacao === 'faltou'} />{/if}
          {#if atraso}
            <div class="tarde sobe"><p><b>Avisou que atrasa {atraso} min.</b> Deve chegar perto das {horaDe(new Date(Date.parse(c.inicio) + atraso * 60_000).toISOString(), sessao.fuso)}.</p>
              {#if nolugar}<button class="bt" disabled={indo} onclick={() => troca(fecha)}>{primeiro(nolugar.paciente.nome)} já chegou: trocar os dois</button>{/if}</div>
          {/if}
          {#if c.nota}<p class="nota">{c.nota}</p>{/if}
          {#if meu && cedo !== 'dia' && (c.situacao === 'atendimento' || c.situacao === 'chegou' || c.situacao === 'confirmado' || c.situacao === 'marcado')}
            <button class="bt tinta todo" data-foco disabled={indo} onclick={() => atende(fecha)}>{c.situacao === 'atendimento' ? 'Voltar ao atendimento' : `Atender ${primeiro(c.paciente.nome)}`}</button>
          {/if}
          {#if anda}<Chamar {c} todo />{/if}
          {#if primeiroPasso}<button class={['bt todo', { tinta: !meu }]} data-foco={!meu || undefined} onclick={() => passa(primeiroPasso[0], fecha)}>{primeiroPasso[1]}</button>{/if}
          {#if outros.length || edita}
            <div class="outros">
              {#each outros as p (p)}<button class="bt" onclick={() => (p === 'faltou' ? (parte = 'falta') : passa(p, fecha))}>{nomeDo(p)}</button>{/each}
              {#if edita && movel(c.situacao)}<button class="bt" onclick={() => { const [faz, qual] = [onmuda, id]; fecha(); setTimeout(() => faz(qual), 150); }}>Remarcar</button>{/if}
              {#if edita && c.situacao !== 'faltou' && c.situacao !== 'cancelado'}<button class="bt" onclick={() => (parte = 'ajusta')}>{movel(c.situacao) && agenda.temSala ? 'Trocar serviço ou sala' : !movel(c.situacao) && !pal.sozinho ? 'Trocar serviço ou quem atendeu' : 'Trocar o serviço'}</button>{/if}
              {#if edita && movel(c.situacao)}<button class="bt" onclick={() => { nota = c.nota ?? ''; parte = 'nota'; }}>{pal.sozinho ? (c.nota ? 'Mudar anotação' : 'Anotar') : c.nota ? 'Mudar recado' : 'Deixar recado'}</button>{/if}
              {#if anda && sessao.pode('VerDocumentos') && (c.situacao === 'marcado' || c.situacao === 'confirmado') && c.fim > new Date(sessao.agora).toISOString()}<button class="bt" onclick={() => { const [faz, qual] = [oncelular, c]; fecha(); setTimeout(() => faz(qual), 150); }}>{pal.ato === 'sessão' ? 'Antes da sessão' : 'Pré-consulta'}</button>{/if}
              {#if pode.includes('cancelado')}<button class="bt critico" onclick={() => (parte = 'cancela')}>Cancelar</button>{/if}
            </div>
          {/if}
          {#if cedo === 'dia' && (anda || meu) && espera(c)}<p class="miudo">Chegada, atendimento e falta se marcam no dia.</p>{/if}
          <div class="linha pe">
            {#if c.situacao !== 'cancelado'}<button class="bt solto cresce" onclick={() => (papel = true)}>{c.chegou_em ? 'Declaração' : 'Comprovante'}</button>{/if}
            <button class="bt solto cresce" onclick={() => (parte = 'historia')}>Histórico</button>
          </div>
        {/if}
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .serie {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
    font-size: 13px;
  }
  .serie .bt {
    margin-left: auto;
  }
  .sessao {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 8px;
  }
  .sessao i {
    grid-column: 1 / -1;
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--cor) calc(var(--v) * 100%), var(--linha) 0);
  }
  .parte:focus {
    outline: none;
  }
  .via {
    display: flex;
    gap: 5px;
  }
  .via i {
    flex: 1;
    height: 4px;
    border-radius: 4px;
    background: var(--linha);
    overflow: hidden;
  }
  .via .feito::after {
    content: '';
    display: block;
    height: 100%;
    background: var(--feito);
    transform-origin: left;
    animation: canal 420ms calc(120ms + var(--i) * 70ms) var(--curva) backwards;
  }
  @keyframes canal {
    from {
      transform: scaleX(0);
    }
  }
  .estado {
    margin-top: -6px;
  }
  .estado b {
    font-size: 13px;
    font-weight: 600;
  }
  .chegou,
  .confirmado,
  .finalizado {
    color: var(--feito);
  }
  .marcado {
    color: var(--atencao);
  }
  .faltou,
  .cancelado {
    color: var(--critico);
  }
  .atendimento {
    color: var(--link);
  }
  .outros {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .outros > :last-child:nth-child(odd) {
    grid-column: span 2;
  }
  .pe {
    gap: 6px;
  }
  .tarde {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13.5px;
  }
  .nota {
    display: flex;
    gap: 9px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 13.5px;
  }
</style>
