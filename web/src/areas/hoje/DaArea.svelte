<script lang="ts">
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { le, recado } from '../../nucleo/api';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaDaSemana, SEMANA, somaDias } from '../../nucleo/tempo';
  import { plural } from '../../nucleo/texto';
  import type { Dia, Id, Instante } from '../../nucleo/tipos';
  import { diz, emOrdem, falta } from '../internacao/regra';
  import { nomeDaTela } from '../sistemas';
  import { ate, faltaOuFaz } from '../tempo';
  import type { AreaId, Internado, Vencendo } from '../tipos';

  /** O que a profissão precisa ver hoje, além da agenda. Sem nada para fazer, o cartão não existe. */
  const { area }: { area: AreaId } = $props();
  const CABEM = 5;
  /** Quantas páginas seguir atrás do que interessa: o começo da lista pode ser só dos colegas. */
  const PAGINAS = 4;
  const POR_SESSAO: AreaId[] = ['psicologia', 'fisioterapia', 'fono', 'terapia_ocupacional', 'estetica', 'podologia'];

  interface EmUso { id: Id; nome: string; situacao: 'rascunho' | 'valendo'; ate: Dia | null; paciente: { id: Id; nome: string } }
  interface Acabando { id: Id; paciente: { id: Id; nome: string }; /** Vazio para quem não lê prontuário. */ nome: string | null; profissional: { id: Id; nome: string } | null; total: number; restam: number }
  interface Linha { id: Id; quem: string; oque: string; quando: string; pede?: boolean; vai: string }
  interface Parte { titulo: string; nota: string; ver: string; vai: string; linhas: Linha[] }

  let planos = $state.raw<EmUso[]>([]);
  let box = $state.raw<Internado[]>([]);
  let doses = $state.raw<Vencendo[]>([]);
  /** As doses que já passaram da data, até uma página. Com `mais`, há outras além dela. */
  let passaram = $state.raw<{ n: number; mais: boolean } | null>(null);
  let fins = $state.raw<Acabando[]>([]);
  let erro = $state('');
  /** O relógio do cuidado é o do servidor. */
  let desvio = $state(0);
  let vez = 0;

  async function paginas<T>(caminho: string, serve: (x: T) => boolean): Promise<T[]> {
    const tudo: T[] = [];
    let c: string | null = null;
    for (let i = 0; i < PAGINAS; i++) {
      const r: { itens: T[]; cursor: string | null } = await le(`${caminho}${c ? `${caminho.includes('?') ? '&' : '?'}cursor=${encodeURIComponent(c)}` : ''}`);
      tudo.push(...r.itens);
      c = r.cursor;
      if (!c || tudo.filter(serve).length >= CABEM) break;
    }
    return tudo;
  }
  const vencendo = (de: Dia | null, ate: Dia): Promise<{ itens: Vencendo[]; cursor: string | null }> => le(`/vacinas/vencendo?${de ? `de=${de}&` : ''}ate=${ate}`);
  /**
   * A nota das atrasadas vem depois do cartão, e nunca o segura. Sem o primeiro dia, o banco lê as doses da clínica desde
   * a primeira: quem já enche a página da semana tem história longa, e os últimos meses costumam bastar para outra página.
   */
  async function contaAtrasadas(v: number, longa: boolean): Promise<void> {
    const ontem = somaDias(sessao.hoje, -1);
    try {
      let r = longa ? await vencendo(somaDias(ontem, -90), ontem) : null;
      if (!r?.cursor) r = await vencendo(null, ontem);
      if (v === vez) passaram = { n: r.itens.length, mais: r.cursor !== null };
    } catch (e) {
      if (v === vez) erro = recado(e);
    }
  }
  const vePlanos = $derived(area === 'nutricao' && sessao.tem('nutricao') && sessao.pode('VerProntuario'));
  const veBox = $derived(area === 'veterinaria' && sessao.tem('internacao') && sessao.pode('VerProntuario'));
  const veDoses = $derived(area === 'veterinaria' && sessao.tem('vacinas') && sessao.pode('VerFichaPaciente'));
  /** A lista é da clínica inteira: com fisioterapia, fono e terapia ocupacional juntas, só a primeira mostra. */
  const veFins = $derived(area === sessao.areas.find((a) => POR_SESSAO.includes(a)) && sessao.tem('sessoes_fisio') && sessao.pode('VerFichaPaciente'));
  /** Quem atende vê os seus. A recepção e a gerência veem os da clínica. */
  const meu = $derived(sessao.pode('EditarProntuario') ? (sessao.eu?.usuario.profissional_id ?? null) : null);
  const minha = (x: Acabando): boolean => !meu || !x.profissional || x.profissional.id === meu;

  async function busca(): Promise<void> {
    const v = ++vez, hoje = sessao.hoje;
    const cada = [
      vePlanos && le<{ itens: EmUso[] }>('/planos-alimentares').then((r) => () => void (planos = r.itens)),
      veBox && le<{ agora: Instante; itens: Internado[] }>('/internacao').then((r) => () => { desvio = Date.parse(r.agora) - sessao.agora; box = r.itens; }),
      veDoses && vencendo(hoje, somaDias(hoje, 7)).then((r) => () => {
        doses = r.itens;
        if (r.itens.length) void contaAtrasadas(v, r.cursor !== null);
        else passaram = null;
      }),
      veFins && paginas<Acabando>('/tratamentos/acabando', minha).then((r) => () => void (fins = r)),
    ].filter((x) => x !== false);
    // Uma parte que falha não esconde a outra.
    const r = await Promise.allSettled(cada);
    if (v !== vez) return;
    erro = '';
    for (const x of r) if (x.status === 'fulfilled') x.value();
    else erro = recado(x.reason);
  }
  $effect(() => {
    void [area, sessao.hoje];
    planos = [];
    box = [];
    doses = [];
    passaram = null;
    fins = [];
    if (!(vePlanos || veBox || veDoses || veFins)) return;
    void busca();
    return vigia(['plano_alimentar', 'internacao', 'vacina', 'tratamento'], () => void busca());
  });

  const agora = $derived(sessao.agora + desvio);
  const diaPerto = (d: Dia): string => (d <= somaDias(sessao.hoje, 1) ? faltaOuFaz(d, sessao.hoje) : SEMANA[diaDaSemana(d)]!);

  /** Quem está para vencer e já tem rascunho aparece uma vez só, e o toque abre o rascunho. */
  const dePlanos = $derived.by((): Parte[] => {
    const rascunho = new Map(planos.filter((p) => p.situacao === 'rascunho').map((p) => [p.paciente.id, p]));
    const vencem = planos.filter((p) => p.situacao === 'valendo' && p.ate !== null && p.ate <= somaDias(sessao.hoje, 14)).sort((a, b) => a.ate!.localeCompare(b.ate!));
    const juntos = new Set(vencem.map((p) => rascunho.get(p.paciente.id)?.id));
    const soltos = planos.filter((p) => p.situacao === 'rascunho' && !juntos.has(p.id));
    const linhas = [
      ...vencem.map((p): Linha => { const r = rascunho.get(p.paciente.id); return { id: p.id, quem: p.paciente.nome, oque: r ? 'o novo está em rascunho' : p.nome, quando: ate(p.ate!, sessao.hoje), pede: p.ate! <= somaDias(sessao.hoje, 7), vai: `/plano/${r?.id ?? p.id}` }; }),
      ...soltos.map((p): Linha => ({ id: p.id, quem: p.paciente.nome, oque: p.nome, quando: 'falta pôr para valer', vai: `/plano/${p.id}` })),
    ];
    return linhas.length ? [{ titulo: vencem.length ? 'Planos para refazer' : 'Planos em rascunho', nota: '', ver: 'Abrir os planos', vai: '/plano', linhas }] : [];
  });
  const daVet = $derived.by((): Parte[] => {
    const dentro = emOrdem(box).map((x): Linha => {
      const c = x.cuidados[0], f = c ? falta(c, agora) : 0;
      return { id: x.id, quem: x.paciente.nome, oque: `${x.box}. ${c?.texto ?? 'Sem cuidado marcado'}`, quando: c ? diz(f) : '', pede: f < 0, vai: '/internacao' };
    });
    const vacinas = doses.map((d): Linha => ({ id: d.id, quem: d.paciente.nome, oque: (d.vacina ?? 'Dose para tomar') + (d.tutor ? `, de ${d.tutor.nome}` : ''), quando: diaPerto(d.proxima_em), vai: '/vacinas' }));
    // Cinco linhas no cartão todo: quem está internado escolhe primeiro, sem expulsar as vacinas.
    const n = Math.min(dentro.length, Math.max(3, CABEM - vacinas.length));
    return [
      { titulo: 'Internados', nota: '', ver: 'Abrir a internação', vai: '/internacao', linhas: dentro.slice(0, n) },
      { titulo: 'Vacinas em 7 dias', nota: passaram?.n ? (passaram.mais ? `${passaram.n} ou mais atrasadas` : plural(passaram.n, 'atrasada', 'atrasadas')) : '', ver: 'Abrir as vacinas', vai: '/vacinas', linhas: vacinas.slice(0, CABEM - n) },
    ].filter((p) => p.linhas.length);
  });
  const dosFins = $derived.by((): Parte[] => {
    const linhas = fins.filter(minha).sort((a, b) => a.restam - b.restam).map((x): Linha => ({ id: x.id, quem: x.paciente.nome, oque: x.nome ?? x.profissional?.nome ?? '', quando: x.restam <= 0 ? `fez as ${x.total}, falta encerrar` : x.restam === 1 ? 'só falta a última' : `faltam ${x.restam} de ${x.total}`, pede: x.restam <= 1, vai: '/tratamentos' }));
    return linhas.length ? [{ titulo: 'Nas últimas sessões', nota: '', ver: `Abrir os ${(nomeDaTela('tratamentos', sessao.areas) ?? 'Tratamentos').toLowerCase()}`, vai: '/tratamentos', linhas }] : [];
  });
  const partes = $derived([...dePlanos, ...daVet, ...dosFins]);
</script>

{#if partes.length || erro}
  <section class="cartao sobe" aria-label={partes.map((p) => p.titulo).join(' e ') || 'Da sua área'}>
    {#each partes as p (p.titulo)}
      <header><h2>{p.titulo}{#if p.nota}<small>{p.nota}</small>{/if}</h2><button class="bt solto" onclick={() => rota.vai(p.vai)}>{p.ver}</button></header>
      <ul>{#each p.linhas.slice(0, CABEM) as x, i (x.id)}<li class="sobe" style:--i={i}><button onclick={() => rota.vai(x.vai)}><span class="cresce"><b class="corta">{x.quem}</b>{#if x.oque}<small class="corta">{x.oque}</small>{/if}</span><span class={['quando', { pede: x.pede }]}>{x.quando}</span></button></li>{/each}</ul>
    {/each}
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  </section>
{/if}

<style>
  section {
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 48px;
    padding: 6px 6px 6px 16px;
  }
  ul + header {
    margin-top: 6px;
    border-top: 1px solid var(--linha-forte);
  }
  h2 {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: 10px;
    font-size: 14px;
  }
  h2 small {
    white-space: nowrap;
    font-weight: 400;
    letter-spacing: 0;
  }
  @media (max-width: 420px) {
    header {
      flex-wrap: wrap;
      column-gap: 4px;
    }
    h2 {
      min-width: min-content;
    }
    h2 small {
      white-space: normal;
    }
  }
  header .bt {
    flex: none;
    color: var(--tinta-2);
    font-weight: 500;
    white-space: nowrap;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 50px;
    padding: 6px 16px;
    border-top: 1px solid var(--linha);
    text-align: left;
    transition: background-color 120ms;
  }
  li button:hover {
    background: var(--nevoa);
  }
  li button:focus-visible {
    outline-offset: -2px;
  }
  b,
  li small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .quando {
    flex: none;
    max-width: 46%;
    color: var(--tinta-2);
    font-size: 13px;
    text-align: right;
  }
  .pede {
    color: var(--atencao);
    font-weight: 600;
  }
  .erro {
    padding: 10px 16px;
  }
</style>
