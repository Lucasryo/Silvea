<script lang="ts">
  import PopAlergia from '../atendimento/PopAlergia.svelte';
  import { le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Alergia, DocumentoCurto, Id, Lista, PassoDaLinha } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { NomeIcone } from '../pecas/icones';
  import Arquivos from './Arquivos.svelte';
  import { faz, marcos, novos, type Marco } from './diz';

  /**
   * O prontuário vem lacrado: abrir é um gesto, porque fica no histórico com nome e hora.
   * Aberto, a alergia vem antes de tudo, e o que os outros fizeram desde a sua última consulta vem marcado.
   */
  const { id, nome, vez, onmudou }: { id: Id; nome: string; vez: number; onmudou: () => void } = $props();
  let aberto = $state(false);
  let indo = $state(false);
  let erro = $state('');
  let alergias = $state.raw<Alergia[]>([]);
  let linha = $state.raw<Marco[]>([]);
  let passos = $state.raw<PassoDaLinha[]>([]);
  let mais = $state<string | null>(null);
  let so = $state<'' | Marco['tipo']>('');
  let pop = $state.raw<{ q: 'alergia' | 'consulta'; i: number; de: Origem } | null>(null);
  const dia = (q: string): string => partes(q, sessao.fuso).dia;
  // A linha traz o nome curto ou o inteiro; quem abriu é reconhecido pelos dois.
  const eu = $derived.by(() => {
    const p = agenda.prof(sessao.eu?.usuario.profissional_id ?? null);
    return p ? (linha.find((m) => m.quem === p.nome || m.quem === p.curto)?.quem ?? null) : null;
  });
  const n = $derived(novos(linha, eu, sessao.hoje, dia));
  const vista = $derived(so ? linha.filter((m) => m.tipo === so) : linha);
  const ICONE: Record<Marco['tipo'], NomeIcone> = { atendimento: 'pessoa', receita: 'receita', documento: 'documento' };
  const NOME: Record<Marco['tipo'], string> = { atendimento: 'Consulta', receita: 'Receita', documento: 'Documento' };
  const conta = (t: Marco['tipo']): number => linha.filter((m) => m.tipo === t).length;

  const buscaAlergias = async (): Promise<void> => void (alergias = (await le<{ itens: Alergia[] }>(`/pacientes/${id}/alergias`)).itens);
  async function buscaLinha(cursor: string | null): Promise<void> {
    const l = await le<Lista<PassoDaLinha>>(`/pacientes/${id}/linha${cursor ? `?cursor=${encodeURIComponent(cursor)}` : ''}`);
    passos = cursor ? [...passos, ...l.itens] : l.itens;
    mais = l.cursor ?? null;
  }
  async function abre(): Promise<void> {
    indo = true;
    erro = '';
    try {
      const docs = sessao.pode('VerDocumentos') ? le<Lista<DocumentoCurto>>(`/documentos?paciente_id=${id}`).then((r) => r.itens, () => []) : Promise.resolve([]);
      const [d] = await Promise.all([docs, buscaAlergias(), buscaLinha(null)]);
      papeis = d;
      aberto = true;
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  let papeis = $state.raw<DocumentoCurto[]>([]);
  $effect(() => {
    const p = papeis.map((d): Marco => ({ tipo: 'documento', id: d.id, quando: d.quando, quem: d.por, texto: d.titulo, situacao: d.situacao }));
    linha = [...marcos(passos), ...p].sort((a, b) => (a.quando < b.quando ? 1 : -1));
  });
  const consultas = $derived(passos.filter((p) => p.tipo === 'atendimento'));
  function toca(m: Marco, de: Origem): void {
    if (m.tipo === 'documento') rota.vai(`/documentos/${m.id}`);
    else if (m.tipo === 'receita') {
      if (sessao.pode('Prescrever')) rota.vai(`/receita/${m.id}`);
    } else pop = { q: 'consulta', i: consultas.findIndex((c) => c.id === m.id), de };
  }
  const grave = $derived(alergias.some((a) => a.gravidade === 'grave'));
</script>

{#if !aberto}
  <button class="lacre cartao carta sobe" style:--i={2} disabled={indo} onclick={abre}>
    <svg class="canal" viewBox="0 0 600 120" preserveAspectRatio="none" aria-hidden="true"><path d="M-10 84C90 84 110 30 210 34S330 96 430 88 540 40 620 44V130H-10Z" /></svg>
    <span class="cadeado"><Icone nome={indo ? 'relogio' : 'cadeado'} t={24} /></span>
    <span class="cresce"><strong>{indo ? 'Abrindo o prontuário' : 'Abrir o prontuário'}</strong><small>Alergias, consultas e receitas de {primeiro(nome)}. A abertura fica registrada com o seu nome e a hora.</small></span>
    <Icone nome="dir" />
  </button>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{:else}
  <section class="abriu" aria-labelledby="t-pront">
    <button class={['alergia sobe', { tem: alergias.length, grave }]} onclick={(e) => (pop = { q: 'alergia', i: 0, de: origemDe(e) })}>
      <Icone nome={alergias.length ? 'alerta' : 'certo'} />
      <span class="cresce"><b>{alergias.length ? `Alergia a ${alergias.map((a) => a.substancia.toLowerCase()).join(', ')}` : 'Nenhuma alergia registrada'}</b><small>{alergias.length ? alergias.map((a) => a.reacao).filter(Boolean).join('. ') || 'Reação não informada' : `Pergunte a ${primeiro(nome)} se isso mudou`}</small></span>
      <Icone nome="dir" t={18} />
    </button>

    {#await import('./Exames.svelte') then { default: Exames }}<div class="cartao mesa"><Exames {id} {vez} {onmudou} /></div>{/await}
    <Arquivos {id} {nome} {vez} {onmudou} />

    <div class="linha larga quebra cab">
      <h2 id="t-pront">O que já aconteceu</h2>
      <div class="linha quebra" role="group" aria-label="Mostrar">
        <button class="pilula" aria-pressed={so === ''} onclick={() => (so = '')}>Tudo</button>
        {#each ['atendimento', 'receita', 'documento'] as const as t (t)}{#if conta(t)}<button class="pilula" aria-pressed={so === t} onclick={() => (so = so === t ? '' : t)}>{NOME[t]}s, {conta(t)}</button>{/if}{/each}
      </div>
    </div>
    {#if n.ultima && n.ids.size}<p class="novo sobe"><b>{plural(n.ids.size, 'coisa nova', 'coisas novas')} para você</b> desde a sua última consulta com {primeiro(nome)}, {faz(dia(n.ultima.quando), sessao.hoje)}.</p>{/if}

    {#if vista.length}
      <ol>
        {#each vista as m, i (m.id)}
          {#if i === 0 || dia(m.quando).slice(0, 4) !== dia(vista[i - 1]!.quando).slice(0, 4)}<li class="ano">{dia(m.quando).slice(0, 4)}</li>{/if}
          <li class={['sobe', { luz: n.ids.has(m.id) }]} style:--i={Math.min(i, 8)}>
            <i class="no"><Icone nome={ICONE[m.tipo]} t={16} /></i>
            <button disabled={m.tipo === 'receita' && !sessao.pode('Prescrever')} onclick={(e) => toca(m, origemDe(e))}>
              <span class="quando">{diaCheio(dia(m.quando)).slice(0, 5)}<small>{faz(dia(m.quando), sessao.hoje)}</small></span>
              <span class="cresce"><b>{m.tipo === 'documento' ? m.texto : `${NOME[m.tipo]}${m.quem ? ` com ${m.quem}` : ''}`}{#if m.situacao === 'aberto'}<em class="etiqueta atencao">aberta</em>{:else if m.situacao === 'rascunho'}<em class="etiqueta atencao">rascunho</em>{:else if m.situacao === 'cancelada' || m.situacao === 'cancelado'}<em class="etiqueta">cancelada</em>{/if}{#if m.id === n.ultima?.id}<em class="etiqueta cor">sua última vez</em>{/if}</b>
                <span class="resumo">{m.tipo === 'documento' ? (m.quem ?? '') : m.texto || 'Sem texto ainda'}</span></span>
            </button>
          </li>
        {/each}
      </ol>
      {#if mais && so !== 'documento'}<button class="bt solto todo" onclick={() => buscaLinha(mais).catch((e) => (erro = recado(e)))}>Ver mais antigos</button>{/if}
    {:else}<p class="apoio vazio">{so ? 'Nada deste tipo.' : `Ainda não há nada aqui. A primeira consulta de ${primeiro(nome)} começa a história.`}</p>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </section>
{/if}

{#if pop?.q === 'alergia'}
  <PopAlergia paciente={id} {alergias} de={pop.de} leitura={!sessao.pode('EditarProntuario')} onfecha={() => (pop = null)} onmuda={buscaAlergias} />
{:else if pop}
  {#await import('../atendimento/PopUltima.svelte') then { default: PopUltima }}
    <PopUltima passos={consultas.slice(pop.i)} de={pop.de} leitura onfecha={() => (pop = null)} onpuxa={() => {}} onmarcas={() => {}} />
  {/await}
{/if}

<style>
  .mesa {
    margin: 14px 0;
    padding: 12px 20px;
  }
  .lacre {
    position: relative;
    display: flex;
    align-items: center;
    gap: 18px;
    width: 100%;
    min-height: 116px;
    padding: 20px 24px;
    overflow: hidden;
    text-align: left;
  }
  .lacre > :global(*) {
    position: relative;
  }
  .lacre .canal {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    fill: var(--suave);
    transition: transform 700ms var(--curva);
    transform: translateY(26px);
  }
  .lacre:hover .canal,
  .lacre:disabled .canal {
    transform: translateY(-30px) scaleY(1.9);
  }
  .cadeado {
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    flex: none;
    border-radius: var(--r-g);
    background: var(--cor);
    color: #fff;
  }
  .lacre strong {
    display: block;
    font-size: 16px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .abriu {
    display: grid;
    gap: 16px;
    animation: abre-lacre 460ms var(--curva);
  }
  @keyframes abre-lacre {
    from {
      opacity: 0;
      clip-path: inset(0 0 60% 0 round 18px);
    }
    to {
      clip-path: inset(-20px);
    }
  }
  .alergia {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 50px;
    padding: 10px 18px;
    border-radius: var(--r-g);
    background: var(--feito-suave);
    color: var(--feito);
    text-align: left;
  }
  .alergia.tem {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .alergia.grave {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .alergia b {
    font-size: 14.5px;
  }
  b {
    font-weight: 600;
  }
  .cab {
    margin-top: 6px;
  }
  .novo {
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  ol {
    position: relative;
    display: grid;
    gap: 2px;
  }
  ol::before {
    content: '';
    position: absolute;
    left: 15px;
    top: 34px;
    bottom: 26px;
    width: 2px;
    background: var(--linha);
  }
  li {
    position: relative;
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .ano {
    padding: 6px 0 2px 42px;
    font-size: 13px;
    font-weight: 600;
    color: var(--tinta-3);
  }
  .no {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    margin-top: 12px;
    border: 3px solid #fff;
    border-radius: 50%;
    background: var(--linha);
    color: var(--tinta-2);
  }
  .luz .no {
    background: var(--ambar);
    color: var(--tinta);
  }
  li button {
    display: flex;
    gap: 16px;
    flex: 1;
    min-width: 0;
    padding: 12px 14px;
    border-radius: var(--r);
    text-align: left;
  }
  li button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  li button:disabled {
    cursor: default;
  }
  .quando {
    width: 92px;
    flex: none;
    font-weight: 500;
  }
  .resumo {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    color: var(--tinta-2);
  }
  em {
    margin-left: 8px;
    font-style: normal;
  }
  .vazio {
    padding: 8px 0 12px;
  }
  @media (max-width: 760px) {
    .lacre {
      gap: 14px;
      padding: 16px;
    }
    li button {
      flex-direction: column;
      gap: 2px;
      padding: 10px 8px;
    }
    em {
      margin-left: 0;
    }
    .quando {
      width: auto;
      display: flex;
      gap: 8px;
      align-items: baseline;
    }
  }
</style>
