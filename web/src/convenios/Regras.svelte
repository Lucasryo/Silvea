<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { cento, leCento, noCampo, parteDe, reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import PorGuardar from './PorGuardar.svelte';
  import { faltaValor } from './comeca';
  import { corpoFicha, motivo } from './regra';
  import type { Ficha, Retencao, ServicoDele } from './tipos';

  /** O contrato desenhado: os prazos são o caminho entre um passo e outro, e cada serviço diz o que pede e quanto paga. */
  interface Props { f: Ficha; onmudou: (f: Ficha) => void; onvelha: () => void; /** Há o que guardar: a tela não relê por cima. */ sujo: boolean }
  let { f, onmudou, onvelha, sujo = $bindable() }: Props = $props();
  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  const CAMINHOS = [
    { nome: 'Quando corre bem', passos: ['Atendimento', 'Envio', 'Pagamento'], prazos: ['enviar_em', 'paga_em'] },
    { nome: 'Quando negam', passos: ['Recusa', 'Contestação', 'Resposta'], prazos: ['contestar_em', 'responde_em'] },
  ] as const;
  type Prazo = (typeof CAMINHOS)[number]['prazos'][number];
  const TODOS: Prazo[] = ['enviar_em', 'paga_em', 'contestar_em', 'responde_em'];
  const texto = (n: number | null): string => (n === null ? '' : String(n));
  const doImposto = (r: Retencao): { nome: string; por: string } => ({ nome: r.nome, por: cento(r.por).replace('%', '') });
  const deF = (x: Ficha): { prazos: Record<Prazo, string>; entrega: string; uteis: boolean; passa: boolean; retencoes: { nome: string; por: string }[] } => ({ retencoes: x.retencoes.map(doImposto), prazos: Object.fromEntries(TODOS.map((k) => [k, texto(x[k])])) as Record<Prazo, string>, entrega: texto(x.dia_entrega), uteis: x.dias_uteis, passa: x.cai_no_util });
  const doServico = (s: ServicoDele): { senha: boolean; papel: string; codigo: string; preco: number | null; tabela: string; guia: string } => ({ tabela: s.tabela_tiss ?? '', guia: s.guia ?? '', senha: s.pede_senha, papel: s.papel ?? '', codigo: s.codigo ?? '', preco: s.preco || null });
  // svelte-ignore state_referenced_locally
  let c = $state(deF(f));
  // svelte-ignore state_referenced_locally
  let s = $state<Record<Id, ReturnType<typeof doServico>>>(Object.fromEntries(f.servicos.map((x) => [x.procedimento_id, doServico(x)])));
  let desde = $state<Dia | ''>(sessao.hoje);
  let erro = $state('');
  let indo = $state(false);
  const numero = (t: string): number | null => (/^\d{1,3}$/.test(t.trim()) ? Number(t) : null);
  const ruim = $derived(TODOS.some((k) => c.prazos[k].trim() && !(numero(c.prazos[k]) && numero(c.prazos[k])! <= 730)) || Boolean(c.entrega.trim() && !(numero(c.entrega) && numero(c.entrega)! <= 31)));
  /** O que se ofereceu e ninguém preencheu não é mudança. */
  const impostos = $derived(c.retencoes.filter((r) => r.por.trim()));
  const tortoImposto = $derived(impostos.some((r) => !leCento(r.por) || !r.nome.trim()) || impostos.reduce((t, r) => t + (leCento(r.por) ?? 0), 0) >= 10_000);
  const mudaImposto = $derived(JSON.stringify(impostos.map((r) => [r.nome.trim(), leCento(r.por)])) !== JSON.stringify(f.retencoes.map((r) => [r.nome, r.por])));
  const IMPOSTOS = ['IRRF', 'PIS', 'Cofins', 'CSLL', 'ISS'];
  const mudaPrazo = $derived(JSON.stringify({ ...c, retencoes: 0 }) !== JSON.stringify({ ...deF(f), retencoes: 0 }));
  const mudaPede = $derived(f.servicos.filter((x) => { const y = s[x.procedimento_id]; return y && (y.senha !== x.pede_senha || y.papel.trim() !== (x.papel ?? '') || y.codigo.trim() !== (x.codigo ?? '') || y.tabela !== (x.tabela_tiss ?? '') || y.guia !== (x.guia ?? '')); }));
  const mudaPreco = $derived(f.servicos.filter((x) => s[x.procedimento_id] && s[x.procedimento_id]!.preco !== (x.preco || null)));
  const mudou = $derived(mudaPrazo || mudaImposto || mudaPede.length > 0 || mudaPreco.length > 0);
  $effect(() => void (sujo = mudou));
  const diz = $derived([mudaPrazo && 'prazos', mudaImposto && 'imposto retido', mudaPede.length && `o que ${plural(mudaPede.length, 'serviço pede', 'serviços pedem')}`, mudaPreco.length && plural(mudaPreco.length, 'preço', 'preços')].filter(Boolean).join(', '));
  function desfaz(): void {
    c = deF(f);
    s = Object.fromEntries(f.servicos.map((x) => [x.procedimento_id, doServico(x)]));
    erro = '';
  }
  async function guarda(): Promise<boolean> {
    if (indo || ruim || tortoImposto || (mudaPreco.length && !desde)) {
      erro = ruim || tortoImposto ? 'Confira o que está marcado antes de guardar.' : erro;
      return false;
    }
    if (!mudou) return true;
    let foi = false;
    indo = true;
    erro = '';
    const b = `/convenios/${f.id}`;
    // O que cada passo guarda deixa de ser mudança: se um falhar, os outros já valem e só ele fica na barra.
    const pedem = mudaPede.map((x) => ({ procedimento_id: x.procedimento_id, pede_senha: s[x.procedimento_id]!.senha, papel: s[x.procedimento_id]!.papel.trim() || null, codigo: s[x.procedimento_id]!.codigo.trim() || null, tabela_tiss: s[x.procedimento_id]!.tabela || null, guia: s[x.procedimento_id]!.guia || null }));
    const precos = mudaPreco.map((x) => ({ procedimento_id: x.procedimento_id, preco: s[x.procedimento_id]!.preco ?? 0 }));
    let acertou = 0;
    try {
      if (mudaPrazo || mudaImposto) onmudou(await pede<Ficha>('PUT', `${b}/ficha`, corpoFicha(f, { ...Object.fromEntries(TODOS.map((k) => [k, numero(c.prazos[k])])), dia_entrega: numero(c.entrega), dias_uteis: c.uteis, cai_no_util: c.passa, retencoes: impostos.map((r) => ({ nome: r.nome.trim(), por: leCento(r.por)! })) })));
      if (pedem.length) onmudou(await pede<Ficha>('PUT', `${b}/servicos`, { itens: pedem }));
      if (precos.length) {
        const x = await pede<Ficha>('POST', `${b}/precos`, { de: desde, itens: precos });
        acertou = x.mudaram ?? 0;
        onmudou(x);
        // Preço que só vale mais adiante não é o de hoje: o campo volta ao que vale agora.
        for (const y of x.servicos) if (s[y.procedimento_id]) s[y.procedimento_id]!.preco = y.preco || null;
      }
      avisos.mostra(acertou ? `Regras guardadas, e ${plural(acertou, 'atendimento acertado', 'atendimentos acertados')}` : precos.length && desde > sessao.hoje ? `Regras guardadas. O preço vale a partir de ${diaCurto(desde)}` : 'Regras guardadas. Já valem para quem marcar');
      desde = sessao.hoje;
      foi = true;
    } catch (e) {
      const velha = ehErro(e, 'versao_antiga');
      erro = velha ? 'Alguém mexeu nesta ficha agora. Confira o que mudou e guarde de novo.' : recado(e);
      if (velha) onvelha();
    }
    indo = false;
    return foi;
  }
  /** Como cada serviço sai na guia. Abre sozinho para quem veio de um campo em branco. */
  let naGuia = $state(rota.parametros.has('guia'));
  const TIPOS: [string, string][] = [['', 'Pelo nome do serviço'], ['consulta', 'Guia de consulta'], ['23', 'Guia de serviço, exame'], ['02', 'Guia de serviço, pequena cirurgia'], ['13', 'Guia de serviço, pequeno atendimento'], ['03', 'Guia de serviço, outras terapias'], ['04', 'Guia de serviço, consulta'], ['01', 'Guia de serviço, remoção']];
  const TABELAS: [string, string][] = [['', '22, TUSS'], ['00', '00, própria da operadora'], ['18', '18, diárias e taxas'], ['19', '19, materiais'], ['20', '20, medicamentos']];
  const preco = (x: ServicoDele): string => [!x.preco ? '' : `Desde ${diaCheio(x.desde!)}. Tabela ${reais(x.tabela)}`, x.depois_em ? `Em ${diaCurto(x.depois_em)} passa a ${x.depois === null ? 'tabela' : x.depois ? reais(x.depois) : 'sem valor'}` : ''].filter(Boolean).join('. ');
</script>

<PorGuardar sujo={mudou && pode} {guarda} oque={diz} />
<form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(); }}>
  <section class="prazos" aria-label="Prazos do contrato">
    {#each CAMINHOS as k, i (k.nome)}
      <fieldset disabled={!pode} class={{ negam: i === 1 }}>
        <legend>{k.nome}</legend>
        <div class="via">
          {#each k.passos as p, j (p)}
            <span class="passo">{p}</span>
            {#if k.prazos[j]}{const q = $derived(k.prazos[j]!)}<label class={['prazo', { tem: c.prazos[q].trim() }]}><span class="so-leitor">De {p.toLowerCase()} até {k.passos[j + 1]!.toLowerCase()}, em dias</span><span class="cx"><input class="entrada" inputmode="numeric" maxlength="3" autocomplete="off" placeholder="sem prazo" bind:value={c.prazos[q]} />{#if c.prazos[q].trim()}<i>{Number(c.prazos[q]) === 1 ? 'dia' : 'dias'}</i>{/if}</span></label>{/if}
          {/each}
        </div>
      </fieldset>
    {/each}
    <fieldset class="conta" disabled={!pode}>
      <legend class="so-leitor">Como os dias contam</legend>
      <label class="sim"><input type="checkbox" bind:checked={c.uteis} /><span>Contam só dias úteis</span></label>
      {#if !c.uteis}<label class="sim"><input type="checkbox" bind:checked={c.passa} /><span>Fim de semana e feriado passam ao dia útil</span></label>{/if}
      <label class="entrega"><span>Entrega no dia</span><input class="entrada" inputmode="numeric" maxlength="2" autocomplete="off" placeholder="qualquer" bind:value={c.entrega} /><span>de cada mês</span></label>
    </fieldset>
    {#if ruim}<p class="erro" role="alert">Os prazos vão de 1 a 730 dias, e o dia da entrega de 1 a 31.</p>{/if}
  </section>

  <section>
    <div class="topo"><h3>O que cada serviço pede e quanto pagam</h3><p class="apoio">{pal.sozinho ? 'Aparece ao marcar e antes de encerrar.' : 'A recepção vê isto ao marcar, e quem atende, antes de encerrar.'}</p></div>
    {#if f.servicos.length}
      <div class="servicos">
        <p class="cab" aria-hidden="true"><span>Serviço</span><span>Senha</span><span>Papel que vai junto</span><span>Código deles</span><span>Pagam</span></p>
        {#each f.servicos as x (x.procedimento_id)}{const y = $derived(s[x.procedimento_id])}
          {#if y}<fieldset class="um" disabled={!pode}>
            <legend class="so-leitor">{x.nome}</legend>
            <span class="nome"><b>{x.nome}</b>{#if preco(x)}<small>{preco(x)}</small>{/if}</span>
            <label class="sim senha"><input type="checkbox" bind:checked={y.senha} /><span>{y.senha ? 'Pede' : 'Não pede'}</span></label>
            <input class="entrada papel" maxlength="200" autocomplete="off" placeholder={pode ? 'Nenhum papel' : ''} aria-label="Papel que vai junto com {x.nome}" bind:value={y.papel} />
            <input class="entrada codigo" maxlength="40" autocomplete="off" placeholder={pode ? 'Sem código' : ''} aria-label="Código de {x.nome} neste convênio" bind:value={y.codigo} />
            <span class="quanto">{#if pode}<CampoReais escondido vazio={faltaValor(x) ? 'falta' : noCampo(x.tabela)} rotulo="Quanto {f.nome} paga por {x.nome}" valor={y.preco} onmuda={(v) => (y.preco = v)} />{:else}<b>{faltaValor(x) ? 'Falta' : reais(x.preco ?? x.tabela)}</b>{/if}</span>
          </fieldset>{/if}
        {/each}
      </div>
      {#if pode}<p class="miudo pe">Onde está escrito falta, a guia avisa que falta o valor, sem usar o preço do particular. Em cinza, ele paga o da tabela da clínica.</p>{/if}
      <button type="button" class="bt abre-guia" aria-expanded={naGuia} onclick={() => (naGuia = !naGuia)}>{naGuia ? 'Fechar a parte da guia' : 'Como cada serviço sai na guia'}</button>
      {#if naGuia}
        <ul class="na-guia sobe">{#each f.servicos as x (x.procedimento_id)}{const y = $derived(s[x.procedimento_id])}{#if y}
          <li><b class="cresce">{x.nome}</b><select class="entrada" disabled={!pode} aria-label="Guia de {x.nome}" bind:value={y.guia}>{#each TIPOS as [k, t] (k)}<option value={k}>{t}</option>{/each}</select><select class="entrada" disabled={!pode} aria-label="Tabela do código de {x.nome}" bind:value={y.tabela}>{#each TABELAS as [k, t] (k)}<option value={k}>{t}</option>{/each}</select></li>{/if}{/each}</ul>
        <p class="miudo pe">Serviço que começa com consulta ou retorno sai na guia de consulta. Exame e procedimento saem na de serviço, e pedem o tipo.</p>
      {/if}
    {:else}<p class="apoio">Nenhum serviço cadastrado na clínica ainda.</p>{/if}
  </section>

  <section>
    <div class="topo"><h3>Imposto que {f.nome} retém</h3><p class="apoio">O que ele desconta antes de pagar. Entra em Impostos, e não conta como negado nem baixa o repasse.</p></div>
    <ul class="impostos">
      {#each c.retencoes as r, i (i)}<li class="sobe"><input class="entrada" maxlength="40" autocomplete="off" disabled={!pode} placeholder="Nome do imposto" aria-label="Nome do imposto {i + 1}" bind:value={r.nome} /><span class="por"><input class="entrada" inputmode="decimal" maxlength="6" autocomplete="off" disabled={!pode} placeholder="0,00" aria-label="Quanto retém de {r.nome || `imposto ${i + 1}`}, em porcentagem" aria-invalid={(r.por.trim() && !leCento(r.por)) || undefined} bind:value={r.por} /><i>%</i></span>{#if pode}<button type="button" class="bt solto" onclick={() => (c.retencoes = c.retencoes.filter((y) => y !== r))}>Tirar</button>{/if}</li>{/each}
    </ul>
    {#if pode && c.retencoes.length < 8}<div class="mais">{#each IMPOSTOS.filter((n) => !c.retencoes.some((r) => r.nome.trim().toLowerCase() === n.toLowerCase())) as n (n)}<button type="button" class="bt" onclick={() => c.retencoes.push({ nome: n, por: '' })}>{n}</button>{/each}<button type="button" class="bt" onclick={() => c.retencoes.push({ nome: '', por: '' })}>Outro</button></div>{/if}
    {#if tortoImposto}<p class="erro" role="alert">Cada imposto tem nome e porcentagem, como 1,5. Juntos, ficam abaixo de 100%.</p>{/if}
    <p class="miudo pe">{#if impostos.length && !tortoImposto}Em uma guia de {reais(10_000)}, retém {reais(impostos.reduce((t, r) => t + parteDe(10_000, leCento(r.por)!), 0))}.{' '}{/if}Os percentuais quem diz é o seu contador ou o demonstrativo do convênio. A Silvea faz a conta.</p>
  </section>

  {#if f.motivos.length}
    <section><div class="topo"><h3>Por que mais negam</h3><p class="apoio">Nos últimos doze meses. É aqui que uma regra evita a próxima recusa.</p></div>
      <ul class="motivos">{#each f.motivos as m (m.motivo)}<li><b class="cresce">{motivo(m.motivo)}</b><span class="apoio">{plural(m.vezes, 'vez', 'vezes')}{m.voltou ? `, voltaram ${reais(m.voltou)}` : ''}</span><b class="num">{reais(m.valor)}</b></li>{/each}</ul></section>
  {/if}

  {#if mudou && pode}
    <div class="barra sobe" role="region" aria-label="Mudanças por guardar">
      {#if mudaPreco.length}<Quando nome="O preço vale a partir de" opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: `${sessao.hoje.slice(0, 7)}-01`, t: 'Começo do mês' }]} valor={desde} onmuda={(d) => (desde = d)} />{/if}
      <div class="linha"><p class="cresce">Mudou {diz}.</p><button type="button" class="bt solto" disabled={indo} onclick={desfaz}>Voltar atrás</button><button class="bt tinta" disabled={indo || ruim || tortoImposto || Boolean(mudaPreco.length && !desde)}>{#if indo}<span class="girando"></span>{/if}Guardar</button></div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {:else if erro}<p class="erro" role="alert">{erro}</p>{/if}
</form>

<style>
  form {
    gap: 26px;
  }
  fieldset {
    min-width: 0;
  }
  .prazos {
    display: grid;
    gap: 20px;
    padding: 20px 22px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  legend {
    margin-bottom: 10px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  /* O prazo é a distância entre dois passos: o campo mora em cima da linha que os liga. */
  .via {
    display: flex;
    align-items: center;
  }
  .passo {
    position: relative;
    flex: none;
    min-width: 112px;
    padding-left: 20px;
    font-weight: 600;
  }
  .passo::before {
    position: absolute;
    top: 50%;
    left: 0;
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: var(--cor);
    translate: 0 -50%;
    content: '';
  }
  .negam .passo::before {
    background: var(--tinta-3);
  }
  .prazo {
    position: relative;
    display: grid;
    flex: 1;
    place-items: center;
    min-width: 130px;
    margin-right: 14px;
  }
  .prazo::before {
    position: absolute;
    top: 50%;
    right: 0;
    left: 0;
    height: 2px;
    background: repeating-linear-gradient(90deg, var(--linha-forte) 0 4px, transparent 4px 9px);
    content: '';
  }
  .prazo::after {
    position: absolute;
    top: 50%;
    right: 0;
    left: 0;
    height: 2px;
    background: var(--cor);
    transform: scaleX(0);
    transform-origin: 0 50%;
    transition: transform 420ms var(--curva);
    content: '';
  }
  .tem::after {
    transform: none;
  }
  .negam .prazo::after {
    background: var(--tinta-3);
  }
  .cx {
    position: relative;
    z-index: 1;
    width: 116px;
    padding-inline: 8px;
    background: var(--papel);
  }
  .cx .entrada {
    height: var(--alvo);
    min-height: 0;
    padding-block: 0;
    text-align: center;
  }
  .tem .cx .entrada {
    padding-right: 44px;
    font-weight: 600;
  }
  .cx i {
    position: absolute;
    top: 50%;
    right: 20px;
    color: var(--tinta-2);
    font-size: 13px;
    font-style: normal;
    translate: 0 -50%;
    pointer-events: none;
  }
  .conta {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 26px;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
  }
  .sim,
  .entrega {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: var(--alvo);
  }
  .sim input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .entrega .entrada {
    width: 84px;
    height: var(--alvo);
    min-height: 0;
    padding-block: 0;
    text-align: center;
  }
  .topo {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 14px;
    margin-bottom: 10px;
  }
  .servicos {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .cab,
  .um {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) 104px minmax(0, 1.2fr) minmax(0, 0.8fr) 136px;
    align-items: center;
    gap: 14px;
    padding: 8px 18px;
  }
  .cab {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .um {
    border-top: 1px solid var(--linha);
  }
  .um .entrada {
    min-width: 0;
    min-height: var(--alvo);
  }
  /* Quieto até alguém chegar perto: vinte linhas de campo com borda cansam a vista. */
  @media (hover: hover) {
    .papel:placeholder-shown:not(:focus),
    .codigo:placeholder-shown:not(:focus) {
      border-color: transparent;
      background: none;
    }
    .um:hover .papel:placeholder-shown,
    .um:hover .codigo:placeholder-shown {
      border-color: var(--linha-forte);
    }
  }
  .um:disabled .entrada {
    border-color: transparent;
    background: none;
  }
  .nome b {
    display: block;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .nome small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .senha span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .senha:has(:checked) span {
    color: var(--tinta);
    font-weight: 550;
  }
  .pe {
    margin-top: 8px;
  }
  .abre-guia {
    margin-top: 12px;
  }
  .na-guia,
  .impostos {
    display: grid;
    gap: 8px;
  }
  .na-guia {
    margin-top: 10px;
  }
  .na-guia li,
  .impostos li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
  }
  .na-guia b {
    flex-basis: 180px;
    font-weight: 600;
  }
  .na-guia .entrada {
    width: auto;
    min-width: 0;
    max-width: 100%;
  }
  .impostos .entrada {
    width: 180px;
  }
  .por {
    position: relative;
  }
  .por .entrada {
    width: 104px;
    padding-right: 30px;
    text-align: right;
  }
  .por i {
    position: absolute;
    top: 50%;
    right: 12px;
    color: var(--tinta-2);
    font-style: normal;
    translate: 0 -50%;
    pointer-events: none;
  }
  .mais {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 10px;
  }
  .motivos li {
    display: flex;
    align-items: baseline;
    gap: 14px;
    padding: 9px 2px;
    border-top: 1px solid var(--linha);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .barra {
    position: sticky;
    bottom: calc(14px + var(--menu));
    z-index: 3;
    /* O canto de baixo é da gota. */
    margin-right: 72px;
    display: grid;
    gap: 12px;
    padding: 12px 12px 12px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra-alta);
  }
  @media (max-width: 900px) {
    .cab {
      display: none;
    }
    .um {
      grid-template-columns: minmax(0, 1fr) 128px;
      gap: 8px 12px;
      padding: 14px 16px;
    }
    .um:first-of-type {
      border-top: 0;
    }
    .na-guia li {
      padding: 10px 0;
      border-top: 1px solid var(--linha);
    }
    .na-guia b {
      flex-basis: 100%;
    }
    .na-guia .entrada {
      flex: 1 1 0;
    }
    .impostos li {
      flex-wrap: nowrap;
    }
    .impostos li > .entrada {
      flex: 1;
      width: 0;
      min-width: 0;
    }
    .quanto {
      grid-row: 1;
      grid-column: 2;
    }
    .senha {
      grid-column: 1 / -1;
    }
    .senha span::after {
      content: ' senha';
    }
  }
  @media (max-width: 700px) {
    .prazos {
      padding: 16px 16px 10px;
    }
    .via {
      display: grid;
      justify-items: start;
    }
    .prazo {
      min-width: 0;
      margin: 0 0 0 5px;
      padding: 9px 0 9px 15px;
      place-items: center start;
    }
    .prazo::before,
    .prazo::after {
      inset: -3px auto -3px -1px;
      width: 2px;
      height: auto;
      background: linear-gradient(var(--linha-forte), var(--linha-forte));
    }
    .prazo::after {
      background: var(--cor);
      transform: scaleY(0);
      transform-origin: 50% 0;
    }
    .tem::after {
      transform: none;
    }
    .cx {
      padding: 0;
    }
    .cx i {
      right: 12px;
    }
    .tem .cx .entrada {
      padding-right: 40px;
    }
    .barra {
      bottom: calc(78px + var(--menu));
      margin-right: 0;
    }
    .barra .linha {
      flex-wrap: wrap;
    }
    .barra p {
      flex-basis: 100%;
    }
    .barra .bt {
      flex: 1;
    }
  }
</style>
