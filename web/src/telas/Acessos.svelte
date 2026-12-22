<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import QuemPrecisa from '../acesso/QuemPrecisa.svelte';
  import Topo from '../config/Topo.svelte';
  import type { Acessos, SessaoAberta } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  /** Quem está dentro agora, juntado por pessoa. O que foge do costume vem primeiro, com a pergunta e as duas saídas. */
  let v = $state.raw<Acessos | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let abertas = $state<Id[]>([]);
  let visto = $state<Id[]>(JSON.parse(sessionStorage.getItem('silvea.acessos') ?? '[]') as Id[]);
  let pop = $state<Origem | null>(null);
  const busca = (): Promise<void> => le<Acessos>('/acessos').then((r) => { v = r; erro = ''; }, (e) => void (erro = recado(e)));
  onMount(() => {
    void busca();
    const t = setInterval(() => document.hidden || void busca(), 60_000);
    return () => clearInterval(t);
  });
  const estranhas = $derived((v?.sessoes ?? []).filter((s) => s.sinais.length && !s.minha && !visto.includes(s.id)));
  const pessoas = $derived.by(() => {
    const m = new Map<Id, SessaoAberta[]>();
    for (const s of v?.sessoes ?? []) m.set(s.pessoa.id, [...(m.get(s.pessoa.id) ?? []), s]);
    return [...m.values()].map((s) => s.sort((a, b) => Number(b.minha) - Number(a.minha) || (a.visto_em < b.visto_em ? 1 : -1))).sort((a, b) => Number(b[0]!.minha) - Number(a[0]!.minha) || a[0]!.pessoa.nome.localeCompare(b[0]!.pessoa.nome, 'pt-BR'));
  });
  const ha = (q: string): number => Math.floor((sessao.agora - Date.parse(q)) / 60_000);
  const dia = (q: string): string => `${diaFalado(partes(q, sessao.fuso).dia, sessao.hoje)}, ${horaDe(q, sessao.fuso)}`;
  const faz = (q: string): string => (ha(q) < 6 ? 'usando agora' : ha(q) < 60 ? `parado há ${ha(q)} min` : dia(q));
  async function encerra(corpo: object, diz: string): Promise<void> {
    indo = true;
    try {
      const r = await pede<{ encerradas: number }>('POST', '/acessos/encerrar', corpo);
      avisos.mostra(r.encerradas ? diz : 'Já tinha saído.');
      await busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
  }
  function foi(s: SessaoAberta): void {
    visto = [...visto, s.id];
    sessionStorage.setItem('silvea.acessos', JSON.stringify(visto));
    if (!estranhas.length) festa.mostra('Tudo conferido', 'Nenhum acesso estranho agora.');
  }
  const ICONE = { pc: 'tela', cel: 'celular', tab: 'celular', outro: 'duvida' } as const;
</script>

<div class="pagina">
  <Topo titulo="Acessos" sub={v ? `${plural(pessoas.length, 'pessoa dentro', 'pessoas dentro')} agora, em ${plural(v.sessoes.length, 'aparelho', 'aparelhos')}.` : ''}>
    <button class="bt" onclick={() => rota.vai('/equipe')}>Quem pode o quê<Icone nome="dir" t={18} /></button>
    {#if v && v.sessoes.length > 1}<button class="bt" onclick={(e) => (pop = origemDe(e))}>Encerrar todos, menos o meu</button>{/if}
  </Topo>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#each estranhas as s, i (s.id)}
    <section class="estranha sobe" style:--i={i}><Icone nome="alerta" t={24} /><div class="cresce"><h2>Alguém entrou como {s.pessoa.nome}, {dia(s.desde)}</h2><p>{s.aparelho.nome}. {s.sinais.map((x) => x.texto.replace(/\.$/, '')).join('. ')}. Pergunte a {primeiro(s.pessoa.nome)} antes de decidir, se puder.</p></div>
      <div class="linha quebra"><button class="bt" onclick={() => foi(s)}>Era {primeiro(s.pessoa.nome)}</button><button class="bt critico" disabled={indo} onclick={() => encerra({ usuario_id: s.pessoa.id }, `${primeiro(s.pessoa.nome)} saiu de todos os aparelhos.`)}>Não era, encerrar</button></div></section>
  {/each}
  {#if v}
    <div class="duas">
      <section><h2>Quem está dentro</h2>
        <ul>{#each pessoas as s, i (s[0]!.pessoa.id)}{const p = $derived(s[0]!.pessoa)}{const aberta = $derived(abertas.includes(p.id) || s.length === 1)}
          <li class="sobe" style:--i={Math.min(i, 8)} animate:flip={{ duration: 280 }}>
            <div class="pessoa"><Rosto nome={p.nome} t={44} vivo={s.some((x) => ha(x.visto_em) < 6)} /><span class="cresce"><b>{p.nome}{s.some((x) => x.minha) ? ', você' : ''}</b><small>{s.length === 1 ? '1 aparelho' : `${s.length} aparelhos, o último ${faz(s[0]!.visto_em)}`}</small></span>
              {#if s.length > 1}<button class="bt solto" aria-expanded={aberta} onclick={() => (abertas = aberta ? abertas.filter((x) => x !== p.id) : [...abertas, p.id])}>{aberta ? 'Recolher' : 'Ver'}<Icone nome={aberta ? 'cima' : 'baixo'} t={16} /></button>{/if}
              {#if !s.some((x) => x.minha)}<button class="bt" disabled={indo} onclick={() => encerra({ usuario_id: p.id }, `${primeiro(p.nome)} saiu de ${s.length === 1 ? 'onde estava' : 'todos os aparelhos'}.`)}>Encerrar</button>{/if}</div>
            {#if aberta}<ul class="aps">{#each s as x (x.id)}<li>
              <span class={['ap', { ruim: x.sinais.length && !visto.includes(x.id) }]}><Icone nome={ICONE[x.aparelho.tipo]} t={18} /></span>
              <span class="cresce"><b class="n">{x.aparelho.nome}</b><small>{x.minha ? 'este aparelho' : faz(x.visto_em)}. Entrou {dia(x.desde)}</small></span>
              {#if s.length > 1 && !x.minha}<button class="bt solto" disabled={indo} onclick={() => encerra({ sessao_id: x.id }, 'Aparelho encerrado.')}>Encerrar</button>{/if}</li>{/each}</ul>{/if}
          </li>{/each}</ul></section>
      <section><h2>Entradas recusadas</h2>
        <ul>{#each v.recusadas as r, i (i)}<li class="recusa sobe" style:--i={i}><b>{r.pessoa?.nome ?? 'E-mail que não é da equipe'}</b><small>Errou {plural(r.tentativas, 'vez', 'vezes')}, {dia(r.ultima_em)}</small>{#if r.presa}<span class="etiqueta atencao">em pausa por alguns minutos</span>{/if}</li>{:else}<li class="recusa apoio">Ninguém errou a senha de forma repetida.</li>{/each}</ul>
        <p class="miudo pausa">Cinco erros seguidos pausam a entrada por alguns minutos, para ninguém entrar por insistência.</p>
        <QuemPrecisa /></section>
    </div>
  {/if}
</div>
{#if pop}<Pop titulo="Encerrar todos os outros?" de={pop} largura={380} onfecha={() => (pop = null)}>{#snippet children(fecha)}<p class="diz">Todo mundo cai agora e entra de novo com a senha. O que estava digitado e não guardado pode se perder: avise antes.</p><button class="bt critico todo" disabled={indo} onclick={async () => { await encerra({ todos_menos_eu: true }, 'Todos saíram, menos você.'); fecha(); }}>Encerrar {plural(v!.sessoes.length - 1, 'aparelho', 'aparelhos')}</button>{/snippet}</Pop>{/if}

<style>
  .estranha {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px 18px;
    margin-bottom: 14px;
    padding: 18px 20px;
    border-radius: var(--r-g);
    background: var(--critico-suave);
  }
  .estranha > :global(svg) {
    flex: none;
    color: var(--critico);
  }
  .estranha .cresce {
    min-width: 240px;
  }
  .estranha h2 {
    color: var(--critico);
    font-size: 15px;
  }
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 280px;
    gap: 48px;
    margin-top: 26px;
  }
  section > ul > li {
    padding: 12px 0;
    border-top: 1px solid var(--linha);
  }
  .duas h2 {
    margin-bottom: 10px;
  }
  .pessoa,
  .aps li {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .aps {
    display: grid;
    gap: 4px;
    margin: 10px 0 2px 58px;
    animation: surge 280ms var(--curva);
  }
  .aps li {
    min-height: var(--alvo);
  }
  .ap {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .ap.ruim {
    background: var(--critico-suave);
    color: var(--critico);
  }
  b {
    display: block;
    font-weight: 600;
  }
  .n {
    font-weight: 500;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .recusa {
    display: grid;
    gap: 4px;
    justify-items: start;
  }
  .pausa {
    margin-top: 12px;
  }
  .diz {
    margin-bottom: 18px;
  }
  @media (max-width: 1000px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
      gap: 32px;
    }
  }
  @media (max-width: 560px) {
    .aps {
      margin-left: 0;
    }
    .pessoa {
      flex-wrap: wrap;
      gap: 8px 12px;
    }
    .pessoa .cresce {
      flex-basis: calc(100% - 60px);
    }
    .pessoa .bt {
      flex: 1;
    }
  }
</style>
