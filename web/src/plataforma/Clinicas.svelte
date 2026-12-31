<script lang="ts">
  import { posso } from './posso.svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { partes } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { cabem, FUSO, muda, paga, pagou, PASSOS, pior, precoReal, saude, SITUACAO, usou, type Mudanca } from './dados';
  import Saude from './Saude.svelte';
  import { nomeDoTipo, TIPOS } from './tipos';
  import { SISTEMAS } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';

  interface Props { casas: ClinicaDaPlataforma[]; planos: Plano[]; abre?: string | null; onmudou: (c: ClinicaDaPlataforma) => void; onvelha: () => void }
  const { casas, planos, abre = null, onmudou, onvelha }: Props = $props();
  const agora = Date.now();
  const hoje = partes(agora, FUSO).dia;
  type Aba = 'todas' | 'pedem' | 'chegando' | 'fora';
  let aba = $state<Aba>('todas');
  let busca = $state('');
  /** Só os tipos que alguma clínica usa: filtro que não acha ninguém não ajuda. */
  let tipo = $state<AreaId | ''>('');
  const tipos = $derived(TIPOS.map((a) => ({ a, n: casas.filter((c) => c.areas.ids.includes(a)).length })).filter((x) => x.n));
  let pop = $state.raw<{ q: 'nova' | 'avisa' | Id; de?: Origem } | null>(null);
  /** O endereço abre a ficha, e a parte dela: `clinicas/<id>/limites`. */
  const parte = $derived(abre?.split('/')[1] ?? null);
  $effect(() => {
    if (abre) pop = { q: abre.split('/')[0]! };
  });
  function fecha(): void {
    pop = null;
    if (abre) location.replace('#clinicas');
  }
  const planoDe = (c: ClinicaDaPlataforma): Plano | undefined => planos.find((p) => p.id === c.plano.id);
  const linhas = $derived(casas.map((c) => ({ c, ate: cabem(c, planoDe(c)?.usuarios_ate) })).map(({ c, ate }) => ({ c, ate, s: saude(c, ate, agora) })).sort((a, b) => pior(a.s, b.s) || a.c.nome.localeCompare(b.c.nome, 'pt-BR')));
  type Linha = (typeof linhas)[number];
  const CABE: Record<Aba, (l: Linha) => boolean> = { todas: () => true, pedem: (l) => l.s.nivel === 'mal' || l.s.nivel === 'olhar' || l.c.pedidos.length > 0 || (l.s.nivel !== 'fora' && pagou(l.c, hoje).tom === 'critico'), chegando: (l) => l.c.situacao === 'implantacao', fora: (l) => l.s.nivel === 'fora' };
  const quantas = (a: Aba): number => linhas.filter(CABE[a]).length;
  const vistas = $derived(linhas.filter((l) => CABE[aba](l) && (!tipo || l.c.areas.ids.includes(tipo)) && semAcento(`${nomeDoTipo(l.c.areas.ids)} ${l.c.nome} ${l.c.slug} ${l.c.responsavel} ${l.c.area ?? ''}`).includes(semAcento(busca.trim()))));
  const aberta = $derived(casas.find((c) => c.id === pop?.q));
  const pagam = $derived(linhas.filter((l) => paga(l.c)));

  /** O que estava antes fica no Desfazer. Sem `volta`, a mudança se refaz pela própria tela. */
  async function faz(c: ClinicaDaPlataforma, m: Mudanca, texto: string, volta: Mudanca | null): Promise<boolean> {
    try {
      const n = await muda(c, m);
      onmudou(n);
      if (m.situacao === 'ativa' && c.situacao === 'implantacao') festa.mostra(`${c.nome} está no ar`, 'Os cinco passos terminaram.');
      avisos.mostra(texto, volta ? () => void muda(n, volta).then(onmudou, (e: unknown) => avisos.ruim(recado(e))) : undefined);
      return true;
    } catch (e) {
      avisos.ruim(recado(e));
      onvelha();
      return false;
    }
  }
  const passo = (c: ClinicaDaPlataforma): Promise<boolean> =>
    c.passo < 5 ? faz(c, { passo: c.passo + 1 }, `${PASSOS[c.passo - 1]}: pronto.`, { passo: c.passo }) : faz(c, { situacao: 'ativa' }, `${c.nome} está ativa.`, { situacao: 'implantacao' });
</script>

<Faixa>
  <Abas nome="Quais clínicas" opcoes={[{ v: 'todas', t: 'Todas', n: casas.length }, { v: 'pedem', t: 'Precisam de você', n: quantas('pedem') }, { v: 'chegando', t: 'Chegando', n: quantas('chegando') }, { v: 'fora', t: 'Só leitura', n: quantas('fora') }]} valor={aba} onmuda={(x) => (aba = x)} naFaixa />
  <span class="cresce"></span>
  {#if tipos.length > 1}<select class="entrada tipo" aria-label="Tipo de sistema" bind:value={tipo}><option value="">Todos os tipos</option>{#each tipos as x (x.a)}<option value={x.a}>{SISTEMAS[x.a].nome}, {x.n}</option>{/each}</select>{/if}
  <Acha bind:valor={busca} nome="Achar clínica ou pessoa" dica="Achar clínica" />
  {#if posso('clientes')}<button class="bt avisa" onclick={(e) => (pop = { q: 'avisa', de: origemDe(e) })}>Avisar todas</button>
  <button class="bt tinta" onclick={(e) => (pop = { q: 'nova', de: origemDe(e) })}>Criar clínica</button>{/if}
</Faixa>
<div class="pagina-p">
  {#if vistas.length}
    <Tabela nome="Clínicas" vez={vistas.map((l) => l.c.id).join()}>
      {#snippet alto()}<th class="nome">Clínica</th><th>Como está</th><th class="larga contrato">Contrato</th><th>Pessoas</th><th>Pagamento</th><th class="larga usou">Último uso</th><th><span class="so-leitor">Próximo passo</span></th>{/snippet}
      {#snippet linhas()}
        {#each vistas as { c, ate, s } (c.id)}
          {const d = $derived(pagou(c, hoje))}
          <tr class="toca" data-id={c.id} onclick={naLinha((e) => (pop = { q: c.id, de: origemDe(e) }))}>
            <td class="um"><Quem nome={c.nome} sub={nomeDoTipo(c.areas.ids)} fraco={s.nivel === 'fora'} onabre={(e) => (pop = { q: c.id, de: origemDe(e) })} /></td>
            <td class="tres estado"><Saude {s} />{#if c.pedidos.length}<small class="pediu">Pediu {plural(c.pedidos.length, 'recurso', 'recursos')}</small>{/if}</td>
            <td class="larga contrato">{#if c.situacao === 'implantacao'}<span class="gotas" aria-hidden="true">{#each PASSOS as _, k (k)}<i class={{ cheia: k < c.passo - 1, vez: k === c.passo - 1 }}></i>{/each}</span><small>{c.passo} de 5, {PASSOS[c.passo - 1]!.toLowerCase()}</small>{:else}<span class={['etiqueta', SITUACAO[c.situacao].tom]}>{SITUACAO[c.situacao].t}</span>{/if}</td>
            <td class="dois">{#if ate}<span class="cabe">{c.usuarios} de {ate}<i style:--p={Math.min(1, c.usuarios / ate)} class={{ cheio: c.usuarios >= ate }}></i></span>{:else}{c.usuarios}{/if}</td>
            <td class="quatro"><span class={['etiqueta', d.tom]}>{d.t}</span><small class="plano">{c.plano.nome}{c.a_mais ? `, ${c.a_mais} a mais` : ''}, {reais(precoReal(c, planos))}{c.desconto ? ' com desconto' : c.valor === null ? '' : ' combinado'}</small></td>
            <td class="larga usou apagado">{usou(c, agora)}</td>
            <td class="acao">{#if c.situacao === 'implantacao' && posso('clientes')}<button class="bt" onclick={() => passo(c)}>{c.passo < 5 ? 'Passo pronto' : 'Pôr no ar'}</button>{/if}</td>
          </tr>
        {/each}
      {/snippet}
    </Tabela>
    <p class="miudo">{plural(pagam.length, 'clínica paga', 'clínicas pagam')} {reais(pagam.reduce((t, l) => t + precoReal(l.c, planos), 0))} por mês. {plural(casas.reduce((t, c) => t + c.usuarios, 0), 'pessoa usa', 'pessoas usam')} a Silvea.</p>
    {#if posso('clientes')}<button class="bt avisa-em-baixo" onclick={(e) => (pop = { q: 'avisa', de: origemDe(e) })}>Avisar clínicas</button>{/if}
  {:else if !casas.length}<Vazio titulo="Nenhuma clínica ainda" texto="Nome, endereço e quem responde por ela. A agenda, o horário e a primeira pessoa já nascem prontos.">{#if posso('clientes')}<button class="bt tinta" onclick={(e) => (pop = { q: 'nova', de: origemDe(e) })}>Criar a primeira</button>{/if}</Vazio>
  {:else if busca.trim() || tipo}<Vazio titulo={busca.trim() ? `Nenhuma clínica com "${busca.trim()}"` : `Nenhuma de ${nomeDoTipo([tipo as AreaId]).toLowerCase()} aqui`} texto={busca.trim() ? 'Procure pelo nome, pelo endereço, pelo tipo ou por quem responde.' : 'Pode estar em outra aba.'}><button class="bt" onclick={() => { busca = ''; tipo = ''; aba = 'todas'; }}>Ver todas</button></Vazio>
  {:else}<Vazio titulo={aba === 'pedem' ? 'Ninguém precisa de você agora' : aba === 'chegando' ? 'Nenhuma clínica chegando' : 'Nenhuma clínica só para leitura'} texto={aba === 'pedem' ? 'Aparece aqui quem parou de entrar, quem encheu o plano e quem você marcou para acompanhar.' : ''} />{/if}
</div>

{#if pop?.q === 'nova'}{#await import('./PopNova.svelte') then { default: PopNova }}<PopNova {planos} de={pop!.de} onfecha={fecha} {onmudou} />{/await}
{:else if pop?.q === 'avisa'}{#await import('./PopAviso.svelte') then { default: PopAviso }}<PopAviso {casas} de={pop!.de} onfecha={fecha} />{/await}
{:else if pop && aberta}{#await import('./PopClinica.svelte') then { default: PopClinica }}<PopClinica c={aberta!} {planos} {parte} de={pop!.de} onfecha={fecha} {faz} {passo} {onmudou} onmexeu={onvelha} />{/await}{/if}

<style>
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .tipo {
    width: auto;
    min-height: var(--alvo);
    padding-block: 4px;
  }
  .estado {
    max-width: 320px;
  }
  @media (min-width: 1000px) {
    .nome {
      min-width: 170px;
    }
  }
  .plano {
    margin-top: 2px;
  }
  .pediu {
    color: var(--atencao);
    font-weight: 550;
  }
  .gotas {
    display: flex;
    gap: 4px;
    margin-bottom: 3px;
  }
  .gotas i {
    width: 16px;
    height: 4px;
    border-radius: 2px;
    background: var(--linha-forte);
  }
  .gotas .cheia {
    background: var(--cor);
  }
  .gotas .vez {
    background: var(--ambar);
  }
  .cabe i {
    display: block;
    width: 64px;
    height: 3px;
    margin-top: 4px;
    border-radius: 2px;
    background: linear-gradient(var(--cor), var(--cor)) no-repeat 0 / calc(var(--p) * 100%) 100% var(--linha-forte);
  }
  .cabe .cheio {
    background: var(--atencao);
  }
  .miudo {
    margin-top: 12px;
  }
  .avisa-em-baixo {
    display: none;
    margin-top: 12px;
  }
  /* No celular, achar e criar cabem numa linha só; o resto desce para depois da lista. */
  @media (max-width: 560px) {
    .tipo,
    .avisa {
      display: none;
    }
    .avisa-em-baixo {
      display: inline-flex;
    }
  }
  @media (max-width: 760px) {
    .cabe i,
    .plano {
      display: none;
    }
    .estado {
      max-width: none;
    }
  }
  /* Notebook: a coluna Como está já diz quem chega e quem parou. O passo de cada uma abre na linha. */
  @media (min-width: 901px) and (max-width: 1480px) {
    .usou,
    .contrato {
      display: none;
    }
    .tipo {
      width: 134px;
      padding-inline: 12px 4px;
      text-overflow: ellipsis;
    }
  }
</style>
