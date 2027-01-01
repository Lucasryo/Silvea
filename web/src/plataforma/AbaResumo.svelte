<script lang="ts">
  import { posso } from './posso.svelte';
  import Grupo from '../config/Grupo.svelte';
  import type { ClinicaDaPlataforma, Plano, RegistroPlataforma, SituacaoClinica } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Convite from './Convite.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { cabem, conta, falta, FUSO, linkDe, pagou, PASSOS, precoReal, quemFez, SITUACAO, usou, type Mudanca, type Vai } from './dados';
  import type { Parte } from './PopClinica.svelte';
  import { conversa, telefone } from './sistema';

  /** Em dez segundos: se paga, se usa e o que falta, com o que mais se faz logo embaixo. Parar mostra antes o que a gerência vai ler. */
  interface Props { c: ClinicaDaPlataforma; planos: Plano[]; vai: Vai; passo: (c: ClinicaDaPlataforma) => Promise<boolean>; onmudou: (c: ClinicaDaPlataforma) => void; ocupado: boolean; leva: (v: Parte, abre?: 'desconto' | 'pessoas' | 'todos' | null) => void; onavisa: (e: MouseEvent) => void }
  const { c, planos, vai: manda, passo, onmudou, ocupado, leva, onavisa }: Props = $props();
  const agora = Date.now();
  let mexe = $state(false);
  const indo = $derived(mexe || ocupado);
  let parar = $state<'suspensa' | 'encerrada' | 'atencao' | null>(null);
  let aviso = $state('');
  let edita = $state(false);
  // svelte-ignore state_referenced_locally
  let resp = $state(c.responsavel);
  // svelte-ignore state_referenced_locally
  let area = $state(c.area ?? '');
  // svelte-ignore state_referenced_locally
  let tel = $state(c.telefone ?? '');
  // svelte-ignore state_referenced_locally
  let mail = $state(c.email ?? '');
  const cadastro = (r: string, a: string | null, t: string | null, m: string | null): Mudanca => ({ responsavel: r.trim(), telefone: (t ?? '').trim(), email: (m ?? '').trim(), ...(a && a.trim().length > 1 && { area: a.trim() }) });
  /** O e-mail de quem comprou, escrito errado: quem entra, quem recebe o link da senha e quem recebe o recibo é ele. */
  let corrige = $state(false);
  let certo = $state('');
  let porque = $state('');
  let codigo = $state('');
  let naoFoi = $state('');
  async function corrigeEmail(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    mexe = true;
    naoFoi = '';
    try {
      onmudou(await pede<ClinicaDaPlataforma>('PUT', `/plataforma/clinicas/${c.id}/email`, { email: certo.trim(), motivo: porque.trim(), codigo: codigo.trim() }, { repete: false }));
      avisos.mostra('E-mail corrigido. Os dois endereços receberam o aviso, e a pessoa entra de novo com o certo.');
      corrige = false;
      await historia();
    } catch (x) {
      naoFoi = recado(x);
    }
    codigo = '';
    mexe = false;
  }
  let nota = $state('');
  async function anota(): Promise<void> {
    mexe = true;
    try {
      await pede('POST', `/plataforma/clinicas/${c.id}/anotar`, { texto: nota.trim() }, { repete: false });
      nota = '';
      await historia();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    mexe = false;
  }
  const dia = $derived(pagou(c, partes(agora, FUSO).dia));
  const ate = $derived(cabem(c, planos.find((p) => p.id === c.plano.id)?.usuarios_ate));
  const pede_se = $derived(falta(c, ate));
  const pico = $derived(Math.max(1, ...c.uso));
  const mostra = $derived(c.uso.some((n) => n));
  const parada = $derived(c.situacao === 'suspensa' || c.situacao === 'encerrada');
  const MOLDES: Record<'suspensa' | 'encerrada' | 'atencao', string[]> = {
    atencao: ['Cobrança recusada', 'Pediram ajuda com a impressora', 'Equipe parou de entrar'],
    suspensa: ['A cobrança do mês não passou. Atualize a forma de pagamento para voltar a escrever.', 'Suspensa a pedido da clínica. É só avisar para voltar.'],
    encerrada: ['Contrato encerrado a pedido da clínica. Os dados seguem disponíveis para leitura e cópia.'],
  };
  let passou = $state.raw<RegistroPlataforma[] | null>(null);
  const historia = (): Promise<void> => le<Lista<RegistroPlataforma>>(`/plataforma/historico?clinica_id=${c.id}`).then((r) => void (passou = r.itens.slice(0, 8)), () => void (passou = []));
  $effect(() => {
    void c.versao;
    void historia();
  });
  /** Clínica parada não volta a ficar parada pelo Desfazer: seria uma pessoa parando, e aí o pagamento não solta mais. */
  const volta = (): Mudanca | null => (parada ? null : { situacao: c.situacao, ...(c.aviso && { aviso: c.aviso }) });
  async function vai(m: Mudanca, texto: string, de: Mudanca | null): Promise<void> {
    if (!(await manda(m, texto, de))) return;
    parar = null;
    edita = false;
  }
  const situa = (q: SituacaoClinica, texto: string): Promise<void> => vai({ situacao: q, ...(parar && aviso.trim() && { aviso: aviso.trim() }) }, texto, volta());
  const copia = (): Promise<void> => navigator.clipboard.writeText(linkDe(c.slug)).then(() => avisos.mostra('Endereço copiado.'), () => avisos.ruim('O navegador não deixou copiar.'));

  /** Enquanto ninguém entrou, dá para sortear outra senha e refazer o convite. */
  let chama = $state<'' | 'pede' | 'pronto'>('');
  let email = $state('');
  let senha = $state<string | null>(null);
  let erro = $state('');
  async function convida(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    mexe = true;
    erro = '';
    try {
      const n = await pede<ClinicaDaPlataforma & { senha_inicial: string | null }>('POST', '/plataforma/clinicas', { id: c.id, nome: c.nome, slug: c.slug, plano: c.plano.id, areas: c.areas.ids, jeito: c.areas.jeito, area: c.area, responsavel: c.responsavel, email: email.trim() }, { repete: true });
      onmudou(n);
      senha = n.senha_inicial;
      if (senha) chama = 'pronto';
      else erro = 'Este não é o e-mail do primeiro convite, ou alguém já entrou.';
    } catch (x) {
      erro = recado(x);
    }
    mexe = false;
  }
</script>

<div class="tudo">
  <dl class="dez">
    <div><dt>Pagamento</dt><dd><span><span class={['etiqueta', dia.tom]}>{dia.t}</span>{#if c.em_dia?.mes}<small>{reais(precoReal(c, planos))} por mês, no {c.plano.nome}{c.em_dia.sozinha ? ', no cartão' : ''}{c.desconto ? ', com desconto' : ''}</small>{:else}<small>Plano {c.plano.nome}, {reais(precoReal(c, planos))} por mês</small>{/if}</span><button class="bt solto" onclick={() => leva('dinheiro')}>Ver</button></dd></div>
    <div><dt>Quem usa</dt><dd><span><b>{ate ? `${c.usuarios} de ${plural(ate, 'pessoa', 'pessoas')}` : plural(c.usuarios, 'pessoa', 'pessoas')}</b><small>Último uso: {usou(c, agora).toLowerCase()}{c.a_mais ? `. Paga ${c.a_mais} a mais` : ''}</small></span></dd></div>
    <div><dt>O que falta</dt><dd>{#if pede_se.length}<ul>{#each pede_se as x (x.t)}<li><span>{x.t}</span><button class="bt" onclick={() => leva(x.v, x.abre)}>{x.faz}</button></li>{/each}</ul>{:else}<span>{dia.tom === 'critico' ? 'Só o pagamento.' : 'Nada. Tudo em dia.'}</span>{/if}</dd></div>
  </dl>
  {#if posso('clientes', 'cobranca')}<div class="linha quebra" role="group" aria-label="Fazer agora">
    {#if posso('cobranca') && !c.desconto}<button class="bt" onclick={() => leva('dinheiro', 'desconto')}>Dar desconto</button>{/if}
    <button class="bt" onclick={() => leva('recursos', 'todos')}>Liberar recurso</button>
    <button class="bt" onclick={() => leva('limites', 'pessoas')}>Mais uma pessoa</button>
    {#if posso('clientes')}<button class="bt" onclick={onavisa}>Avisar na tela dela</button>{/if}
    {#if c.telefone}<a class="bt" href={conversa(c.telefone, '')} target="_blank" rel="noreferrer">Chamar no WhatsApp</a>{/if}
  </div>{/if}
  <dl>
    <div><dt>Endereço</dt><dd><span class="corta">{c.endereco}</span><button class="bt solto so" aria-label="Copiar o endereço" title="Copiar o endereço" onclick={copia}><Icone nome="copia" /></button></dd></div>
    <div><dt>Quem responde</dt><dd>{c.responsavel}{#if !edita && posso('clientes')}<button class="bt solto so" aria-label="Mudar o cadastro" title="Mudar o cadastro" onclick={() => (edita = true)}><Icone nome="lapis" /></button>{/if}</dd></div>
    <div><dt>Telefone</dt><dd>{#if c.telefone}<a class="dedo" href={conversa(c.telefone, '')} target="_blank" rel="noreferrer">{telefone(c.telefone)}</a>{:else if posso('clientes')}<button class="bt link" onclick={() => (edita = true)}>Pôr o telefone</button>{:else}Sem telefone{/if}</dd></div>
    {#if c.email || posso('clientes')}<div><dt>E-mail</dt><dd><span class="corta">{c.email ?? 'Sem e-mail'}</span>{#if posso('clientes') && c.usada_em && !corrige}<button class="bt link" onclick={() => { corrige = true; certo = porque = codigo = naoFoi = ''; }}>Corrigir o da compra</button>{/if}</dd></div>{/if}
  </dl>
  {#if corrige}<form class="pilha caixa surge" onsubmit={corrigeEmail}><p>É o e-mail com que a pessoa que comprou entra. Confirme com ela por telefone antes: quem tem o endereço novo consegue trocar a senha.</p><label class="campo"><span>O e-mail certo</span><input class="entrada" type="email" required maxlength="200" autocomplete="off" data-foco bind:value={certo} /></label><label class="campo"><span>Por quê</span><input class="entrada" required minlength="3" maxlength="300" bind:value={porque} /></label><label class="campo"><span>O código do seu aplicativo, agora</span><input class="entrada" required inputmode="numeric" autocomplete="one-time-code" maxlength="12" bind:value={codigo} /></label>{#if naoFoi}<p class="erro" role="alert">{naoFoi}</p>{/if}<div class="linha"><button class="bt tinta" disabled={indo || codigo.trim().length < 6 || porque.trim().length < 3}>Corrigir e avisar</button><button type="button" class="bt solto" onclick={() => (corrige = false)}>Desistir</button></div></form>{/if}
  {#if edita}<form class="pilha caixa surge" onsubmit={(e) => { e.preventDefault(); void vai(cadastro(resp, area, tel, mail), 'Cadastro mudado.', cadastro(c.responsavel, c.area, c.telefone, c.email)); }}><label class="campo"><span>Quem responde</span><input class="entrada" required minlength="2" maxlength="120" data-foco bind:value={resp} /></label><label class="campo"><span>Especialidade, se tiver</span><input class="entrada" maxlength="80" bind:value={area} /></label><label class="campo"><span>Telefone com DDD</span><input class="entrada" type="tel" maxlength="20" bind:value={tel} /></label><label class="campo"><span>E-mail</span><input class="entrada" type="email" maxlength="200" bind:value={mail} /></label><div class="linha"><button class="bt tinta" disabled={indo}>Guardar</button><button type="button" class="bt solto" onclick={() => (edita = false)}>Desistir</button></div></form>{/if}

  {#if mostra}<section><h2>Pessoas por dia</h2><div class="uso" role="img" aria-label="Pessoas que usaram nos últimos 14 dias: {c.uso.join(', ')}">{#each c.uso as n, i (i)}<span title="{i === 13 ? 'Hoje' : `Há ${13 - i} dias`}: {plural(n, 'pessoa', 'pessoas')}"><i class={{ vez: i === 13 }} style:height="{n ? Math.max(4, (n / pico) * 44) : 2}px"></i></span>{/each}</div><p class="apoio">Hoje, {plural(c.uso[13] ?? 0, 'pessoa', 'pessoas')}. No melhor dos últimos 14, {pico}.</p></section>{/if}

  {#if chama === 'pronto'}<div class="pilha surge"><Convite jeito={c.areas.jeito} nome={c.nome} slug={c.slug} responsavel={c.responsavel} email={email.trim()} {senha} /></div>
  {:else if !c.usada_em && !parada}
    <Grupo titulo="Convite"><div class="dentro pilha">
      {#if chama}<form class="pilha surge" onsubmit={convida}><label class="campo"><span>E-mail de {c.responsavel}, o mesmo do primeiro convite</span><input class="entrada" type="email" required maxlength="200" autocomplete="off" data-foco bind:value={email} /></label>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<div class="linha"><button class="bt" disabled={indo}>Sortear senha e refazer</button><button type="button" class="bt solto" onclick={() => (chama = '')}>Desistir</button></div></form>
      {:else}<div class="linha larga quebra"><span>Ninguém entrou com a senha do convite ainda.</span>{#if posso('clientes')}<button class="bt" onclick={() => (chama = 'pede')}>Refazer o convite</button>{/if}</div>{/if}
    </div></Grupo>
  {/if}

  {#if c.situacao === 'implantacao'}
    <Grupo titulo="A chegada"><ol>{#each PASSOS as p, i (p)}{const n = $derived(i + 1)}<li class={{ feito: n < c.passo, vez: n === c.passo }}><i>{#if n < c.passo}<Icone nome="certo" />{:else}{n}{/if}</i><span class="cresce">{p}</span>{#if !posso('clientes')}{:else if n === c.passo}<button class="bt tinta" disabled={indo} onclick={async () => { mexe = true; await passo(c); mexe = false; }}>{n < 5 ? 'Pronto' : 'Pôr no ar'}</button>{:else if n === c.passo - 1}<button class="bt solto" disabled={indo} onclick={() => vai({ passo: n }, `Voltou para ${p.toLowerCase()}.`, { passo: c.passo })}>Voltar aqui</button>{/if}</li>{/each}</ol></Grupo>
  {/if}

  {#if posso('clientes', 'cobranca')}<section><h2>Situação</h2>
    {#if parar}
      {const q = $derived(parar)}
      <form class="pilha surge" onsubmit={(e) => { e.preventDefault(); void situa(q, `${c.nome}: ${SITUACAO[q].t.toLowerCase()}.`); }}>
        <label class="campo"><span>{q === 'atencao' ? 'O que está acontecendo' : 'O que a gerência da clínica vai ler'}</span><textarea class="entrada" rows="3" required minlength="3" maxlength="300" data-foco bind:value={aviso}></textarea></label>
        <div class="moldes">{#each MOLDES[q] as m (m)}<button type="button" class="pilula" onclick={() => (aviso = m)}>{m}</button>{/each}</div>
        {#if q !== 'atencao'}<ul class="efeito"><li>Ninguém escreve: nem agenda, nem prontuário, nem caixa.</li><li>Todos continuam lendo e baixando o que é da clínica.</li><li>Nada se apaga, e dá para voltar na hora.</li>{#if q === 'suspensa' && c.em_dia?.sozinha}<li>O Stripe continua cobrando o cartão dela. Para parar, abra <a href="#assinaturas">Assinaturas</a>.</li>{/if}</ul>{/if}
        <div class="linha"><button type="button" class="bt" onclick={() => (parar = null)}>Voltar</button><button class={['bt cresce', q === 'atencao' ? 'tinta' : 'critico']} disabled={indo || aviso.trim().length < 3}>{q === 'suspensa' ? 'Suspender agora' : q === 'encerrada' ? 'Encerrar o contrato' : 'Marcar'}</button></div>
      </form>
    {:else}
      <div class="linha quebra">
        {#if parada || c.situacao === 'atencao'}<button class="bt tinta" disabled={indo} onclick={() => situa('ativa', parada ? `${c.nome} voltou a funcionar.` : `${c.nome} está ativa.`)}>{parada ? 'Voltar a funcionar' : 'Resolvido'}</button>{:else}<button class="bt" onclick={() => { aviso = ''; parar = 'atencao'; }}>Pede atenção</button>{/if}
        {#if !parada}<button class="bt critico" onclick={() => { aviso = ''; parar = 'suspensa'; }}>Suspender</button>{/if}
        {#if c.situacao !== 'encerrada'}<button class="bt solto" onclick={() => { aviso = ''; parar = 'encerrada'; }}>Encerrar o contrato</button>{/if}
      </div>
    {/if}</section>{/if}

  <section><h2>Anotações e o que a Silvea fez</h2>
    {#if posso('clientes', 'cobranca')}<form class="linha nota" onsubmit={(e) => { e.preventDefault(); void anota(); }}><input class="entrada cresce" aria-label="Anotar" placeholder="O que ficou combinado" maxlength="600" bind:value={nota} /><button class="bt" disabled={indo || nota.trim().length < 3}>Anotar</button></form>{/if}
    {#if passou?.length}<ul class="passou">{#each passou as r (r.id)}<li><time>{alta(diaFalado(partes(r.quando, FUSO).dia, partes(agora, FUSO).dia))}, {horaDe(r.quando, FUSO)}</time><span>{quemFez(r)} {conta(r, planos)}</span></li>{/each}</ul>{/if}</section>
</div>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
  }
  h2 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  dl > div {
    display: grid;
    grid-template-columns: 130px minmax(0, 1fr);
    align-items: center;
    min-height: 38px;
    border-bottom: 1px solid var(--linha);
  }
  dl > div:last-child {
    border: 0;
  }
  .dez {
    padding: 2px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .dez > div {
    min-height: 56px;
    padding: 8px 0;
  }
  .dez b {
    font-weight: 600;
  }
  .dez small {
    display: block;
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .dez ul {
    flex: 1;
    display: grid;
    gap: 6px;
  }
  .dez li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin: 0;
    min-width: 0;
  }
  .caixa {
    padding: 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .dentro {
    padding: 12px 14px;
  }
  ol li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    padding: 6px 14px;
    color: var(--tinta-2);
  }
  ol li + li {
    border-top: 1px solid var(--linha);
  }
  ol i {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    flex: none;
    border: 1.5px solid var(--linha-forte);
    border-radius: 50%;
    font-size: 12px;
    font-style: normal;
    font-weight: 600;
  }
  .vez {
    color: var(--tinta);
    font-weight: 600;
  }
  .vez i {
    border-color: var(--cor);
    color: var(--tinta);
  }
  .feito i {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .moldes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .moldes button {
    height: auto;
    padding-block: 6px;
    text-align: left;
    white-space: normal;
  }
  .efeito {
    display: grid;
    gap: 6px;
  }
  .efeito li {
    display: flex;
    gap: 8px;
  }
  .nota {
    margin-bottom: 12px;
  }
  .uso {
    display: grid;
    grid-template-columns: repeat(14, 1fr);
    align-items: end;
    gap: 4px;
    height: 48px;
    margin-bottom: 6px;
  }
  .uso i {
    display: block;
    border-radius: 4px 4px 0 0;
    background: #c9cacb;
  }
  .uso .vez {
    background: var(--cor);
  }
  .passou {
    display: grid;
    gap: 8px;
  }
  .passou li {
    display: grid;
    grid-template-columns: 130px minmax(0, 1fr);
  }
  time {
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 760px) {
    .dez > div {
      grid-template-columns: 92px minmax(0, 1fr);
    }
  }
  @media (pointer: coarse) {
    dd a {
      display: inline-block;
      margin-block: -11px;
      padding-block: 11px;
    }
  }
</style>
