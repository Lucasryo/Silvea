<script lang="ts">
  import { Fonte } from '../dinheiro/fonte.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import { cpf } from '../pacientes/diz';
  import type { Origem } from '../pecas/lugar';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import Data from '../pecas/novas/Data.svelte';
  import { Marca } from '../pecas/novas/marca.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import ArquivoSaude from './ArquivoSaude.svelte';
  import CampoCpf from './CampoCpf.svelte';
  import { guardaCpf } from './cpf';
  import QuemRecebe from './QuemRecebe.svelte';
  import { chave, comeco, jaVeioPago, oQueMudou, seMarca, type ArquivoPronto, type Lancar, type Marcavel, type Saude } from './saude';

  /** O que falta lançar no Receita Saúde, com o que o aplicativo da Receita pede. A pessoa lança lá e marca aqui. */
  const { de, onfecha, onmudou }: { de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const inicio = comeco(sessao.hoje);
  let ver = $state<'falta' | 'lancado'>('falta');
  /** Quantos já estão na tela: reler traz os mesmos, e quem estava lá embaixo não volta ao começo. */
  const PAGINA = 100;
  let quantos = PAGINA;
  const f = new Fonte(async () => {
    const v = ver;
    return { ...(await le<Saude>(`/receita-saude?ver=${v}&quantos=${quantos}`)), ver: v };
  });
  void f.busca();
  const marca = new Marca();
  /** O que foi no arquivo pode estar em página que ainda não desceu. */
  let doArquivo = $state.raw<Marcavel[]>([]);
  let em = $state<Dia>(sessao.hoje);
  let indo = $state(false);
  let erro = $state('');
  /** Trocou de lado e a outra lista ainda não chegou: nada, em vez da errada. */
  const lista = $derived(f.dado?.ver === ver ? f.dado.itens : null);
  const marcaveis = $derived((lista ?? []).filter((x) => ver === 'lancado' || seMarca(x)).map(chave));
  const conhecidos = $derived(new Map<string, Marcavel & { marca_id?: Id | null }>([...doArquivo, ...(lista ?? [])].map((x) => [chave(x), x])));
  const sim = $derived([...marca.ids].flatMap((k) => conhecidos.get(k) ?? []));
  const soma = $derived(sim.reduce((s, x) => s + x.valor, 0));
  const pode = $derived(sessao.pode('EditarFinanceiro') || sessao.pode('ReceberNoBalcao'));
  const edita = $derived(sessao.pode('EditarPaciente'));
  /** O dia do lançamento não vem antes do pagamento mais novo dos marcados. */
  const min = $derived(sim.reduce((m, x) => (x.dia > m ? x.dia : m), inicio));
  const dia = $derived(em < min ? min : em);

  /** O CPF que falta, aberto em uma linha por vez. */
  let pondo = $state<{ k: string; nome: string; paciente: string; v: string; vale: boolean } | null>(null);
  const semCpf = (x: Lancar): string | null => (x.falta.includes('cpf_de_quem_pagou') ? x.pagador : x.falta.includes('cpf_do_paciente') ? x.paciente : null);
  async function poe(): Promise<void> {
    const p = pondo;
    if (!p?.v || !p.vale || indo) return;
    indo = true;
    erro = '';
    try {
      await guardaCpf(p.paciente, p.nome, p.v);
      pondo = null;
      await f.busca();
    } catch (e) {
      erro = e instanceof Error && !('codigo' in e) ? e.message : recado(e);
    } finally {
      indo = false;
    }
  }
  function troca(v: 'falta' | 'lancado'): void {
    if (v === ver) return;
    ver = v;
    quantos = PAGINA;
    limpa();
    erro = '';
    void f.busca();
  }
  function limpa(): void {
    marca.limpa();
    doArquivo = [];
  }
  let indoMais = $state(false);
  async function mais(): Promise<void> {
    const d = f.dado;
    if (!d?.proximo || indoMais) return;
    indoMais = true;
    try {
      const p = await le<Saude>(`/receita-saude?ver=${ver}&depois=${encodeURIComponent(d.proximo)}`);
      if (f.dado !== d) return;
      f.dado = { ...d, itens: [...d.itens, ...p.itens], proximo: p.proximo };
      quantos = Math.min(500, f.dado.itens.length);
    } catch (e) {
      erro = recado(e);
    } finally {
      indoMais = false;
    }
  }
  /** O que foi no arquivo fica marcado: falta só a pessoa dizer que importou. */
  function baixou(a: ArquivoPronto): void {
    if (!pode) return;
    limpa();
    doArquivo = a.itens;
    marca.tudo(a.itens.map(chave));
  }
  async function manda(): Promise<void> {
    if (!sim.length || indo) return;
    indo = true;
    erro = '';
    const n = sim.length;
    try {
      if (ver === 'falta') await pede('POST', '/receita-saude', { itens: sim.map((x) => ({ lancamento_id: x.lancamento_id, profissional_id: x.profissional_id, valor: x.valor })), lancado_em: dia }, { repete: true });
      else await pede('POST', '/receita-saude/desmarcar', { ids: sim.map((x) => x.marca_id) });
      limpa();
      quantos = PAGINA;
      avisos.mostra(ver === 'falta' ? `${plural(n, 'pagamento marcado', 'pagamentos marcados')} como ${n === 1 ? 'lançado' : 'lançados'} no Receita Saúde` : `${plural(n, 'pagamento voltou', 'pagamentos voltaram')} para a lista do que falta`);
      onmudou();
    } catch (e) {
      erro = recado(e);
      if (!ehErro(e, 'valor_mudou', 'nao_encontrado')) return;
    } finally {
      indo = false;
      void f.busca();
    }
  }
  const copia = (x: string): void => void navigator.clipboard.writeText(x).then(() => avisos.mostra('CPF copiado.'), () => avisos.ruim('O navegador não deixou copiar.'));
  /** Uma linha por vez pergunta quem atendeu: são muitas, e cada pergunta busca a equipe. */
  let dizendo = $state('');
</script>

{#snippet documento(nome: string, n: string | null)}
  <span class="doc"><b>{nome}</b>{#if n}<button type="button" class="bt link" aria-label="Copiar o CPF de {nome}" onclick={() => copia(n)}>{cpf(n)}</button>{/if}</span>
{/snippet}

<Pop capa="papel" titulo="Receita Saúde" sub="O recibo eletrônico da Receita Federal, para quem recebe no CPF" tipo="centro" largura={620} {de} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      <p class="apoio">A Silvea não lança na Receita. Você lança no aplicativo Receita Saúde, um para cada pagamento, ou importa um arquivo com vários, e marca aqui para saber o que ainda falta.</p>
      {#if !f.dado && f.erro}<p class="erro" role="alert">{f.erro} <button class="bt link" onclick={f.busca}>Tentar de novo</button></p>
      {:else if !f.dado}<Osso n={5} alto={56} />
      {:else}
        <Segmento nome="Ver" opcoes={[{ v: 'falta', t: `Falta lançar ${f.dado.falta ?? 0}` }, { v: 'lancado', t: `Lançados ${f.dado.lancados ?? 0}` }]} valor={ver} onmuda={troca} />
        {#if ver === 'falta' && lista}<ArquivoSaude todos={f.dado.arquivos ?? []} onbaixou={baixou} />{/if}
        {#if !lista}<Osso n={5} alto={56} />
        {:else if lista.length}
          {#if pode && marcaveis.length > 1}<div class="todos"><span class="caixa"><Caixinha nome="Marcar todos" sim={marcaveis.every((k) => marca.ids.has(k))} meio={sim.length > 0} onmuda={() => marca.tudo(marcaveis)} /></span><span>Todos{f.dado.proximo ? ' os que estão na tela' : ''}</span></div>{/if}
          <ul>
            {#each lista as x (chave(x))}
              {const k = $derived(chave(x))}
              {const sem = $derived(semCpf(x))}
              <li class={{ sim: marca.ids.has(k) }}>
                {#if pode}<span class="caixa">{#if ver === 'lancado' || seMarca(x)}<Caixinha nome="Marcar {x.pagador}, {reais(x.valor)}" sim={marca.ids.has(k)} onmuda={(t) => marca.toca(k, marcaveis, t)} />{/if}</span>{/if}
                <div class="cresce dados">
                  <p class="linha larga"><span class="apoio">Pago em {diaCheio(x.dia)}</span><b>{reais(x.valor)}</b></p>
                  <p>{@render documento(x.pagador, x.pagador_cpf)}{#if x.outro_paga}<small>pagou por</small>{@render documento(x.paciente, x.paciente_cpf)}{/if}</p>
                  <small>{[x.o_que, x.profissional].filter(Boolean).join(', ')}{x.lancado_em ? `. Lançado em ${diaCurto(x.lancado_em)}${x.situacao === 'mudou' ? ` com ${reais(x.lancado ?? 0)}` : ''}` : ''}</small>
                  {#if x.situacao === 'mudou'}<p class="nota">{oQueMudou(x, sessao.hoje)}.{#if !x.valor && x.marca_id && pode} <button type="button" class="bt link" onclick={() => void pede('POST', '/receita-saude/desmarcar', { ids: [x.marca_id] }).then(() => { onmudou(); void f.busca(); }, (e: unknown) => (erro = recado(e)))}>Cancelei lá, tirar a marca</button>{/if}</p>{/if}
                  {#if x.falta.includes('quem_atendeu')}{#if pode && dizendo !== chave(x)}<p class="nota">Ninguém disse quem atendeu. <button type="button" class="bt link" aria-label="Dizer quem atendeu {x.paciente}" onclick={() => (dizendo = chave(x))}>Dizer quem foi</button></p>{:else if pode}<QuemRecebe pagamento={x.lancamento_id} v={[{ cnpj: null, profissional_id: null, nome: null, falta_cpf: true }]} curto onmudou={() => { onmudou(); void f.busca(); }} />{:else}<p class="nota">Ninguém disse quem atendeu neste pagamento.</p>{/if}{/if}
                  {#if sem && pondo?.k === k}
                    <form class="cpf" onsubmit={(e) => { e.preventDefault(); void poe(); }}><CampoCpf de={pondo.nome} bind:v={pondo.v} bind:vale={pondo.vale} diz="O aplicativo da Receita pede." foco /><div class="linha"><button type="button" class="bt" onclick={() => (pondo = null)}>Voltar</button><button class="bt" disabled={!pondo.v || !pondo.vale || indo}>Guardar na ficha</button></div></form>
                  {:else if sem}<p class="nota">Falta o CPF de {sem}.{#if edita} <button type="button" class="bt link" onclick={() => (pondo = { k, nome: sem, paciente: x.paciente_id, v: '', vale: true })}>Pôr agora</button>{/if}</p>{/if}
                </div>
              </li>
            {/each}
          </ul>
          {#if f.dado.proximo}<button class="bt todo" disabled={indoMais} onclick={mais}>Mostrar mais</button>{/if}
        {:else}<p class="vazio">{ver === 'falta' ? `Nada falta desde ${diaCheio(inicio)}.` : 'Nada marcado ainda. O que você marcar aparece aqui.'}</p>{/if}
        {#if ver === 'falta' && jaVeioPago(f.dado.vieram_pagos)}<p class="miudo">{jaVeioPago(f.dado.vieram_pagos)}</p>{/if}
        <p class="miudo">O recibo leva a data do pagamento. O que atrasou se lança até o fim de fevereiro do ano seguinte. Lançou errado, a Receita só cancela em até dez dias.</p>
      {/if}
    </div>
  {/snippet}
  {#snippet pe()}
    {#if pode && lista?.length}
      <div class="pe">
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if ver === 'falta'}<div class="linha"><span class="apoio">Lançado</span><Data nome="Dia em que lançou" valor={dia} {min} max={sessao.hoje} curto onmuda={(d) => (em = d)} /><button class="bt tinta cresce" disabled={!sim.length || indo} onclick={manda}>{sim.length ? `Marcar ${sim.length}, ${reais(soma)}` : 'Marque o que você já lançou'}</button></div>
        {:else}<button class="bt todo" disabled={!sim.length || indo} onclick={manda}>{sim.length ? `Tirar a marca de ${sim.length}` : 'Marque o que não foi lançado'}</button>{/if}
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  .todos,
  li {
    display: flex;
    gap: 10px;
  }
  .todos {
    align-items: center;
    padding-left: 13px;
    color: var(--tinta-2);
  }
  ul {
    display: grid;
    gap: 6px;
  }
  li {
    padding: 10px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  li.sim {
    border-color: var(--cor);
    background: var(--suave);
  }
  .caixa {
    flex: none;
    width: var(--alvo);
    margin: -6px -8px 0 -8px;
  }
  .todos .caixa {
    margin-block: 0;
  }
  .dados {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .dados > p:nth-child(2) {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 8px;
  }
  .doc {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 6px;
  }
  .doc .bt {
    padding-inline: 2px;
    font-variant-numeric: tabular-nums;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .nota {
    color: var(--atencao);
    font-size: 13px;
  }
  .nota .bt {
    padding-inline: 2px;
  }
  .cpf {
    display: grid;
    gap: 8px;
    margin-top: 6px;
  }
  .vazio {
    padding: 22px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    color: var(--tinta-2);
    text-align: center;
  }
  .pe {
    display: grid;
    gap: 8px;
    width: 100%;
  }
  @media (max-width: 440px) {
    .pe .linha {
      flex-wrap: wrap;
    }
    .pe .cresce {
      flex-basis: 100%;
    }
  }
</style>
