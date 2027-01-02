<script lang="ts">
  import { formaDe, temTaxa } from '../caixa/rio';
  import Taxa from '../caixa/Taxa.svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import OutroDia from '../dinheiro/OutroDia.svelte';
  import type { Forma, Lancamento } from '../dinheiro/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, horaDe } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Centavos, Dia, Id } from '../nucleo/tipos';
  import { passos } from '../desfazer/passos.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import DoPagamento from '../recibos/DoPagamento.svelte';
  import Recebido from '../recibos/Recebido.svelte';
  import type { Pago } from '../recibos/tipos';
  import { pal } from '../areas/palavras.svelte';
  import { contas, deNovo, escolhe, igualDeHoje, troco, type Aberta, type Balcao, type Caiu, type ChavePix, type Conta } from './chave';
  import Codigo from './Codigo.svelte';
  import Credito from './Credito.svelte';

  /** Receber de quem está na frente: o que ela deve, quanto entra agora, como vai pagar, pronto. O que falta fica numa conta aberta, e o que sobra é crédito dela. */
  interface Props { /** Sem horário, recebe pela ficha da pessoa. */ compromisso?: Id | undefined; b: Balcao; de: Origem | undefined; onfecha: () => void; onmudou: () => void; /** O que já foi dito: quanto, como e de qual conta. */ inicial?: { valor?: Centavos | null; forma?: Forma | null; conta?: Id | undefined; /** O devolvido que se escolheu cobrar outra vez. */ outra_vez?: Id | undefined } | undefined }
  const { compromisso, b, de, onfecha, onmudou, inicial }: Props = $props();
  const FORMAS: { v: Forma; t: string }[] = [{ v: 'pix', t: 'Pix' }, { v: 'credito', t: 'Crédito' }, { v: 'debito', t: 'Débito' }, { v: 'dinheiro', t: 'Dinheiro' }];
  let devolvendo = $state.raw<{ id: Id; de: Origem } | null>(null);
  async function devolve(id: Id, o: Origem): Promise<void> {
    if (sessao.pode('EditarFinanceiro')) devolvendo = { id, de: o };
    else if (!(await passos.voltaDa(id, o))) erro = 'Quem cuida do caixa devolve este valor, na tela Caixa.';
  }
  /** A chave se cadastra por cima desta janela: o que já foi escolhido do recebimento fica. */
  let daChave = $state.raw<{ atual: ChavePix | null; nome: string; cidade: string; de: Origem } | null>(null);
  async function cadastraChave(e: MouseEvent): Promise<void> {
    const o = origemDe(e), clinica = sessao.eu?.clinica.nome ?? '';
    const [atual, d] = await Promise.all([le<ChavePix | null>('/pix').catch(() => null), le<{ nome?: string | null; cidade?: string | null }>('/clinica/dados').catch(() => null)]);
    daChave = { atual, nome: d?.nome ?? clinica, cidade: d?.cidade ?? '', de: o };
  }
  const uid = $props.id();
  const nome = $derived(primeiro(b.paciente.nome));
  /** Devolvidos que a pessoa escolheu cobrar outra vez. */
  // svelte-ignore state_referenced_locally
  let outraVez = $state<Id[]>(inicial?.outra_vez ? [inicial.outra_vez] : []);
  const todas = $derived(contas(deNovo(b, outraVez)));
  const voltaram = $derived((b.devolvidos ?? []).filter((x) => !outraVez.includes(x.id)));
  function cobraDeNovo(id: Id): void {
    outraVez = [...outraVez, id];
    marcadas = ['feitos'];
    outra = false;
    entra = undefined;
  }
  // svelte-ignore state_referenced_locally
  let marcadas = $state<string[]>(inicial?.outra_vez ? ['feitos'] : escolhe(contas(b), sessao.hoje, !compromisso, inicial));
  const conta = $derived(todas.filter((c) => marcadas.includes(c.k)));
  const soma = $derived(conta.reduce((s, c) => s + c.valor, 0));
  /** Outra coisa, que não é nenhuma destas contas. */
  // svelte-ignore state_referenced_locally
  let outra = $state(!contas(b).length && ((!b.recebidas.length && !b.devolvidos?.length) || Boolean(inicial?.valor)));
  // svelte-ignore state_referenced_locally
  let livre = $state<Centavos | null>(inicial?.valor ?? null);
  let que = $state('');
  /** Quanto a pessoa entrega, quando não é a soma. Trocar de conta volta para a soma. */
  // svelte-ignore state_referenced_locally
  let entra = $state<Centavos | null | undefined>(inicial?.valor && soma && inicial.valor !== soma ? inicial.valor : undefined);
  // svelte-ignore state_referenced_locally
  let forma = $state<Forma | null>(inicial?.forma && ['pix', 'credito', 'debito', 'dinheiro'].includes(inicial.forma) ? inicial.forma : null);
  let veio = $state<Centavos | null>(null);
  /** O que a maquininha tira. Em branco, o servidor põe a combinada. */
  let taxa = $state<Centavos | null>(null);
  const cartao = $derived(temTaxa(forma));
  /** O dia em que o dinheiro entrou. */
  let dia = $state<Dia>(sessao.hoje);
  /** A cobrança que o QR mostra. Nasce quando a pessoa pede o código. */
  let cobranca = $state.raw<{ id: Id; versao: number; valor: Centavos } | null>(null);
  let id = uuid7();
  let erro = $state('');
  let indo = $state(false);
  let eOutro = $state(false);
  const valor = $derived(cobranca?.valor ?? (outra ? livre : conta.length ? (entra === undefined ? soma : entra) : null));
  /** Mais do que se deve vira crédito, menos fica aberto. */
  const dif = $derived(outra || cobranca || !valor ? 0 : valor - soma);
  const igual = $derived(outra && !cobranca ? igualDeHoje(b, valor) : undefined);
  const volta = $derived(forma === 'dinheiro' && valor ? troco(valor, veio) : null);
  const curto = $derived(forma === 'dinheiro' && Boolean(valor) && veio !== null && veio < valor!);
  const falta = $derived.by(() => {
    if (!valor) return outra ? 'Escreva quanto vai receber.' : conta.length ? 'Escreva quanto entra agora.' : todas.length ? 'Marque o que vai receber.' : '';
    if (igual && !eOutro) return 'Diga se é outro pagamento.';
    if (curto) return 'O dinheiro entregue não chega ao valor.';
    if (cartao && taxa !== null && taxa > valor) return 'A taxa passou do valor.';
    return forma ? '' : 'Escolha como vai pagar.';
  });
  const vale = $derived(Boolean(valor) && !falta && !indo);
  /** O servidor recusa se outra pessoa mexeu no dinheiro deste horário depois que esta tela leu. */
  const vistos = $derived([...b.abertas, ...b.recebidas].filter((l) => l.daqui).length);
  const alvo = $derived(compromisso ? `/balcao/${compromisso}` : `/balcao/paciente/${b.paciente.id}`);
  const deConta = (a: Aberta): { id: Id; versao: number } => ({ id: a.id, versao: a.versao });
  const novo = $derived.by(() => {
    const base = { valor, ...(compromisso && { vistos }) };
    if (outra) return { ...base, ...(compromisso && { a_parte: true }), ...(que.trim().length > 1 && { descricao: que.trim() }) };
    const feitos = conta.find((c) => c.feitos);
    return { ...base, contas: conta.flatMap((c) => (c.aberta ? [deConta(c.aberta)] : [])), visita: conta.some((c) => !c.aberta), ...(feitos && { feitos: feitos.feitos, descricao: feitos.nome.slice(0, 200) }) };
  });

  async function faz(f: () => Promise<void>): Promise<void> {
    indo = true;
    erro = '';
    try {
      await f();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_invalido', 'balcao_mudou')) onmudou();
    } finally {
      indo = false;
    }
  }
  /** A conta que o código cobra. Uma parte dela já nasce separada do resto. */
  async function abreConta(): Promise<{ id: Id; versao: number; valor: Centavos }> {
    const so = conta.length === 1 && !outra ? conta[0]!.aberta : undefined;
    if (so && valor === so.valor) return so;
    const l = await pede<Lancamento>('POST', alvo, { id, ...novo }, { repete: true });
    id = uuid7();
    onmudou();
    return l;
  }
  const mostraQr = (): Promise<void> => faz(async () => void (cobranca = await abreConta()));
  /** A conta já existe, inteira: escolher Pix mostra o código sem outro toque. Quem ainda não foi atendido espera o toque, porque ali o código cria a conta. */
  const qrJa = $derived(b.tem_pix && !cobranca && !outra && !indo && conta.length === 1 && conta[0]!.k !== 'preco' && soma > 0 && dif === 0);
  function como(f: Forma | null): void {
    forma = f;
    taxa = null;
    if (f === 'pix' && qrJa) void mostraQr();
  }
  /** Fecha o código e volta às contas. A que ele cobrava já está entre elas, e continua uma só. */
  const voltaAsContas = $derived(Boolean(cobranca) && todas.some((c) => c.k === cobranca!.id));
  function outroValor(): void {
    marcadas = [cobranca!.id];
    outra = false;
    cobranca = null;
    entra = undefined;
  }
  function soEsta(k: string): void {
    marcadas = [k];
    entra = undefined;
    void mostraQr();
  }
  /** Baixar o valor antes de receber, sem ir ao caixa. Uma conta por vez, com o PIN e o motivo de quem decide. */
  const daDesconto = $derived(sessao.pode('EditarFinanceiro') && !cobranca && !outra && conta.length === 1 && entra === undefined);
  let desconta = $state.raw<{ c: Conta; de: Origem } | null>(null);
  async function abreInteira(): Promise<{ id: Id; versao: number }> {
    const c = await abreConta();
    marcadas = [c.id];
    return c;
  }
  /** O crédito entra na conta escolhida. Se não cobre tudo, a janela segue com o que falta. */
  const credito = $derived((conta.length === 1 && !outra) || cobranca ? (conta[0]?.aberta?.usa_credito === false ? 0 : (b.credito ?? 0)) : 0);
  const usaCredito = (): Promise<void> =>
    faz(async () => {
      if (!cobranca) entra = undefined;
      const c = cobranca ?? (await abreConta());
      // A que nasceu agora fica: tocar de novo não cria outra.
      if (!conta[0]?.aberta) cobranca = c;
      const r = await pede<{ lancamento: Lancamento; usado: Centavos; falta: Lancamento | null }>('POST', `/caixa/${c.id}/credito`, { versao: c.versao }, { repete: true });
      if (r.falta) cobranca = r.falta;
      else entrou = { p: { id: r.lancamento.id, valor: r.usado, dia: r.lancamento.dia, paciente: b.paciente, credito: true }, diz: `${nome}. Nada entrou de novo no caixa.` };
      onmudou();
    });
  /** Entrou agora: a janela vira a pergunta do recibo. */
  let entrou = $state.raw<{ p: Pago; diz: string } | null>(null);
  /** Recibo de um que já tinha entrado hoje. */
  let ver = $state<Id | null>(null);
  /** O banco contou que caiu, ou alguém confirmou em outra tela: ninguém precisa tocar. */
  function caiu(_: boolean, foi: Caiu | null): void {
    if (entrou || !cobranca) return;
    entrou = { p: { id: cobranca.id, valor: cobranca.valor, dia: sessao.hoje, paciente: b.paciente }, diz: `${nome}, no Pix. O banco confirmou.${foi?.credito ? ` Pagou ${reais(foi.credito)} a mais, e ficou de crédito.` : ''}` };
    onmudou();
  }
  /** Quem paga, recebe o troco e fica com o crédito. Do animal, é o tutor. */
  const quem = $derived(pal.bicho ? `o tutor de ${nome}` : nome);
  interface Resposta extends Lancamento { falta: { valor: Centavos } | null; credito: Centavos; pagas?: { id: Id; valor: Centavos }[] }
  const recebe = (): Promise<void> =>
    faz(async () => {
      const troca = volta;
      const como = { forma, ...(cartao && taxa !== null && { taxa }), ...(dia !== sessao.hoje && { dia }) };
      const sobra = todas.reduce((s, c) => s + c.valor, 0) - (outra ? 0 : (valor ?? 0));
      const l = cobranca ? await pede<Resposta>('POST', `/caixa/${cobranca.id}/confirmar`, { versao: cobranca.versao, ...como }, { repete: true }) : await pede<Resposta>('POST', alvo, { id, ...novo, ...como }, { repete: true });
      const pagas = l.pagas ?? [{ id: l.id, valor: l.valor }];
      const diz = [
        troca ? `Troco de ${reais(troca)} para ${quem}` : `${nome}, ${forma === 'pix' ? 'no Pix' : `${forma === 'dinheiro' ? 'em' : 'no'} ${formaDe(forma).toLowerCase()}`}`,
        l.credito ? `${reais(l.credito)} ficaram de crédito` : !cobranca && !outra && sobra > 0 ? `${sobra < 200 ? 'Falta' : 'Faltam'} ${reais(sobra)}, em aberto` : '',
      ].filter(Boolean).join('. ');
      // A sobra não é deste recibo: ela é da próxima conta que pagar.
      const quanto = pagas.reduce((s, p) => s + p.valor, 0) - (l.pagas ? l.credito : 0);
      entrou = { p: { id: l.id, valor: quanto, dia, paciente: b.paciente, mais: pagas.map((p) => p.id).filter((x) => x !== l.id) }, diz };
      onmudou();
    });
</script>

<Pop capa="recebe" titulo="Receber de {nome}" sub={b.convenio ? `${b.tipo}, ${b.convenio}` : b.tipo || 'Pela ficha, sem horário na agenda'} {de} largura={430} {onfecha}>
  {#snippet children(fecha)}
    {#if entrou}<Recebido p={entrou.p} diz={entrou.diz} {fecha} />
    {:else}<div class="pilha"><form id="{uid}f" class="pilha" onsubmit={(e) => { e.preventDefault(); if (vale) void recebe(); }}>
      {#if !cobranca}
        {#if todas.length && !outra}
          <div class="contas" data-mao role="group" aria-label="O que vai pagar">
            {#each todas as c (c.k)}
              <label class={['conta', { sim: marcadas.includes(c.k) }]}><input type="checkbox" value={c.k} bind:group={marcadas} onchange={() => (entra = undefined)} /><span class="cresce"><b>{c.nome}</b>{#if c.diz}<small class={{ venceu: c.aberta?.atrasado }}>{c.diz}</small>{/if}</span><span class="quanto">{reais(c.valor)}</span></label>
            {/each}
          </div>
          {#if conta.length}
            <div class="linha sobe livre" data-mao><div class="quanto-campo"><CampoReais rotulo="Quanto entra agora" valor={entra === undefined ? soma : entra} onmuda={(v) => (entra = v === soma ? undefined : v)} /></div>
              <p class="cresce resta" role="status">{#if dif < 0}{-dif < 200 ? 'Falta' : 'Faltam'} <b>{reais(-dif)}</b>, e a conta continua aberta.{:else if dif > 0}{dif < 200 ? 'Sobra' : 'Sobram'} <b>{reais(dif)}</b>, de crédito para {quem}.{/if}</p></div>
          {/if}
        {/if}
        {#if outra}
          <div class="linha sobe livre" data-mao><div class="quanto-campo"><CampoReais rotulo="Quanto" valor={livre} onmuda={(v) => (livre = v)} foco={!inicial?.valor} /></div><label class="campo cresce"><span>Do que é</span><input class="entrada" maxlength="200" placeholder={b.tipo || 'Pagamento'} bind:value={que} /></label></div>
          {#if igual}<div class="igual sobe" role="alert"><p><b>{reais(igual.valor)} já recebidos às {horaDe(igual.quando, sessao.fuso)}</b> de {nome}, {igual.descricao}.</p><label class="marca"><input type="checkbox" bind:checked={eOutro} />É outro pagamento, receber de novo</label></div>{/if}
          {#if todas.length}<button type="button" class="bt link" onclick={() => (outra = false)}>Voltar às contas de {nome}</button>{/if}
        {:else}
          {#if !todas.length}<p class="apoio">Nada em aberto.{b.recebidas.length ? ` O que ${quem} pagou hoje está logo abaixo.` : ''}</p>{/if}
          <div class="linha quebra"><button type="button" class="bt link" onclick={() => (outra = true)}>Cobrar outra coisa</button>{#if daDesconto}<button type="button" class="bt link" onclick={(e) => (desconta = { c: conta[0]!, de: origemDe(e) })}>{conta[0]!.aberta?.desconto ? 'Mudar o desconto' : 'Dar desconto'}</button>{/if}</div>
        {/if}
      {/if}
      {#if outra || todas.length || cobranca}
      {#if credito && valor}<Credito {credito} valor={cobranca?.valor ?? soma} {indo} onusa={usaCredito} />{/if}
      <div data-mao data-mao-falta={forma ? undefined : ''} tabindex="-1"><Chips nome="Como vai pagar" opcoes={FORMAS} valor={forma} onmuda={como} /></div>
      {#if cartao && valor}{#key forma}<Taxa forma={forma!} {valor} {taxa} onmuda={(v) => (taxa = v)} />{/key}{/if}
      {#if forma === 'pix' && b.tem_pix}
        {#if cobranca}<Codigo id={cobranca.id} onfalta={(f) => { cobranca = f; onmudou(); }} onpago={caiu} />{#if voltaAsContas}<button type="button" class="bt link" disabled={indo} onclick={outroValor}>Receber outro valor</button>{/if}
        {:else if !outra && conta.length > 1}
          <div class="sobe um"><p class="apoio">O QR cobra uma conta por vez. Escolha a primeira.</p>{#each conta as c (c.k)}<button type="button" class="bt todo" disabled={indo} onclick={() => soEsta(c.k)}>QR de {c.nome}, {reais(c.valor)}</button>{/each}</div>
        {:else if dif > 0}<p class="apoio sobe">O QR cobra até {reais(soma)}. O que passa disso não entra nele.</p>
        {:else}<button type="button" class="bt todo" disabled={!vale} onclick={mostraQr}>Mostrar o QR{valor ? ` de ${reais(valor)}` : ''}</button>{/if}
      {:else if forma === 'pix'}<p class="apoio sobe">A clínica ainda não tem chave Pix aqui. {#if sessao.pode('ConfigurarFaturamento')}<button type="button" class="bt link" onclick={cadastraChave}>Cadastrar a chave</button> e o QR aparece nesta janela.{:else}A gerência cadastra em Dados da clínica, e o QR passa a aparecer aqui.{/if}</p>
      {:else if forma === 'dinheiro'}
        <div class="linha sobe troco"><div class="quanto-campo"><CampoReais rotulo="Entregou" valor={veio} onmuda={(v) => (veio = v)} foco /></div><p class="cresce" role="status">{#if volta}<small>Troco</small><b>{reais(volta)}</b>{:else if curto && valor && veio}<small>Ainda falta</small><b class="venceu">{reais(valor - veio)}</b>{/if}</p></div>
        {#if curto && veio && !outra && !cobranca}<button type="button" class="bt todo sobe" onclick={() => { entra = veio; veio = null; }}>Receber só {reais(veio)} e deixar o resto em aberto</button>{/if}
      {/if}
      {#if forma}<OutroDia {dia} onmuda={(d) => (dia = d)} />{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {:else if erro}<p class="erro" role="alert">{erro}</p>{/if}
      </form>
      <!-- Fora do formulário: o recibo do que já entrou abre papel e outro formulário, e o envio deles receberia o que falta. -->
      {#if voltaram.length && !cobranca}
        <ul class="ja">{#each voltaram as x (x.id)}<li><span class="cresce">{x.nome}, devolvido em {diaCurto(x.dia)}</span>{reais(x.valor)}<button type="button" class="bt solto" aria-label="Cobrar {x.nome} de novo, {reais(x.valor)}" onclick={() => cobraDeNovo(x.id)}>Cobrar de novo</button></li>{/each}</ul>
      {/if}
      {#if b.recebidas.length}
        <ul class="ja">{#each b.recebidas as r (r.id)}<li><span class="cresce">{r.descricao}, {r.forma === 'pix' ? 'Pix' : formaDe(r.forma).toLowerCase()} às {horaDe(r.quando, sessao.fuso)}{#if r.devolvido}. {r.devolvido < r.valor ? `${reais(r.devolvido)} já voltaram` : 'Devolvido'}{/if}</span>{reais(r.valor)}<button type="button" class="bt solto" aria-expanded={ver === r.id} aria-label="Recibo de {r.descricao}, {reais(r.valor)}" onclick={() => (ver = ver === r.id ? null : r.id)}>Recibo</button>{#if r.valor > r.devolvido}<button type="button" class="bt solto" aria-label="Devolver {r.descricao}, {reais(r.valor)}" onclick={(e) => devolve(r.id, origemDe(e))}>Devolver</button>{/if}</li>{#if ver === r.id}<li class="do"><DoPagamento p={{ id: r.id, valor: r.valor, dia: sessao.hoje, paciente: b.paciente }} /></li>{/if}{/each}</ul>
      {/if}
    </div>{/if}
  {/snippet}
  <!-- No pé da janela: no celular, receber fica à vista sem rolar a conta inteira. -->
  {#snippet pe()}
    {#if !entrou && (outra || todas.length || cobranca)}<div class="fim-receber">
      <button class="bt tinta todo" form="{uid}f" data-mao-fim disabled={!vale}>{forma === 'pix' ? `Vi o Pix cair, receber${valor ? ` ${reais(valor)}` : ''}` : `Receber${valor ? ` ${reais(valor)}` : ''}`}</button>
      {#if falta && !indo}<p class="miudo" role="status">{falta}</p>{/if}
    </div>{/if}
  {/snippet}
</Pop>
{#each desconta ? [desconta] : [] as v (v)}{#await import('../caixa/PopDesconto.svelte') then { default: PopDesconto }}<PopDesconto l={{ ...(v.c.aberta ?? { valor: v.c.valor }), descricao: v.c.nome, paciente: b.paciente }} de={v.de} {...(!v.c.aberta && { abre: abreInteira })} onfecha={() => (desconta = null)} {onmudou} />{/await}{/each}
{#each devolvendo ? [devolvendo] : [] as v (v)}{#await import('./PopDevolver.svelte') then { default: PopDevolver }}<PopDevolver id={v.id} de={v.de} onfecha={() => (devolvendo = null)} {onmudou} />{/await}{/each}
{#each daChave ? [daChave] : [] as v (v)}{#await import('./PopChave.svelte') then { default: PopChave }}<PopChave {...v} onfecha={() => (daChave = null)} onpronto={onmudou} />{/await}{/each}

<style>
  .fim-receber {
    display: grid;
    gap: 8px;
    width: 100%;
  }
  .contas {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .conta {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 48px;
    padding: 7px 14px;
    cursor: pointer;
    transition: background 160ms;
  }
  .conta + .conta {
    border-top: 1px solid var(--linha);
  }
  .conta:hover {
    background: var(--nevoa);
  }
  .sim {
    background: var(--suave);
  }
  .conta:has(:focus-visible) {
    outline: 2px solid var(--cor);
    outline-offset: -2px;
  }
  input[type='checkbox'] {
    accent-color: var(--cor);
    width: 16px;
    height: 16px;
  }
  .conta b {
    display: block;
    font-weight: 550;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .quanto,
  .ja {
    font-variant-numeric: tabular-nums;
  }
  .quanto {
    font-weight: 600;
  }
  .livre,
  .troco {
    align-items: flex-end;
    gap: 12px;
  }
  .quanto-campo {
    width: 160px;
  }
  .resta {
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.35;
  }
  .resta b {
    color: var(--tinta);
    font-variant-numeric: tabular-nums;
  }
  .contas {
    max-height: 290px;
    overflow-y: auto;
  }
  .um,
  .igual {
    display: grid;
    gap: 8px;
  }
  .igual {
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 34px;
    cursor: pointer;
  }
  .troco p b {
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  .venceu {
    color: var(--critico);
  }
  .ja {
    display: grid;
    gap: 6px;
    padding-top: 12px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ja li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ja :global(svg) {
    color: var(--feito);
  }
  .ja li.do {
    display: block;
    padding-bottom: 6px;
  }
</style>
