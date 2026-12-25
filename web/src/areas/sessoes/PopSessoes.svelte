<script lang="ts">
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos, festa } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../../nucleo/tempo';
  import { plural, primeiro } from '../../nucleo/texto';
  import type { Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import type { Sessao, Tratamento } from '../tipos';
  import Metas from './Metas.svelte';

  /** O tratamento como uma fila de sessões: cada uma tem o seu lugar, com o dia. A de hoje se marca num toque. */
  const { paciente, nome, atendimento, de, onfecha, onmudou }: { paciente: string; nome: string; atendimento: string | null; de?: Origem | undefined; onfecha: () => void; onmudou?: () => void } = $props();
  let l = $state.raw<Tratamento[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let novo = $state<{ id: string; nome: string; total: string; objetivo: string } | null>(null);
  let notaDe = $state('');
  let nota = $state('');
  const edita = sessao.pode('EditarProntuario');
  async function busca(): Promise<void> {
    try {
      l = (await le<{ itens: Tratamento[] }>(`/pacientes/${paciente}/tratamentos`)).itens;
    } catch (e) {
      erro = recado(e);
    }
  }
  void busca();
  const ordem = $derived([...(l ?? [])].sort((a, b) => Number(b.situacao === 'andando') - Number(a.situacao === 'andando')));
  const dia = (s: Sessao): string => partes(s.quando, sessao.fuso).dia;
  const deHoje = (t: Tratamento): Sessao | undefined => t.sessoes.find((s) => (atendimento && s.atendimento_id === atendimento) || dia(s) === sessao.hoje);
  /** Uma casa por sessão feita, no lugar dela; falta fica entre elas sem gastar sessão. */
  const casas = (t: Tratamento): { s?: Sessao; n?: number; vez?: boolean }[] => {
    let n = 0;
    const r: { s?: Sessao; n?: number; vez?: boolean }[] = t.sessoes.map((s) => (s.como === 'feita' ? { s, n: ++n } : { s }));
    const hoje = Boolean(deHoje(t));
    for (let i = n + 1; i <= t.total; i++) r.push({ n: i, vez: i === n + 1 && !hoje && t.situacao === 'andando' });
    return r;
  };
  const troca = (t: Tratamento): void => void (l = l!.map((x) => (x.id === t.id ? t : x)));
  async function faz(f: () => Promise<void>): Promise<void> {
    indo = true;
    erro = '';
    try {
      await f();
      onmudou?.();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const marca = (t: Tratamento, como: Sessao['como']): Promise<void> =>
    faz(async () => {
      const r = await pede<Tratamento>('POST', `/tratamentos/${t.id}/sessoes`, { id: uuid7(), como, atendimento_id: atendimento, nota: (notaDe === t.id && nota.trim()) || null }, { repete: true });
      troca(r);
      nota = notaDe = '';
      if (como === 'feita' && r.feitas >= r.total) festa.mostra(`${r.nome}: as ${r.total} sessões`, `${primeiro(nome)} chegou ao fim do tratamento`);
    });
  const tira = (t: Tratamento, s: Sessao): Promise<void> => faz(async () => troca(await pede<Tratamento>('DELETE', `/tratamentos/${t.id}/sessoes/${s.id}`, { versao: t.versao })));
  const muda = (t: Tratamento, p: Partial<Pick<Tratamento, 'situacao' | 'total'>>): Promise<void> =>
    faz(async () => {
      troca(await pede<Tratamento>('PATCH', `/tratamentos/${t.id}`, { versao: t.versao, ...p }));
      if (p.situacao === 'parado') avisos.mostra(`${t.nome}: parado`);
    });
  function cria(e: SubmitEvent): void {
    e.preventDefault();
    const total = Number(novo!.total);
    if (!novo!.nome.trim()) return void (erro = 'Dê um nome ao tratamento.');
    if (!Number.isInteger(total) || total < 1 || total > 200) return void (erro = 'Quantas sessões? De 1 a 200.');
    void faz(async () => {
      const t = await pede<Tratamento>('POST', `/pacientes/${paciente}/tratamentos`, { id: novo!.id, nome: novo!.nome.trim(), total, objetivo: novo!.objetivo.trim() || null, ...(sessao.eu?.usuario.profissional_id && { profissional_id: sessao.eu.usuario.profissional_id }) }, { repete: true });
      l = [t, ...(l ?? [])];
      novo = null;
    });
  }
  const comeca = (): void => void ((erro = ''), (novo = { id: uuid7(), nome: '', total: '10', objetivo: '' }));
</script>

<Pop capa="sessoes" titulo="Sessões contadas" sub={nome} {de} tipo="gaveta" largura={520} {onfecha}>
  {#snippet children()}
    {#if novo}
      <form class="pilha sobe" onsubmit={cria}>
        <label class="campo"><span>O que vai tratar</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" bind:value={novo.nome} autofocus autocomplete="off" maxlength="80" placeholder="Joelho direito, depois da cirurgia" /></label>
        <div class="campo"><label for="total-s">Quantas sessões</label><div class="linha quebra"><input id="total-s" class="entrada curta" inputmode="numeric" maxlength="3" bind:value={novo.total} />{#each ['5', '10', '20'] as n (n)}<button type="button" class="pilula" aria-pressed={novo.total === n} onclick={() => (novo!.total = n)}>{n}</button>{/each}</div></div>
        <label class="campo"><span>Aonde quer chegar</span><textarea class="entrada" rows="2" bind:value={novo.objetivo} maxlength="500" placeholder="Voltar a subir escada sem dor"></textarea></label>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha"><button type="button" class="bt cresce" onclick={() => (novo = null)}>Voltar</button><button class="bt tinta cresce" disabled={indo}>Começar</button></div>
      </form>
    {:else}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !l}<Osso n={3} alto={64} />{:else if !l.length}<p class="apoio vazio">Aqui fica a conta das sessões: a de hoje, as que faltam e o dia de cada uma. Ela também aparece na agenda.</p>{/if}
      {#each ordem as t (t.id)}
        {const h = $derived(deHoje(t))}
        {const anda = $derived(t.situacao === 'andando')}
        <section class={['sobe', { quieto: !anda }]}>
          <header class="linha larga"><div><h3>{t.nome}</h3><p class="apoio">{t.situacao === 'terminado' ? `Terminou as ${t.total}` : t.situacao === 'parado' ? `Parado na ${t.feitas} de ${t.total}` : `${t.feitas} de ${t.total} feitas`}{t.faltas ? `, ${plural(t.faltas, 'falta', 'faltas')}` : ''}{t.profissional ? `. Com ${t.profissional.nome}` : ''}</p></div>
            {#if edita && anda}<button class="bt solto" disabled={indo} onclick={() => muda(t, { situacao: 'parado' })}>Parar</button>{:else if edita && t.situacao === 'parado'}<button class="bt solto" disabled={indo} onclick={() => muda(t, { situacao: 'andando' })}>Retomar</button>{/if}</header>
          <ol>{#each casas(t) as c, i (c.s?.id ?? `n${c.n}`)}<li class={[c.s?.como ?? 'falta-fazer', { vez: c.vez }]} style:--i={Math.min(i, 24)} title={c.s?.nota ?? undefined}><b>{c.n ?? (c.s?.como === 'faltou' ? 'faltou' : 'desmarcou')}</b><small>{c.s ? diaCurto(dia(c.s)) : c.vez ? 'agora' : ''}</small></li>{/each}</ol>
          {#if t.objetivo}<p class="obj"><span>Aonde quer chegar</span>{t.objetivo}</p>{/if}
          {#if anda || t.metas?.total}<Metas tratamento={t.id} {atendimento} edita={edita && anda} />{/if}
          {#if edita && anda}
            {#if h}<div class="linha larga hoje"><span>Hoje: {h.como === 'feita' ? 'sessão feita' : h.como}{h.nota ? `. ${h.nota}` : ''}</span><button class="bt solto" disabled={indo} onclick={() => tira(t, h)}>Tirar a de hoje</button></div>
            {:else}
              {#if notaDe === t.id}<label class="campo sobe"><span>O que foi feito, em uma linha</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" bind:value={nota} maxlength="300" autofocus autocomplete="off" /></label>{/if}
              <div class="linha quebra acoes"><button class="bt tinta" data-foco disabled={indo} onclick={() => marca(t, 'feita')}>Fez a sessão {t.feitas + 1}</button><button class="bt" disabled={indo} onclick={() => marca(t, 'faltou')}>Faltou</button><button class="bt" disabled={indo} onclick={() => marca(t, 'desmarcou')}>Desmarcou</button>{#if notaDe !== t.id}<button class="bt solto" onclick={() => { notaDe = t.id; nota = ''; }}>Com uma nota</button>{/if}<button class="bt solto" disabled={indo} onclick={() => muda(t, { total: t.total + 1 })}>Mais uma sessão</button></div>
            {/if}
          {/if}
        </section>
      {/each}
      {#if edita && l}<button class={['bt', { tinta: !l.length }]} data-foco={!l.length || undefined} onclick={comeca}>{l.length ? 'Outro tratamento' : 'Começar um tratamento'}</button>{/if}
    {/if}
  {/snippet}
</Pop>

<style>
  section {
    margin-bottom: 18px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--linha);
  }
  h3 {
    font-size: 15px;
  }
  .vazio {
    margin-bottom: 14px;
  }
  ol {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(44px, 1fr));
    gap: 5px;
    margin: 12px 0;
  }
  li {
    display: grid;
    align-content: center;
    justify-items: center;
    height: 44px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    color: var(--tinta-3);
    line-height: 1.2;
  }
  li b {
    font-weight: 600;
  }
  li small {
    min-height: 14px;
    font-size: 11px;
  }
  .feita {
    border-color: var(--feito);
    background: var(--feito);
    color: var(--papel);
  }
  .vez {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .faltou,
  .desmarcou {
    border-style: dashed;
    color: var(--atencao);
  }
  .faltou b,
  .desmarcou b {
    font-size: 11px;
  }
  .desmarcou {
    color: var(--tinta-2);
  }
  .quieto ol {
    opacity: 0.65;
  }
  .obj {
    margin-bottom: 12px;
  }
  .obj span {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .hoje {
    padding: 4px 4px 4px 12px;
    border-radius: var(--r);
    background: var(--feito-suave);
  }
  .acoes {
    gap: 6px;
    margin-top: 10px;
  }
  .curta {
    width: 72px;
  }
  .campo label {
    font-size: 13px;
  }
</style>
