<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { detalhes, frase, linhas, olhar, sujeito, tipo, TIPOS, type Tipo } from '../acesso/historico';
  import PopPeca from '../config/PopPeca.svelte';
  import type { PessoaDaEquipe, Registro } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { fichas } from '../pecas/fichas.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** Quem fez o quê, a que horas e com quem. Só se lê: ninguém edita nem apaga. */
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
  let aba = $state<'tudo' | 'olhar'>('tudo');
  const doTipo = $derived(que ? v.filter((r) => tipo(r) === que) : v);
  const olhares = $derived(doTipo.filter((r) => olhar(r, min(r))));
  const vista = $derived(aba === 'olhar' ? olhares : doTipo);
  const vistas = $derived(linhas(vista, dia));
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

<Faixa>
  <Abas nome="Quais registros" opcoes={[{ v: 'tudo', t: 'Tudo' }, { v: 'olhar', t: 'Merece um olhar', n: olhares.length }]} valor={aba} onmuda={(x) => (aba = x)} naFaixa />
  <span class="cresce"></span>
  <button class={['bt', { posto: que }]} onclick={abre('que')}>{que ? alta(TIPOS.find((t) => t.v === que)!.t) : 'Assunto'}<Icone nome="baixo" t={15} /></button>
  <button class={['bt', { posto: quem }]} onclick={abre('quem')}>{quem ? (lista.find((g) => g.id === quem)?.nome ?? 'Uma pessoa') : 'Pessoa'}<Icone nome="baixo" t={15} /></button>
  <button class={['bt', { posto: sobre }]} onclick={abre('sobre')}>{sobre?.nome ?? 'Paciente'}<Icone nome="baixo" t={15} /></button>
  {#if que || quem || sobre}<button class="bt solto" onclick={() => { que = null; quem = null; sobre = null; }}>Limpar</button>{/if}
</Faixa>
<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
  {#if !vistas.length && indo}<Osso n={12} />
  {:else if !vistas.length && !erro}<Vazio titulo={aba === 'olhar' ? 'Nada fora do comum' : 'Nada com estes filtros'} texto={aba === 'olhar' ? 'Aqui entra o que foi cancelado depois de assinado, planilha que saiu do sistema, prontuário aberto fora do horário e mudança de acesso.' : 'Tire um dos filtros ou procure mais cedo.'} />
  {:else if vistas.length}
    <div aria-busy={indo}>
      <Tabela nome="Histórico">
        {#snippet alto()}<th>Hora</th><th>Quem</th><th>O que fez</th><th>Paciente</th><th><span class="so-leitor">Aviso</span></th>{/snippet}
        {#snippet linhas()}
          {#each vistas as { r, n, quem: q }, i (r.id)}
            {const porque = $derived(olhar(r, min(r)))}
            {const f = $derived(alta(q === sujeito(r) ? frase(r) : 'entraram no sistema'))}
            {#if i === 0 || dia(r) !== dia(vistas[i - 1]!.r)}<tr class="dia"><td class="inteira" colspan="5">{alta(diaFalado(dia(r), sessao.hoje))}</td></tr>{/if}
            <tr class="toca" onclick={naLinha((e) => (pop = { q: 'ver', r, de: origemDe(e) }))}>
              <td class="dois apagado">{horaDe(r.quando, sessao.fuso)}</td>
              <td class="tres pessoa">{q}</td>
              <td class="um"><button class="nome" onclick={(e) => (pop = { q: 'ver', r, de: origemDe(e) })}>{f}{#if n > 1}<span>{n} vezes</span>{/if}</button></td>
              <td>{#if nomeDe(r)}<Pessoa id={r.alvo_id!} nome={nomeDe(r)!} />{/if}</td>
              <td class="quatro">{#if porque}<span class="etiqueta atencao">{porque}</span>{/if}</td>
            </tr>
          {/each}
        {/snippet}
      </Tabela>
    </div>
  {/if}
  {#if cursor}<button class="bt mais" disabled={indo} onclick={() => busca(true)}>{indo ? 'Buscando' : 'Ver mais cedo'}</button>{/if}
  <p class="miudo pe">Tudo que acontece fica escrito aqui. Ninguém muda nem apaga, nem a direção.{aba === 'olhar' ? ' São lembretes, não acusações: quase sempre existe uma boa explicação.' : ''}</p>
</div>

{#if pop?.q === 'que'}<PopPeca titulo="Mostrar" de={pop.de} valor={que} opcoes={[{ id: null, texto: 'Tudo' }, ...TIPOS.map((t) => ({ id: t.v, texto: alta(t.t) }))]} onfecha={() => (pop = null)} onescolhe={(x) => (que = x as Tipo | null)} />
{:else if pop?.q === 'quem'}<PopPeca titulo="De quem" de={pop.de} valor={quem} opcoes={[{ id: null, texto: 'Todo mundo' }, ...lista.map((g) => ({ id: g.id, texto: g.nome }))]} onfecha={() => (pop = null)} onescolhe={(x) => (quem = x)} />
{:else if pop?.q === 'sobre'}<Pop titulo="Sobre qual paciente" de={pop.de} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="alto"><AchaPaciente foco onescolhe={(p) => { if (p) { sobre = { id: p.id, nome: p.nome_social ?? p.nome }; fecha(); } }} />{#if sobre}<button class="bt solto" onclick={() => { sobre = null; fecha(); }}>Qualquer paciente</button>{/if}</div>{/snippet}</Pop>
{:else if pop?.q === 'ver'}
  {const r = $derived(pop.r)}
  <Pop titulo="{sujeito(r)} {frase(r)}" sub="{alta(diaFalado(dia(r), sessao.hoje))}, {horaDe(r.quando, sessao.fuso)}" de={pop.de} tipo="gaveta" largura={440} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <dl>{#if nomeDe(r)}<dt>Paciente</dt><dd>{nomeDe(r)}</dd>{/if}{#each detalhes(r.detalhe) as d (d.nome)}<dt>{d.nome}</dt><dd>{d.valor}</dd>{/each}<dt>Registro</dt><dd class="miudo">{r.id}</dd></dl>
      <div class="linha quebra">{#if r.usuario}<button class="bt" onclick={() => { quem = r.usuario!.id; fecha(); }}>Tudo de {r.usuario.nome}</button>{/if}{#if r.alvo_id && nomeDe(r)}<button class="bt" onclick={() => { sobre = { id: r.alvo_id!, nome: nomeDe(r)! }; fecha(); }}>Tudo sobre {nomeDe(r)}</button>{/if}</div>
    {/snippet}
  </Pop>
{/if}

<style>
  .posto {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .bt {
    max-width: 210px;
    overflow: hidden;
    white-space: nowrap;
  }
  .nome {
    text-align: left;
    white-space: nowrap;
  }
  td.um .nome {
    font-weight: 500;
  }
  .pessoa {
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mais {
    display: flex;
    margin: 14px auto 0;
  }
  .pe {
    margin-top: 14px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 10px 20px;
    margin-bottom: 20px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .alto {
    min-height: 260px;
  }
</style>
