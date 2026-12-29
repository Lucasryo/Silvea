<script lang="ts" module>
  import { Mesa } from '../mesa.svelte';
  import type { Plano } from '../tipos';
  interface Fazendo { m: Mesa; dia: string; nota: string; conta: string; faltou: string[]; confere: string[] }
  /** O que está sendo montado não some quando a pessoa vai a outra parte da consulta e volta. */
  const FAZENDO = new Map<string, Fazendo>();
</script>

<script lang="ts">
  import { le, pede, recado } from '../../../nucleo/api';
  import { avisos } from '../../../nucleo/avisos.svelte';
  import { uuid7 } from '../../../nucleo/id';
  import { sessao } from '../../../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado, somaDias } from '../../../nucleo/tempo';
  import { lista, primeiro, semAcento } from '../../../nucleo/texto';
  import type { Dia, Id } from '../../../nucleo/tipos';
  import Osso from '../../../pecas/novas/Osso.svelte';
  import { temVoz, voz } from '../../../atendimento/voz.svelte';
  import { escreve } from '../../numero';
  import { conhece, procura } from '../mesa.svelte';
  import Regua from '../Regua.svelte';
  import { COMUNS, porHora } from '../regra';
  import Tabela from '../Tabela.svelte';
  import type { Alimento, Item, Meta, PlanoCurto, Refeicao } from '../tipos';
  import { escolhe, naTabela } from './comum';
  import { comDito, leDia, leDito, noSingular, serve } from './regra';

  /**
   * O que a pessoa comeu num dia. Ela conta, quem atende escreve ou dita do jeito que ouviu, e a comida cai na mesa já com a
   * conta. O que o sistema não achou ou não sabe pesar fica dito, para conferir. Daqui sai o começo do plano.
   */
  interface Curto { id: Id; dia: Dia; kcal: number | null; refeicoes: number; pode_mudar: boolean; versao: number }
  interface Recordatorio extends Plano { dia: Dia; nota: string | null; pode_mudar: boolean }
  interface Props { paciente: Id; nome: string; leitura: boolean; onmudou: () => void; onplano: () => void }
  const { paciente, nome, leitura, onmudou, onplano }: Props = $props();
  let l = $state.raw<Curto[] | null>(null);
  let f = $state.raw<Fazendo | null>(null);
  let dia = $state('');
  let nota = $state('');
  let conta = $state('');
  let faltou = $state<string[]>([]);
  let confere = $state<string[]>([]);
  let vez = $state('');
  let erro = $state('');
  let indo = $state(false);
  let meta: Meta | null = null;
  const pode = $derived(!leitura && sessao.pode('EditarProntuario'));
  const ontem = somaDias(sessao.hoje, -1);

  const vazio = (id: Id, r: Partial<Recordatorio> = {}): Plano => ({ id, paciente_id: paciente, nome: '', situacao: 'rascunho', meta: null, refeicoes: [], orientacoes: null, de: null, ate: null, somas: { total: {}, refeicoes: {}, sem_dado: [] }, por: null, versao: 0, ...r });
  function mostra(x: Fazendo): void {
    f = x;
    [dia, nota, conta, faltou, confere] = [x.dia, x.nota, x.conta, x.faltou, x.confere];
    x.m.meta = meta;
  }
  function novo(): void {
    const m = new Mesa(uuid7(), true);
    m.p = vazio(m.id);
    mostra({ m, dia: ontem, nota: '', conta: '', faltou: [], confere: [] });
  }
  async function abre(id: Id): Promise<void> {
    erro = '';
    try {
      const r = await le<Recordatorio>(`/recordatorios/${id}`);
      const m = new Mesa(id, true);
      conhece(r.alimentos ?? []);
      m.p = vazio(id, { ...r, situacao: r.pode_mudar && pode ? 'rascunho' : 'encerrado', nome: '' });
      m.refeicoes = r.refeicoes;
      mostra({ m, dia: r.dia, nota: r.nota ?? '', conta: '', faltou: [], confere: [] });
    } catch (e) {
      erro = recado(e);
    }
  }
  async function busca(): Promise<void> {
    try {
      l = (await le<{ itens: Curto[] }>(`/pacientes/${paciente}/recordatorios`)).itens;
    } catch (e) {
      erro = recado(e);
      l = [];
    }
  }
  void busca().then(() => {
    const g = FAZENDO.get(paciente);
    if (g) mostra(g);
    else if (l?.[0]) void abre(l[0].id);
    else if (pode) novo();
  });
  // A régua mostra o dia contra a meta do plano que vale: é a pergunta que vem depois de saber o que a pessoa comeu.
  // svelte-ignore state_referenced_locally
  le<{ itens: PlanoCurto[] }>(`/pacientes/${paciente}/planos-alimentares`).then(async (r) => {
    const x = r.itens.find((p) => p.situacao === 'valendo');
    if (!x) return;
    meta = (await le<Plano>(`/planos-alimentares/${x.id}`)).meta;
    if (f) f.m.meta = meta;
  }, () => {});
  const sujo = $derived(Boolean(f && (f.m.estado === 'esperando' || conta.trim() || (f.m.p?.versao && (dia !== f.dia || nota !== f.nota)))));
  $effect(() => () => {
    if (voz.estado !== 'parado') voz.para();
    if (sujo && f) FAZENDO.set(paciente, { ...f, dia, nota, conta, faltou, confere });
    else FAZENDO.delete(paciente);
  });

  async function acha(d: { nome: string }): Promise<Alimento | undefined> {
    const s = noSingular(d.nome), certo = naTabela(s);
    const da = async (q: string): Promise<Alimento[]> => (await procura(q)).filter((a) => serve(a, q));
    const achados = [...await da(d.nome), ...(s === d.nome ? [] : await da(s))];
    // O alimento que a clínica cadastrou com esse nome vale mais do que a tabela.
    const dela = achados.find((a) => a.proprio && semAcento(a.nome) === semAcento(s));
    return dela ?? (certo ? (await procura(certo)).find((a) => a.nome === certo) : undefined) ?? escolhe(achados, s);
  }
  async function poe(e?: SubmitEvent): Promise<void> {
    e?.preventDefault();
    if (voz.estado === 'ouvindo') voz.para();
    const m = f!.m;
    indo = true;
    erro = '';
    const falta: string[] = [], olha: string[] = [];
    try {
      const novas: Refeicao[] = [];
      for (const r of leDia(conta)) {
        const itens: Item[] = [];
        for (const d of r.itens) {
          // "Pão com manteiga" pode ser um alimento só, ou dois.
          let achou = [{ d, a: await acha(d) }];
          if (!achou[0]!.a && / com /i.test(d.nome)) {
            const [antes, ...resto] = d.nome.split(/ com /i);
            const dois = [{ ...d, nome: antes! }, ...resto.flatMap((x) => leDito(x) ?? [])];
            achou = await Promise.all(dois.map(async (y) => ({ d: y, a: await acha(y) })));
          }
          for (const { d: y, a } of achou) {
            if (!a) falta.push(y.nome);
            else {
              const { porcao, certo } = comDito(a, y);
              itens.push({ ...porcao, id: uuid7(), trocas: [] });
              if (!certo) olha.push(`${a.nome.split(',').slice(0, 2).join(',').toLowerCase()}${y.quanto && y.medida ? ` (${escreve(y.quanto)} ${y.medida})` : ''}`);
            }
          }
        }
        novas.push({ id: uuid7(), nome: r.nome, hora: r.hora, itens, nota: null });
      }
      m.mexe(() => {
        const l2 = [...m.refeicoes];
        for (const r of novas) {
          const ja = l2.findIndex((x) => x.nome === r.nome);
          if (ja >= 0) l2[ja] = { ...l2[ja]!, itens: [...l2[ja]!.itens, ...r.itens] };
          else l2.push(r);
        }
        m.refeicoes = porHora(l2);
      });
      [faltou, confere, conta] = [falta, olha, ''];
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  async function faz(g: () => Promise<void>): Promise<void> {
    indo = true;
    erro = '';
    try {
      await g();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const guarda = (): Promise<void> => faz(async () => {
    const m = f!.m, v = m.p!.versao;
    const corpo = { dia, nota: nota.trim() || null, refeicoes: m.refeicoes.map((r) => ({ ...r, nome: r.nome.trim() || 'Refeição' })) };
    const r = await (v ? pede<Recordatorio>('PUT', `/recordatorios/${m.id}`, { versao: v, ...corpo }) : pede<Recordatorio>('POST', `/pacientes/${paciente}/recordatorios`, { id: m.id, ...corpo }, { repete: true }));
    m.p = vazio(m.id, { ...r, situacao: 'rascunho', nome: '' });
    m.estado = 'salvo';
    f = { ...f!, dia, nota };
    avisos.mostra('Dia guardado');
    onmudou();
    await busca();
  });
  const vira = (): Promise<void> => faz(async () => {
    await pede('POST', `/pacientes/${paciente}/planos-alimentares`, { id: uuid7(), nome: 'Plano alimentar', a_partir_de_recordatorio: f!.m.id }, { repete: true });
    avisos.mostra('Plano em rascunho, com o que a pessoa já come');
    onplano();
  });
  const apaga = (): Promise<void> => faz(async () => {
    await pede('DELETE', `/recordatorios/${f!.m.id}`, { versao: f!.m.p!.versao });
    FAZENDO.delete(paciente);
    f = null;
    onmudou();
    await busca();
    if (l?.[0]) await abre(l[0].id);
    else novo();
  });
  const tem = $derived(Boolean(f?.m.refeicoes.some((r) => r.itens.length)));
  const guardado = $derived(Boolean(f?.m.p?.versao));
</script>

<svelte:window onbeforeunload={(e) => { if (sujo) e.preventDefault(); }} />

{#if !l || (!f && !erro && l.length)}<Osso n={5} alto={44} />
{:else}
  <header class="linha larga quebra">
    <h2>{!f ? 'O que comeu' : dia === ontem ? 'O que comeu ontem' : `O que comeu em ${diaCurto(dia)}`}</h2>
    <div class="linha quebra">
      {#if pode && guardado && !sujo}<button class="bt" disabled={indo || !tem} onclick={vira}>Começar o plano daqui</button><button class="bt" onclick={novo}>Outro dia</button>{/if}
      {#if pode && f?.m.edita && (sujo || !guardado)}<button class="bt tinta" disabled={indo || !tem || Boolean(conta.trim())} onclick={guarda}>Guardar o dia</button>{/if}
    </div>
  </header>
  {#if l.length > 1 || (l.length && !guardado)}<div class="linha quebra dias" role="group" aria-label="Dias contados">{#each l as x (x.id)}<button class="pilula" aria-pressed={f?.m.id === x.id} disabled={sujo && f?.m.id !== x.id} title={sujo ? 'Guarde este dia antes' : undefined} onclick={() => abre(x.id)}>{alta(diaFalado(x.dia, sessao.hoje))}{x.kcal === null ? '' : `, ${escreve(x.kcal, 0)} kcal`}</button>{/each}</div>{/if}
  {#if f}
    {const m = $derived(f.m)}
    {#if m.edita}
      <form class="conta" onsubmit={poe}>
        <textarea rows={tem ? 2 : 5} maxlength="6000" data-foco aria-label="O que {primeiro(nome)} contou" bind:value={conta} onkeydown={(e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void poe(); }}
          placeholder={tem ? 'Faltou alguma coisa? Lanche às 16h: uma maçã' : 'Do jeito que a pessoa contou. Café: 1 pão francês com manteiga e um copo de leite. Almoço às 13h: 4 colheres de sopa de arroz, feijão e um bife'}></textarea>
        {#if voz.parcial}<p class="parcial">{voz.parcial}</p>{/if}
        <footer class="linha larga quebra"><span class="linha">{#if temVoz && sessao.tem('ditado')}<button type="button" class="bt solto" aria-pressed={voz.estado === 'ouvindo'} onclick={() => (voz.estado === 'parado' ? void voz.comeca((t) => (conta = `${conta.trimEnd()}${conta.trim() ? ', ' : ''}${t.trim()}`)) : voz.para())}>{voz.estado === 'ouvindo' ? 'Parar de ditar' : 'Ditar'}</button>{/if}
          <label class="linha quando"><span>Dia</span><input class="entrada" type="date" max={sessao.hoje} bind:value={dia} /></label></span>
          <button class={['bt', { tinta: !tem }]} disabled={!conta.trim() || indo}>Pôr na mesa</button></footer>
        {#if voz.estado === 'avisa'}<p class="aviso">A sua voz vai para o serviço de fala do navegador, que devolve o texto. <button type="button" class="bt link" onclick={() => voz.aceita()}>Entendi, ditar</button> <button type="button" class="bt link" onclick={() => voz.para()}>Agora não</button></p>{/if}
        {#if voz.erro}<p class="erro" role="alert">{voz.erro}</p>{/if}
      </form>
    {/if}
    {#if faltou.length}<p class="aviso surge" role="status">Não sei qual é na tabela: {lista(faltou)}. Escolha pela busca da refeição.</p>{/if}
    {#if confere.length}<p class="aviso leve surge" role="status">Confira a quantidade, que ficou no padrão: {lista(confere)}.</p>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if m.refeicoes.length}
      <Regua {m} {vez} onvez={(x) => (vez = x)} />
      {#if m.meta?.kcal}<p class="miudo">A marca na barra é a meta do plano que vale.</p>{/if}
      <Tabela {m} {vez} onvez={(x) => (vez = x)} />
    {/if}
    {#if m.edita}
      <div class="linha quebra" role="group" aria-label="Pôr refeição"><span class="apoio">Pôr</span>{#each COMUNS.filter(([n]) => !m.refeicoes.some((r) => r.nome === n)) as x (x[0])}<button class="pilula" onclick={() => m.novaRefeicao([x])}>{x[0]}</button>{/each}</div>
      <label class="campo"><span>Sobre este dia</span><textarea class="entrada" rows="2" maxlength="2000" placeholder="Foi um dia comum? Comeu fora, dormiu pouco, treinou?" bind:value={nota}></textarea></label>
      {#if guardado}<button class="bt solto fim" disabled={indo} onclick={apaga}>Apagar este dia</button>{/if}
    {:else if nota}<p class="lida">{nota}</p>{/if}
  {:else}<p class="apoio">Nenhum dia contado ainda.</p>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}{/if}
{/if}

<style>
  .dias {
    gap: 6px;
  }
  .conta {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    transition: border-color 180ms, box-shadow 180ms;
  }
  .conta:focus-within {
    border-color: var(--cor);
    box-shadow: 0 0 0 3px var(--suave);
  }
  .conta textarea {
    display: block;
    width: 100%;
    padding: 14px 16px 6px;
    border: 0;
    outline: 0;
    background: none;
    font: inherit;
    font-size: max(var(--campo), 15.5px);
    line-height: 1.6;
    resize: vertical;
  }
  .conta footer {
    padding: 8px 8px 8px 12px;
  }
  .quando {
    gap: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .parcial {
    padding: 0 16px;
    color: var(--tinta-3);
  }
  .aviso {
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .leve {
    background: var(--bandeja);
    color: var(--tinta-2);
  }
  .conta .aviso {
    margin: 0 10px 10px;
  }
  .fim {
    justify-self: start;
  }
  .lida {
    white-space: pre-line;
  }
</style>
