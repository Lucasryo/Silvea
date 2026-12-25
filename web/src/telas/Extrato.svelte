<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { mesFalado, somaMes } from '../dinheiro/mes';
  import type { Mes } from '../dinheiro/tipos';
  import Duvida, { type Resposta } from '../extrato/Duvida.svelte';
  import Maquininha from '../extrato/Maquininha.svelte';
  import Meses from '../extrato/Meses.svelte';
  import PopLinhas from '../extrato/PopLinhas.svelte';
  import { abre, explicado, manchete, mudou, nomeDe, oQueChegou, oQueVai, somaProntas, type ContaNossa, type DoMes, type Entregue, type Extrato, type Fatia } from '../extrato/regra';
  import Repetem from '../extrato/Repetem.svelte';
  import { busca as q, ErroApi, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { envia } from '../nucleo/envio';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Valor from '../pecas/novas/Valor.svelte';

  /**
   * O mês como história que se explica. Os arquivos do banco caem aqui, os meses se enchem, e sobra uma dúvida por vez.
   * Nada disto é caixa até a pessoa fechar.
   */
  const f = new Fonte(() => le<Extrato>('/extrato'));
  onMount(() => {
    void f.busca();
    return vigia(['extrato', 'caixa'], f.busca);
  });
  const edita = sessao.pode('EditarFinanceiro');
  const d = $derived(f.dado);
  let escolhido = $state<Mes | null>(rota.parametros.get('mes'));
  const mes = $derived(d ? abre(d.meses, escolhido) : null);
  const m = $derived<DoMes | null>(d?.meses.find((x) => x.mes === mes) ?? null);
  const antes = $derived(mes ? d?.meses.find((x) => x.mes === somaMes(mes, -1)) : null);
  const agora = $derived(mes === sessao.hoje.slice(0, 7));
  const nome = $derived(mes ? mesFalado(mes, sessao.hoje) : '');
  const lados = $derived(m ? ([true, false] as const).map((entrou) => ({ entrou, total: entrou ? m.entrou : m.saiu, v: m.fatias.filter((x) => x.entrou === entrou) })) : []);
  const maior = $derived(Math.max(1, ...(m?.fatias.map((x) => x.valor) ?? [])));

  // --- As dúvidas: a resposta vai, e a próxima já está na frente.
  let puladas = $state<string[]>([]);
  let respondidas = $state<string[]>([]);
  const fila = $derived((d?.perguntas.itens ?? []).filter((p) => !respondidas.includes(p.chave)));
  const vez = $derived(fila.find((p) => !puladas.includes(p.chave)) ?? fila[0]);
  const faltam = $derived(Math.max(0, (d?.perguntas.quantas ?? 0) - respondidas.length));
  function pula(): void {
    if (!vez) return;
    puladas = fila.every((p) => p.chave === vez.chave || puladas.includes(p.chave)) ? [vez.chave] : [...puladas, vez.chave];
  }
  async function responde(r: Resposta): Promise<void> {
    const chave = vez!.chave;
    // Uma linha solta de um grupo não encerra a pergunta do grupo.
    const some = 'grupo' in r || vez!.tipo === 'conta';
    if (some) respondidas = [...respondidas, chave];
    try {
      await pede('POST', '/extrato/responder', r);
      await f.busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    respondidas = respondidas.filter((c) => c !== chave);
  }

  // --- Fechar: do mês que está na tela, ou de todos.
  const todas = $derived(somaProntas(d?.meses ?? []));
  let fechando = $state(false);
  async function fecha(tudo: boolean): Promise<void> {
    const p = tudo ? todas : m!.prontas;
    fechando = true;
    try {
      await pede('POST', '/extrato/fechar', { ...(!tudo && { mes }), quantas: p.quantas, entrou: p.entrou, saiu: p.saiu });
      festa.mostra(tudo ? 'Tudo no caixa' : `${alta(nome)} no caixa`, oQueVai(p));
    } catch (e) {
      avisos.ruim(recado(e));
    }
    await f.busca();
    fechando = false;
  }

  // --- Os arquivos: um depois do outro, na ordem do nome, e cada um diz o que trouxe.
  interface Chegando { id: Id; a: File; andou: number; diz: string; como: 'espera' | 'indo' | 'feito' | 'erro' | 'qual' }
  let chegam = $state<Chegando[]>([]);
  let correndo = $state(false);
  let sobre = $state(0);
  let campo = $state<HTMLInputElement>();
  /** A conta que a pessoa apontou vale para os outros arquivos sem número da mesma leva. */
  let conta: string | undefined;
  const lendo = $derived(chegam.some((c) => c.como === 'indo' || c.como === 'espera'));
  function poe(l: FileList | null | undefined): void {
    sobre = 0;
    if (!edita || !l?.length) return;
    if (!lendo) {
      chegam = chegam.filter((c) => c.como === 'qual');
      conta = undefined;
    }
    chegam.push(...[...l].sort((a, b) => a.name.localeCompare(b.name, 'pt-BR', { numeric: true })).map((a) => ({ id: uuid7(), a, andou: 0, diz: '', como: 'espera' as const })));
    void corre();
  }
  async function corre(): Promise<void> {
    if (correndo) return;
    correndo = true;
    for (let c = chegam.find((x) => x.como === 'espera'); c; c = chegam.find((x) => x.como === 'espera')) await manda(c);
    correndo = false;
  }
  async function manda(c: Chegando): Promise<void> {
    if (c.a.size > 10 * 1024 * 1024) return void ([c.como, c.diz] = ['erro', 'Passa de 10 MB. Baixe o extrato em partes.']);
    c.como = 'indo';
    try {
      const r = await envia<Entregue>(`/extrato/arquivos${q({ nome: c.a.name, id: c.id, conta })}`, c.a, (n) => (c.andou = n));
      if (conta === 'nova') conta = r.chegou[0]?.conta_id ?? undefined;
      [c.como, c.diz] = ['feito', oQueChegou(r)];
      if (r.tipo === 'extrato' && r.chegou[0]) escolhido = null;
      await f.busca();
    } catch (e) {
      if (e instanceof ErroApi && e.codigo === 'qual_conta') [c.como, c.diz] = ['qual', 'De que conta é este?'];
      else [c.como, c.diz] = ['erro', recado(e)];
    }
  }
  function aponta(c: Chegando, qual: string): void {
    conta = qual;
    for (const x of chegam) if (x === c || x.como === 'qual') x.como = 'espera';
    void corre();
  }
  const correntes = $derived((d?.contas ?? []).filter((c) => !c.cartao));
  const buracos = (c: ContaNossa): string => c.faltam.slice(0, 2).map((x) => (x.de === x.ate ? diaCurto(x.de) : `${diaCurto(x.de)} a ${diaCurto(x.ate)}`)).join(' e ');

  let pop = $state.raw<{ f: Fatia; mes: Mes; de: Origem } | null>(null);
  const some = (p: typeof pop): void => void (pop === p && (pop = null));
</script>

<h1 class="so-leitor">Extrato</h1>
<input bind:this={campo} type="file" hidden multiple accept=".ofx,.csv,.xlsx,.txt,.tsv" onchange={() => { poe(campo!.files); campo!.value = ''; }} />

{#snippet chegando()}
  <ul class="chegam" aria-live="polite">
    {#each chegam as c (c.id)}
      <li class="surge">
        {#if c.como === 'indo'}<i class="nivel" style:transform="scaleX({0.1 + c.andou * 0.9})"></i>{/if}
        <b>{c.a.name}</b><span class={['cresce', { ruim: c.como === 'erro' }]}>{c.como === 'espera' ? 'Na fila' : c.como === 'indo' ? 'Lendo' : c.diz}</span>
        {#if c.como === 'qual'}<span class="quais">{#each d?.contas ?? [] as x (x.id)}<button class="bt" onclick={() => aponta(c, x.id)}>{x.nome}</button>{/each}<button class="bt solto" onclick={() => aponta(c, 'nova')}>Outra conta</button></span>{/if}
      </li>
    {/each}
  </ul>
{/snippet}

<!-- O arquivo pode cair em qualquer lugar da tela. O botão faz o mesmo para quem não arrasta. -->
<div class="tela" role="presentation" ondragenter={(e) => { e.preventDefault(); if (edita) sobre++; }} ondragover={(e) => e.preventDefault()} ondragleave={() => (sobre = Math.max(0, sobre - 1))} ondrop={(e) => { e.preventDefault(); poe(e.dataTransfer?.files); }}>
  {#if sobre}<div class="solte surge" aria-hidden="true"><b>Solte aqui</b><span>Quantos quiser, de quantas contas tiver</span></div>{/if}
  {#if !d}
    <div class="pagina">{#if f.erro}<p class="erro" role="alert">{f.erro} <button class="bt" onclick={f.busca}>Tentar de novo</button></p>{:else}<Osso n={5} alto={80} />{/if}</div>
  {:else if !d.meses.length}
    <div class="pagina comeco">
      <h2 class="grande">{edita ? 'Solte aqui os extratos dos últimos meses' : 'Ainda não há extrato'}</h2>
      <p class="apoio">{edita ? 'O financeiro aparece montado em segundos: o que entrou, o que saiu, as contas que se repetem e quem mais paga. Nada vai para o caixa antes de você dizer.' : 'Quem cuida do financeiro traz os extratos por aqui.'}</p>
      <div class="desenho"><Meses meses={[]} mes={null} onmuda={() => {}} enche={lendo} /></div>
      {#if edita}
        <button class="bt tinta maior" disabled={lendo} onclick={() => campo?.click()}>{lendo ? 'Lendo os arquivos' : 'Escolher os arquivos'}</button>
        <p class="miudo">No site ou no aplicativo do seu banco, procure Extrato e baixe em OFX ou CSV. Vale também o relatório de vendas da maquininha, em CSV.</p>
      {/if}
      {@render chegando()}
    </div>
  {:else if m && mes}
    <Faixa>
      <span class="contas-faixa">{#each correntes as c (c.id)}<span title="Extrato até {diaCurto(c.ate)}">{c.nome} {#if c.saldo !== null}<b>{c.saldo < 0 ? '\u2212 ' : ''}{reais(Math.abs(c.saldo))}</b>{/if}</span>{/each}</span>
      <span class="cresce"></span>
      {#if edita}<button class="bt" disabled={lendo} onclick={() => campo?.click()}>{lendo ? 'Lendo' : 'Trazer extrato'}</button>{/if}
    </Faixa>
    <div class="pagina">
      {#if chegam.length}<section class="bandeja leva surge"><header><h2 class="cresce">{lendo ? 'Chegando' : 'Chegou'}</h2>{#if !lendo}<button class="bt solto" onclick={() => (chegam = [])}>Fechar</button>{/if}</header><div class="miolo">{@render chegando()}</div></section>{/if}
      <div class="corpo">
        <div class="coluna">
          <section class="bandeja" aria-labelledby="t-mes">
            <header><h2 id="t-mes" class="cresce">{manchete(m, sessao.hoje)}</h2><span class="legenda"><i class="entra"></i>Entrou<i class="sai"></i>Saiu</span></header>
            <div class="miolo solta">
              <Meses meses={d.meses} {mes} onmuda={(x) => (escolhido = x)} />
              <div class="lados">
                {#each lados as l (l.entrou)}
                  <div>
                    <p class="total"><span>{l.entrou ? 'Entrou' : 'Saiu'}</span><Valor v={l.total} /></p>
                    <ul>
                      {#each l.v as x (x.categoria)}
                        {const dif = $derived(mudou(x, antes, agora))}
                        <li><button onclick={(e) => (pop = { f: x, mes, de: origemDe(e) })}>
                          <span class={['cresce', { sem: x.categoria === null }]}>{nomeDe(x.categoria)}{#if dif}<small class={{ pesa: dif.pesa }}>{dif.diz}</small>{/if}</span><span>{reais(x.valor)}</span>
                          <i class={[l.entrou ? 'entra' : 'sai', { listra: x.categoria === null }]} style:--v={Math.max(0.015, x.valor / maior)}></i>
                        </button></li>
                      {:else}<li class="apoio vazio">Nada {l.entrou ? 'entrou' : 'saiu'} neste mês.</li>{/each}
                    </ul>
                  </div>
                {/each}
              </div>
              {#if m.andou}<p class="miudo pe">{reais(m.andou)} só {m.andou === 100 ? 'mudou' : 'mudaram'} de conta. Não {m.andou === 100 ? 'conta' : 'contam'} como gasto nem como receita.</p>{/if}
            </div>
          </section>
          {#if d.maquininha}<section class="bandeja o4" aria-labelledby="t-maq"><header><h2 id="t-maq" class="cresce">Maquininha em {nome}</h2></header><div class="miolo"><Maquininha {mes} /></div></section>{/if}
          <section class="bandeja o4" aria-labelledby="t-rep"><header><h2 id="t-rep" class="cresce">Voltam todo mês</h2></header><div class="miolo"><Repetem v={d.repetem} onmudou={f.busca} /></div></section>
          <section class="bandeja o4" aria-labelledby="t-quem">
            <header><h2 id="t-quem" class="cresce">De quem veio e para quem foi, em {nome}</h2></header>
            <div class="miolo lados gente">
              {#each [{ t: 'Quem mais pagou', v: m.de_quem }, { t: 'Para onde mais foi', v: m.para_quem }] as g (g.t)}
                <div><p class="total"><span>{g.t}</span></p><ul>{#each g.v as x (x.grupo)}<li class="alguem"><span class="cresce">{x.quem}{#if x.quantas > 1}<small>{x.quantas} vezes</small>{/if}</span><span>{reais(x.valor)}</span></li>{:else}<li class="apoio vazio">Ninguém neste mês.</li>{/each}</ul></div>
              {/each}
            </div>
          </section>
        </div>

        <div class="coluna lado">
          {#if edita || faltam}
            <section class="bandeja o1" aria-labelledby="t-duvida">
              <header><h2 id="t-duvida" class="cresce">{faltam ? (faltam === 1 ? 'Falta uma dúvida' : `Faltam ${faltam} dúvidas`) : 'Tudo tem explicação'}</h2>{#if m.sem_nome}<span class="nota">{reais(m.sem_nome)} sem nome em {nome}</span>{/if}</header>
              <div class="miolo">
                <div class="medida" role="img" aria-label="{Math.round(explicado(m) * 100)}% do dinheiro de {nome} explicado"><i style:transform="scaleX({explicado(m)})"></i></div>
                {#if vez && edita}{#key vez.chave}<Duvida p={vez} faltam={fila.length} onresponde={responde} onpula={pula} />{/key}
                {:else if !faltam}<p class="apoio pad">Cada real de cada mês tem um nome. {todas.quantas ? 'Falta só levar ao caixa.' : 'E já está tudo no caixa.'}</p>{/if}
              </div>
            </section>
          {/if}
          {#if edita && todas.quantas}
            <section class="bandeja o2" aria-labelledby="t-fecha">
              <header><h2 id="t-fecha" class="cresce">{m.prontas.quantas ? `${plural(m.prontas.quantas, 'linha pronta', 'linhas prontas')} em ${nome}` : `${plural(todas.quantas, 'linha pronta', 'linhas prontas')} em outros meses`}</h2></header>
              <div class="miolo pad">
                <p class="apoio">{alta(oQueVai(m.prontas.quantas ? m.prontas : todas))}.</p>
                <div class="gestos">
                  {#if m.prontas.quantas}<button class={['bt', { tinta: !faltam }]} disabled={fechando || lendo} onclick={() => fecha(false)}>{fechando ? 'Levando' : `Levar ${nome} ao caixa`}</button>{/if}
                  {#if todas.quantas > m.prontas.quantas}<button class={['bt', { tinta: !faltam && !m.prontas.quantas }]} disabled={fechando || lendo} onclick={() => fecha(true)}>Levar todos os meses, {todas.quantas} linhas</button>{/if}
                </div>
                <p class="miudo">{faltam ? 'O que ainda é dúvida fica esperando aqui.' : 'Dá para desfazer o conjunto inteiro.'}</p>
              </div>
            </section>
          {/if}
          {#if d.previsao}
            {const p = $derived(d.previsao)}
            <section class="bandeja o3" aria-labelledby="t-prev">
              <header><h2 id="t-prev" class="cresce">Até o fim de {mesFalado(sessao.hoje.slice(0, 7), sessao.hoje)}</h2></header>
              <div class="miolo pad conta">
                <p><span>Nas contas agora</span><b>{p.saldo < 0 ? '\u2212 ' : ''}{reais(Math.abs(p.saldo))}</b></p>
                <p><span>{p.a_entrar >= (p.costuma ?? 0) && p.a_entrar ? 'Previsto para entrar' : 'Costuma entrar até lá'}</span><b>+ {reais(p.entra)}</b></p>
                {#each p.vencem.slice(0, 4) as x, i (i)}<p><span>{x.nome}<small>{diaFalado(x.dia, sessao.hoje)}{x.no_caixa ? '' : ', pelo costume'}</small></span><b>{'\u2212 '}{reais(x.valor)}</b></p>{/each}
                {#if p.vencem.length > 4}<p><span>Mais {plural(p.vencem.length - 4, 'conta', 'contas')}</span><b>{'\u2212 '}{reais(p.vencem.slice(4).reduce((t, x) => t + x.valor, 0))}</b></p>{/if}
                <p class="fim"><span>Deve sobrar</span><b class={{ pesa: p.sobra < 0 }}>{p.sobra < 0 ? '\u2212 ' : ''}{reais(Math.abs(p.sobra))}</b></p>
                <button class="bt" onclick={() => rota.vai('/adiante')}>Ver os próximos 90 dias</button>
              </div>
            </section>
          {/if}
          {#if d.contas.some((c) => c.faltam.length)}<section class="bandeja o4"><header><h2 class="cresce">Pedaço que falta</h2></header><div class="miolo pad">{#each d.contas.filter((c) => c.faltam.length) as c (c.id)}<p class="apoio">{c.nome}: sem extrato de {buracos(c)}{c.faltam.length > 2 ? ' e outros' : ''}.</p>{/each}</div></section>{/if}
        </div>
      </div>
    </div>
  {/if}
</div>
{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    <PopLinhas mes={p.mes} f={p.f} de={p.de} onfecha={() => some(p)} onmudou={() => void f.busca()} />
  {/key}
{/if}

<style>
  .tela {
    position: relative;
    min-height: calc(100dvh - 60px);
  }
  .solte {
    position: absolute;
    inset: 8px;
    z-index: 5;
    display: grid;
    place-content: center;
    gap: 4px;
    border: 2px dashed var(--cor);
    border-radius: var(--r-g);
    background: color-mix(in srgb, var(--suave) 94%, transparent);
    text-align: center;
    pointer-events: none;
  }
  .solte b {
    font-size: 24px;
    letter-spacing: -0.02em;
  }
  .comeco {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    justify-items: center;
    gap: 12px;
    max-width: 780px;
    margin: 0 auto;
    padding-top: 6vh;
    text-align: center;
  }
  .grande {
    font-size: clamp(22px, 3.2vw, 30px);
    letter-spacing: -0.03em;
  }
  .comeco > p {
    max-width: 540px;
  }
  .desenho {
    width: 100%;
    margin: 12px 0;
  }
  .maior {
    min-height: 48px;
    padding-inline: 24px;
    font-size: 15px;
  }
  .contas-faixa {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 18px;
    padding: 8px 0;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .contas-faixa b {
    color: var(--tinta);
  }
  .chegam {
    width: 100%;
    text-align: left;
  }
  .chegam li {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 14px;
    min-height: 46px;
    padding: 6px 14px;
    border-bottom: 1px solid var(--linha);
    font-size: 13px;
  }
  .chegam li:last-child {
    border-bottom: 0;
  }
  .chegam li > :not(.nivel) {
    position: relative;
  }
  .chegam b {
    font-weight: 550;
    overflow-wrap: anywhere;
  }
  .chegam .cresce {
    min-width: 180px;
    color: var(--tinta-2);
  }
  .chegam .ruim {
    color: var(--critico);
  }
  .nivel {
    position: absolute;
    inset: 0;
    background: var(--suave);
    transform-origin: 0 0;
    transition: transform 260ms var(--curva);
  }
  .quais {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .leva {
    margin-bottom: 16px;
  }
  .corpo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 384px;
    align-items: start;
    gap: 16px;
  }
  .coluna {
    display: grid;
    gap: 16px;
    min-width: 0;
  }
  .bandeja > .miolo {
    padding: 0;
    overflow: hidden;
  }
  /* A dica do gráfico passa por cima da borda. */
  .bandeja > .miolo.solta {
    overflow: visible;
  }
  .bandeja > .miolo.pad,
  .pad {
    padding: 14px;
  }
  .bandeja > .miolo > :global(.meses) {
    margin: 10px 10px 0;
  }
  #t-mes {
    color: var(--tinta);
    font-size: 18px;
    letter-spacing: -0.02em;
  }
  .legenda {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
  }
  .legenda i {
    width: 9px;
    height: 9px;
    border-radius: 3px;
  }
  .legenda i:nth-of-type(2) {
    margin-left: 8px;
  }
  .nota {
    font-size: 12.5px;
  }
  .entra {
    background: var(--cor);
  }
  .sai {
    background: var(--tinta-2);
  }
  .listra {
    background: repeating-linear-gradient(45deg, var(--linha-forte) 0 2px, transparent 2px 5px);
  }
  .lados {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .lados > div {
    padding: 14px;
  }
  .lados > div + div {
    border-left: 1px solid var(--linha);
  }
  .total {
    display: grid;
    padding-bottom: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .total :global(.valor) {
    color: var(--tinta);
    font-size: 24px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  .lados li button {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    width: calc(100% + 16px);
    min-height: 44px;
    margin: 0 -8px;
    padding: 5px 8px 9px;
    border: 0;
    border-radius: var(--r);
    background: none;
    text-align: left;
    cursor: pointer;
    transition: background-color 140ms;
  }
  .lados li button:hover {
    background: var(--nevoa);
  }
  .lados li i {
    position: absolute;
    left: 8px;
    bottom: 3px;
    width: calc((100% - 16px) * var(--v));
    height: 4px;
    border-radius: 0 4px 4px 0;
    transition: width 420ms var(--curva);
  }
  .alguem {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 5px 0;
    border-bottom: 1px solid var(--linha);
  }
  .alguem:last-child {
    border-bottom: 0;
  }
  .alguem .cresce,
  .conta span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .sem {
    color: var(--tinta-2);
  }
  .vazio {
    padding: 8px 0;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12px;
    font-weight: 450;
  }
  .pesa {
    color: var(--atencao);
  }
  .pe {
    padding: 0 14px 12px;
  }
  .medida {
    height: 4px;
    background: var(--bandeja);
  }
  .medida i {
    display: block;
    height: 100%;
    border-radius: 0 4px 4px 0;
    background: var(--cor);
    transform-origin: 0 0;
    transition: transform 520ms var(--curva);
  }
  .gestos {
    display: grid;
    gap: 6px;
    margin: 12px 0 8px;
  }
  .conta {
    display: grid;
    gap: 8px;
  }
  .conta p {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
  .conta b {
    font-weight: 550;
    white-space: nowrap;
  }
  .conta .fim {
    padding-top: 10px;
    border-top: 1px solid var(--linha-forte);
    font-weight: 600;
  }
  .conta .fim b {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  @media (max-width: 1100px) {
    .corpo {
      grid-template-columns: minmax(0, 1fr);
    }
    /* Numa coluna só, a dúvida vem logo depois do mês, e não no fim da página. */
    .coluna {
      display: contents;
    }
    .o1 {
      order: 1;
    }
    .o2 {
      order: 2;
    }
    .o3 {
      order: 3;
    }
    .o4 {
      order: 4;
    }
  }
  @media (max-width: 560px) {
    .lados {
      grid-template-columns: minmax(0, 1fr);
    }
    .lados > div + div {
      border-left: 0;
      border-top: 1px solid var(--linha);
    }
    .nota {
      display: none;
    }
    .bandeja > header:has(.legenda) {
      flex-wrap: wrap;
      padding-block: 8px;
    }
    #t-mes {
      flex-basis: 100%;
    }
  }
</style>
