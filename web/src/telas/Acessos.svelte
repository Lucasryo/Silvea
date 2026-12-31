<script lang="ts">
  import { naAba } from '../nucleo/caixa';
  import { onMount } from 'svelte';
  import { juntaEstranhas, sinaisDe } from '../acesso/estranhas';
  import PopAparelhos from '../acesso/PopAparelhos.svelte';
  import QuemPrecisa from '../acesso/QuemPrecisa.svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import type { Acessos, SessaoAberta } from '../gestao/tipos';
  import { CARGOS } from '../modulos/regra';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** Quem está dentro agora, juntado por pessoa. O que foge do costume vem primeiro, com a pergunta e as duas saídas. */
  let v = $state.raw<Acessos | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let aba = $state<'dentro' | 'recusadas' | 'chave'>('dentro');
  let visto = $state<Id[]>(JSON.parse(naAba.le('silvea.acessos') ?? '[]') as Id[]);
  let pop = $state.raw<{ q: 'todos'; de: Origem } | { q: 'pessoa'; id: Id; de: Origem } | null>(null);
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
  const faz = (q: string): string => (ha(q) < 6 ? 'agora' : ha(q) < 60 ? `há ${ha(q)} min` : dia(q));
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
  function foi(g: SessaoAberta[]): void {
    visto = [...visto, ...g.map((s) => s.id)];
    naAba.poe('silvea.acessos', JSON.stringify(visto));
    if (!estranhas.length) festa.mostra('Tudo conferido', 'Nenhum acesso estranho agora.');
  }
  const alvo = $derived(pop?.q === 'pessoa' ? (pessoas.find((s) => s[0]!.pessoa.id === (pop as { id: Id }).id) ?? null) : null);
  const abre = (id: Id) => (e: MouseEvent): void => void (pop = { q: 'pessoa', id, de: origemDe(e) });
  const cargo = (c: string): string => CARGOS.find((x) => x.v === c)?.t ?? c;
</script>

<Faixa>
  <Abas nome="Acessos" opcoes={[{ v: 'dentro', t: 'Dentro agora', n: v ? pessoas.length : undefined, ponto: estranhas.length > 0 }, { v: 'recusadas', t: 'Recusadas', n: v?.recusadas.length }, { v: 'chave', t: 'Segunda chave' }]} valor={aba} onmuda={(x) => (aba = x)} naFaixa />
  <span class="cresce"></span>
  {#if aba === 'dentro' && v && v.sessoes.length > 1}<button class="bt" onclick={(e) => (pop = { q: 'todos', de: origemDe(e) })}>Encerrar os outros</button>{/if}
</Faixa>
<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if !v}{#if !erro}<Osso n={5} />{/if}
  {:else if aba === 'dentro'}
    <div class="pilha">
      {#if estranhas.length}
        <Grupo titulo="Fora do costume" sub="Pergunte à pessoa antes de decidir, se puder">
          {#each juntaEstranhas(estranhas) as g (g[0]!.id)}{const s = $derived(g[0]!)}
            <Item nome="Alguém entrou como {s.pessoa.nome}{g.length > 1 ? ` ${g.length} vezes` : ''}, {g.length > 1 ? `a última ${dia(s.desde)}` : dia(s.desde)}" diz="{s.aparelho.nome}. {sinaisDe(g)}." tom="atencao"><span class="linha quebra saidas"><button class="bt" onclick={() => foi(g)}>Era {primeiro(s.pessoa.nome)}</button><button class="bt critico" disabled={indo} onclick={() => encerra({ usuario_id: s.pessoa.id }, `${primeiro(s.pessoa.nome)} saiu de todos os aparelhos.`)}>Não era, encerrar</button></span></Item>
          {/each}
        </Grupo>
      {/if}
      <Tabela nome="Quem está dentro">
        {#snippet alto()}<th>Pessoa</th><th>Aparelhos</th><th>Usou</th><th class="larga">Entrou</th><th class="acao"><span class="so-leitor">Ação</span></th>{/snippet}
        {#snippet linhas()}
          {#each pessoas as s (s[0]!.pessoa.id)}
            {const p = $derived(s[0]!.pessoa)}{const minha = $derived(s.some((x) => x.minha))}
            <tr data-id={p.id} class="toca" onclick={naLinha(abre(p.id))}>
              <td class="um"><Quem nome="{p.nome}{minha ? ', você' : ''}" sub={cargo(p.cargo)} rosto={p.nome} vivo={s.some((x) => ha(x.visto_em) < 6)} onabre={abre(p.id)} /></td>
              <td class="tres">{s.length === 1 ? s[0]!.aparelho.nome : `${s.length} aparelhos`}</td>
              <td class="quatro">{alta(faz(s.reduce((m, x) => (x.visto_em > m ? x.visto_em : m), '')))}</td>
              <td class="larga apagado">{alta(dia(s.reduce((m, x) => (x.desde > m ? x.desde : m), '')))}</td>
              <td class="acao">{#if !minha}<button class="bt" disabled={indo} onclick={() => encerra({ usuario_id: p.id }, `${primeiro(p.nome)} saiu de ${s.length === 1 ? 'onde estava' : 'todos os aparelhos'}.`)}>Encerrar</button>{/if}</td>
            </tr>
          {/each}
        {/snippet}
      </Tabela>
      <p class="miudo">{plural(v.sessoes.length, 'aparelho aberto', 'aparelhos abertos')} no total. Atualiza sozinho a cada minuto.</p>
    </div>
  {:else if aba === 'recusadas'}
    {#if v.recusadas.length}
      <Tabela nome="Entradas recusadas">
        {#snippet alto()}<th>Quem tentou</th><th>Erros</th><th>Última vez</th><th>Situação</th>{/snippet}
        {#snippet linhas()}{#each v!.recusadas as r, i (i)}<tr><td class="um"><span class="nome">{r.pessoa?.nome ?? 'E-mail que não é da equipe'}</span></td><td class="dois">{plural(r.tentativas, 'vez', 'vezes')}</td><td class="tres">{alta(dia(r.ultima_em))}</td><td class="quatro">{#if r.presa}<span class="etiqueta atencao">Em pausa</span>{:else}<span class="etiqueta">Liberada</span>{/if}</td></tr>{/each}{/snippet}
      </Tabela>
      <p class="miudo nota">Cinco erros seguidos pausam a entrada por alguns minutos, para ninguém entrar por insistência.</p>
    {:else}<Vazio titulo="Ninguém errou a senha de forma repetida" texto="Cinco erros seguidos pausam a entrada por alguns minutos e aparecem aqui, com nome e hora." />{/if}
  {:else}<QuemPrecisa />{/if}
</div>

{#if pop?.q === 'todos'}<Pop titulo="Encerrar todos os outros?" de={pop.de} largura={380} onfecha={() => (pop = null)}>{#snippet children(fecha)}<p class="diz">Todo mundo cai agora e entra de novo com a senha. O que estava digitado e não guardado pode se perder: avise antes.</p><button class="bt critico todo" disabled={indo} onclick={async () => { await encerra({ todos_menos_eu: true }, 'Todos saíram, menos você.'); fecha(); }}>Encerrar {plural(v!.sessoes.length - 1, 'aparelho', 'aparelhos')}</button>{/snippet}</Pop>
{:else if pop?.q === 'pessoa' && alvo}<PopAparelhos sessoes={alvo} {visto} {indo} {dia} {faz} de={pop.de} onfecha={() => (pop = null)} onencerra={encerra} />{/if}

<style>
  .saidas {
    justify-content: flex-end;
    gap: 6px;
  }
  .nota {
    margin-top: 12px;
  }
  .diz {
    margin-bottom: 16px;
  }
</style>
