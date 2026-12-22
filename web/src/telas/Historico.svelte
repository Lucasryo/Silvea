<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { detalhes, frase, linhas, olhar, sujeito, tipo, TIPOS, type Tipo } from '../acesso/historico';
  import PopPeca from '../config/PopPeca.svelte';
  import Topo from '../config/Topo.svelte';
  import type { PessoaDaEquipe, Registro } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { fichas } from '../pecas/fichas.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Trecho from '../pecas/Trecho.svelte';

  /** A pergunta é uma frase; a resposta, uma linha do tempo. Só se lê: ninguém edita nem apaga. */
  let v = $state.raw<Registro[]>([]);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let indo = $state(true);
  let gente = $state.raw<{ id: Id; nome: string }[]>([]);
  let quem = $state<Id | null>(null);
  let sobre = $state<{ id: Id; nome: string } | null>(null);
  let que = $state<Tipo | null>(null);
  let pop = $state.raw<{ q: 'que' | 'quem' | 'sobre'; de: Origem } | { q: 'ver'; r: Registro; de: Origem } | null>(null);
  let vez = 0;
  async function busca(mais = false): Promise<void> {
    const meu = ++vez;
    indo = true;
    const p = new URLSearchParams();
    if (quem) p.set('usuario_id', quem);
    if (sobre) p.set('alvo_id', sobre.id);
    try {
      let juntos = mais ? v : [];
      let c = mais ? cursor : null;
      // O assunto se escolhe aqui na tela: se a página veio sem nenhum, busca as próximas, até cinco.
      for (let i = 0; i < 5; i++) {
        if (c) p.set('cursor', c);
        const l = await le<Lista<Registro>>(`/auditoria?${p}`);
        if (meu !== vez) return;
        juntos = [...juntos, ...l.itens];
        c = l.cursor ?? null;
        if (!c || !que || l.itens.some((r) => tipo(r) === que)) break;
      }
      v = juntos;
      cursor = c;
      erro = '';
    } catch (e) {
      if (meu === vez) erro = recado(e);
    }
    if (meu === vez) indo = false;
  }
  $effect(() => {
    void [quem, sobre, que];
    untrack(() => void busca());
  });
  onMount(() => {
    if (sessao.pode('GerenciarUsuarios')) void le<{ itens: PessoaDaEquipe[] }>('/equipe').then((r) => (gente = r.itens), () => {});
  });
  const min = (r: Registro): number => partes(r.quando, sessao.fuso).min;
  const dia = (r: Registro): string => partes(r.quando, sessao.fuso).dia;
  const vista = $derived(que ? v.filter((r) => tipo(r) === que) : v);
  const vistas = $derived(linhas(vista, dia));
  const olhares = $derived(v.map((r) => ({ r, porque: olhar(r, min(r)) })).filter((x) => x.porque).slice(0, 6));
  const contas = $derived.by(() => {
    const m = new Map<string, { id: Id | null; n: number }>();
    for (const r of v) m.set(sujeito(r), { id: r.usuario?.id ?? null, n: (m.get(sujeito(r))?.n ?? 0) + 1 });
    return [...m].map(([nome, c]) => ({ nome, ...c })).sort((a, b) => b.n - a.n).slice(0, 7);
  });
  const lista = $derived(gente.length ? gente : contas.flatMap((c) => (c.id ? [{ id: c.id, nome: c.nome }] : [])));
  $effect(() => {
    // O nome de quem se trata vem da ficha, que não registra leitura de prontuário.
    const ids = new Set(vistas.filter((l) => l.r.alvo === 'paciente' && l.r.alvo_id).map((l) => l.r.alvo_id!));
    if (sessao.pode('VerFichaPaciente')) untrack(() => [...ids].slice(0, 20).forEach((i) => void fichas.busca(i)));
  });
  const nomeDe = (r: Registro): string | null => (r.alvo === 'paciente' && r.alvo_id ? (fichas.de(r.alvo_id)?.nome ?? null) : null);
  const abre = (q: 'que' | 'quem' | 'sobre') => (e: Event): void => void (pop = { q, de: origemDe(e) });
</script>

<div class="pagina">
  <Topo titulo="Quem fez isso?" sub="Tudo que acontece fica escrito aqui. Ninguém muda nem apaga, nem a direção." />
  <p class="pergunta">Mostrar <Trecho onabre={abre('que')}>{TIPOS.find((t) => t.v === que)?.t ?? 'tudo'}</Trecho> de <Trecho onabre={abre('quem')}>{lista.find((g) => g.id === quem)?.nome ?? 'todo mundo'}</Trecho> sobre <Trecho onabre={abre('sobre')}>{sobre?.nome ?? 'qualquer paciente'}</Trecho>. {#if que || quem || sobre}<button class="bt solto" onclick={() => { que = null; quem = null; sobre = null; }}>Limpar</button>{/if}</p>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
  <div class="duas">
    <section aria-busy={indo}>
      <ol>
        {#each vistas as { r, n, quem: q }, i (r.id)}
          {const porque = $derived(olhar(r, min(r)))}
          {#if i === 0 || dia(r) !== dia(vistas[i - 1]!.r)}<li class="dia">{alta(diaFalado(dia(r), sessao.hoje))}</li>{/if}
          <li class={['sobe', { luz: porque }]} style:--i={Math.min(i, 10)}>
            <time>{horaDe(r.quando, sessao.fuso)}</time><i></i>
            <div><p><b>{q}</b> {q === sujeito(r) ? frase(r) : 'entraram no sistema'}{#if nomeDe(r)}{' de '}<Pessoa id={r.alvo_id!} nome={nomeDe(r)!} />{/if}{n > 1 ? `, ${n} vezes` : ''}</p>{#if porque}<small>{porque}</small>{/if}</div>
            <button class="bt solto so" aria-label="Ver o registro das {horaDe(r.quando, sessao.fuso)}" onclick={(e) => (pop = { q: 'ver', r, de: origemDe(e) })}><Icone nome="dir" t={18} /></button>
          </li>
        {:else}{#if !indo}<li class="apoio nada">Nada com esta pergunta. Tente tirar um dos filtros.</li>{/if}{/each}
      </ol>
      {#if cursor}<button class="bt todo" disabled={indo} onclick={() => busca(true)}>Ver mais cedo</button>{/if}
    </section>
    <aside>
      <h2>Merece um olhar</h2>
      <p class="miudo">São lembretes, não acusações. Quase sempre existe uma boa explicação.</p>
      <ul>{#each olhares as { r, porque }, i (r.id)}<li class="sobe" style:--i={i}><button onclick={(e) => (pop = { q: 'ver', r, de: origemDe(e) })}><span class="linha larga"><b class="pq">{porque}</b><time>{horaDe(r.quando, sessao.fuso)}</time></span>{sujeito(r)} {frase(r)}</button></li>{:else}<li class="apoio">Nada fora do comum no que está na tela.</li>{/each}</ul>
      {#if contas.length > 1}<h2>Quem aparece aqui</h2><ul class="contas">{#each contas as c (c.nome)}<li><button disabled={!c.id} aria-pressed={Boolean(quem) && c.id === quem} onclick={() => (quem = quem === c.id ? null : c.id)}>{c.nome}<span>{c.n}</span></button></li>{/each}</ul>{/if}
    </aside>
  </div>
</div>

{#if pop?.q === 'que'}<PopPeca titulo="Mostrar" de={pop.de} valor={que} opcoes={[{ id: null, texto: 'Tudo' }, ...TIPOS.map((t) => ({ id: t.v, texto: alta(t.t) }))]} onfecha={() => (pop = null)} onescolhe={(x) => (que = x as Tipo | null)} />
{:else if pop?.q === 'quem'}<PopPeca titulo="De quem" de={pop.de} valor={quem} opcoes={[{ id: null, texto: 'Todo mundo' }, ...lista.map((g) => ({ id: g.id, texto: g.nome }))]} onfecha={() => (pop = null)} onescolhe={(x) => (quem = x)} />
{:else if pop?.q === 'sobre'}<Pop titulo="Sobre qual paciente" de={pop.de} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="alto"><AchaPaciente foco onescolhe={(p) => { if (p) { sobre = { id: p.id, nome: p.nome_social ?? p.nome }; fecha(); } }} />{#if sobre}<button class="bt solto" onclick={() => { sobre = null; fecha(); }}>Qualquer paciente</button>{/if}</div>{/snippet}</Pop>
{:else if pop?.q === 'ver'}
  {const r = $derived(pop.r)}
  <Pop titulo="{sujeito(r)} {frase(r)}" sub="{alta(diaFalado(dia(r), sessao.hoje))}, {horaDe(r.quando, sessao.fuso)}" de={pop.de} largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <dl>{#if nomeDe(r)}<dt>Paciente</dt><dd>{nomeDe(r)}</dd>{/if}{#each detalhes(r.detalhe) as d (d.nome)}<dt>{d.nome}</dt><dd>{d.valor}</dd>{/each}<dt>Registro</dt><dd class="miudo">{r.id}</dd></dl>
      <div class="linha quebra">{#if r.usuario}<button class="bt" onclick={() => { quem = r.usuario!.id; fecha(); }}>Tudo de {r.usuario.nome}</button>{/if}{#if r.alvo_id && nomeDe(r)}<button class="bt" onclick={() => { sobre = { id: r.alvo_id!, nome: nomeDe(r)! }; fecha(); }}>Tudo sobre {nomeDe(r)}</button>{/if}</div>
    {/snippet}
  </Pop>
{/if}

<style>
  .pergunta {
    margin-bottom: 26px;
    font-size: 17px;
    font-weight: 500;
    line-height: 1.7;
    letter-spacing: -0.015em;
  }
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 56px;
    align-items: start;
  }
  .dia {
    padding: 20px 0 6px;
    font-weight: 600;
  }
  li.dia:first-child {
    padding-top: 0;
  }
  ol li:not(.dia, .nada) {
    display: grid;
    grid-template-columns: 48px 20px minmax(0, 1fr) 44px;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
  }
  time {
    font-size: 13px;
    color: var(--tinta-2);
    font-variant-numeric: tabular-nums;
  }
  ol i {
    position: relative;
    align-self: stretch;
    background: linear-gradient(var(--suave), var(--suave)) center / 6px 100% no-repeat;
  }
  ol i::after {
    content: '';
    position: absolute;
    top: 50%;
    left: 50%;
    width: 13px;
    height: 13px;
    border: 2px solid color-mix(in srgb, var(--cor) 55%, #fff);
    border-radius: 50%;
    background: #fff;
    transform: translate(-50%, -50%);
  }
  .luz i::after {
    border-color: var(--atencao);
    background: var(--ambar);
  }
  b {
    font-weight: 600;
  }
  small,
  .pq {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--atencao);
  }
  aside h2 {
    font-size: 15px;
  }
  aside ul {
    margin: 10px 0 28px;
  }
  aside li {
    border-top: 1px solid var(--linha);
  }
  aside li.apoio {
    padding: 12px 0;
  }
  aside button {
    display: block;
    width: 100%;
    min-height: var(--alvo);
    padding: 10px 0;
    text-align: left;
  }
  aside button:hover:not(:disabled) {
    color: var(--link);
  }
  .contas button {
    display: flex;
    justify-content: space-between;
  }
  .contas [aria-pressed='true'] {
    color: var(--link);
    font-weight: 600;
  }
  .contas button:disabled {
    opacity: 1;
    cursor: default;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 8px 18px;
    margin-bottom: 18px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .nada {
    padding: 20px 0;
  }
  .alto {
    min-height: 260px;
  }
  @media (max-width: 1100px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
      gap: 32px;
    }
  }
  @media (max-width: 560px) {
    ol li:not(.dia, .nada) {
      gap: 6px;
    }
  }
</style>
