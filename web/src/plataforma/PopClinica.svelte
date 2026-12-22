<script lang="ts">
  import { posso } from './posso.svelte';
  import Grupo from '../config/Grupo.svelte';
  import type { ClinicaDaPlataforma, Plano, RegistroPlataforma, SituacaoClinica } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { alta, diaCheio, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Convite from './Convite.svelte';
  import { conta, FUSO, linkDe, PASSOS, saude, SITUACAO, usou, type Mudanca } from './dados';
  import DaClinica from './DaClinica.svelte';
  import EscolhePlano from './EscolhePlano.svelte';
  import Saude from './Saude.svelte';
  import { conversa } from './sistema';

  /** Tudo de uma clínica num lugar. Parar mostra antes o que a gerência vai ler. */
  interface Props { c: ClinicaDaPlataforma; planos: Plano[]; de?: Origem | undefined; onfecha: () => void; faz: (c: ClinicaDaPlataforma, m: Mudanca, texto: string, volta: Mudanca) => Promise<boolean>; passo: (c: ClinicaDaPlataforma) => Promise<boolean>; onmudou: (c: ClinicaDaPlataforma) => void; onmexeu: () => void }
  const { c, planos, de, onfecha, faz, passo, onmudou, onmexeu }: Props = $props();
  const agora = Date.now();
  let indo = $state(false);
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
  let preco = $state<string | null>(null);
  let dia = $state(10);
  const doPlano = $derived(planos.find((p) => p.id === c.plano.id)?.preco ?? 0);
  async function combina(): Promise<void> {
    const v = preco!.trim() ? leReais(preco!) : doPlano;
    if (v === null) return void avisos.ruim('Escreva o valor só com números.');
    await vai({ valor: v === doPlano ? -1 : v, dia_vence: dia }, `${c.nome}: ${reais(v)} por mês, no dia ${dia}.`, { valor: c.valor ?? -1, dia_vence: c.dia_vence });
    preco = null;
  }
  let nota = $state('');
  async function anota(): Promise<void> {
    indo = true;
    try {
      await pede('POST', `/plataforma/clinicas/${c.id}/anotar`, { texto: nota.trim() }, { repete: false });
      nota = '';
      await historia();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
  }
  const pico = $derived(Math.max(1, ...c.uso));
  const mostra = $derived(c.uso.some((n) => n));
  const parada = $derived(c.situacao === 'suspensa' || c.situacao === 'encerrada');
  const s = $derived(saude(c, planos.find((p) => p.id === c.plano.id)?.usuarios_ate ?? null, agora));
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
  /** Voltar para suspensa pede o aviso de novo: vai o mesmo que estava. */
  const volta = (): Mudanca => ({ situacao: c.situacao, ...(c.aviso && { aviso: c.aviso }) });
  async function vai(m: Mudanca, texto: string, de: Mudanca): Promise<void> {
    indo = true;
    if (await faz(c, m, texto, de)) {
      parar = null;
      edita = false;
    }
    indo = false;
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
    indo = true;
    erro = '';
    try {
      const n = await pede<ClinicaDaPlataforma & { senha_inicial: string | null }>('POST', '/plataforma/clinicas', { id: c.id, nome: c.nome, slug: c.slug, plano: c.plano.id, area: c.area, responsavel: c.responsavel, email: email.trim() }, { repete: true });
      onmudou(n);
      senha = n.senha_inicial;
      if (senha) chama = 'pronto';
      else erro = 'Este não é o e-mail do primeiro convite, ou alguém já entrou.';
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop titulo={c.nome} sub="{c.area ? `${c.area}. ` : ''}Cliente desde {diaCheio(c.desde)}" tipo="gaveta" {de} largura={560} {onfecha}>
  {#snippet children()}
    <div class="tudo">
      <div class="linha quebra"><span class={['etiqueta', SITUACAO[c.situacao].tom]}>{SITUACAO[c.situacao].t}</span>{#if s.t !== c.aviso}<Saude {s} />{/if}</div>
      {#if c.aviso}<blockquote><small>{parada ? 'A gerência lê isto no lugar da tela de escrever' : 'Por que pede atenção'}</small>{c.aviso}</blockquote>{/if}

      <dl>
        <div><dt>Endereço</dt><dd><span class="corta">{c.endereco}</span><button class="bt solto so" aria-label="Copiar o endereço" title="Copiar o endereço" onclick={copia}><Icone nome="copia" /></button></dd></div>
        <div><dt>Último uso</dt><dd>{usou(c, agora)}</dd></div>
        <div><dt>Pessoas</dt><dd>{plural(c.usuarios, 'pessoa usa', 'pessoas usam')}</dd></div>
                <div><dt>Quem responde</dt><dd>{c.responsavel}{#if !edita && posso('clientes')}<button class="bt solto so" aria-label="Mudar o cadastro" title="Mudar o cadastro" onclick={() => (edita = true)}><Icone nome="lapis" /></button>{/if}</dd></div>
        <div><dt>Telefone</dt><dd>{#if c.telefone}<a href={conversa(c.telefone, '')} target="_blank" rel="noreferrer">{c.telefone}</a>{:else if posso('clientes')}<button class="bt link" onclick={() => (edita = true)}>Pôr o telefone</button>{:else}Sem telefone{/if}</dd></div>
        {#if c.email}<div><dt>E-mail</dt><dd><span class="corta">{c.email}</span></dd></div>{/if}
      </dl>
      {#if edita}<form class="pilha caixa surge" onsubmit={(e) => { e.preventDefault(); void vai(cadastro(resp, area, tel, mail), 'Cadastro mudado.', cadastro(c.responsavel, c.area, c.telefone, c.email)); }}><label class="campo"><span>Quem responde</span><input class="entrada" required minlength="2" maxlength="120" data-foco bind:value={resp} /></label><label class="campo"><span>O que a clínica atende</span><input class="entrada" maxlength="80" bind:value={area} /></label><label class="campo"><span>Telefone com DDD</span><input class="entrada" type="tel" maxlength="20" bind:value={tel} /></label><label class="campo"><span>E-mail</span><input class="entrada" type="email" maxlength="200" bind:value={mail} /></label><div class="linha"><button class="bt tinta" disabled={indo}>Guardar</button><button type="button" class="bt solto" onclick={() => (edita = false)}>Desistir</button></div></form>{/if}

      {#if mostra}<section><h2>Pessoas por dia</h2><div class="uso" role="img" aria-label="Pessoas que usaram nos últimos 14 dias: {c.uso.join(', ')}">{#each c.uso as n, i (i)}<span title="{i === 13 ? 'Hoje' : `Há ${13 - i} dias`}: {plural(n, 'pessoa', 'pessoas')}"><i class={{ vez: i === 13 }} style:height="{n ? Math.max(4, (n / pico) * 44) : 2}px"></i></span>{/each}</div><p class="apoio">Hoje, {plural(c.uso[13] ?? 0, 'pessoa', 'pessoas')}. No melhor dos últimos 14, {pico}.</p></section>{/if}

      {#if chama === 'pronto'}<div class="pilha surge"><Convite nome={c.nome} slug={c.slug} responsavel={c.responsavel} email={email.trim()} {senha} /></div>
      {:else if !c.usada_em && !parada}
        <Grupo titulo="Convite"><div class="dentro pilha">
          {#if chama}<form class="pilha surge" onsubmit={convida}><label class="campo"><span>E-mail de {c.responsavel}, o mesmo do primeiro convite</span><input class="entrada" type="email" required maxlength="200" autocomplete="off" data-foco bind:value={email} /></label>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<div class="linha"><button class="bt" disabled={indo}>Sortear senha e refazer</button><button type="button" class="bt solto" onclick={() => (chama = '')}>Desistir</button></div></form>
          {:else}<div class="linha larga quebra"><span class="cresce">Ninguém entrou com a senha do convite ainda.</span>{#if posso('clientes')}<button class="bt" onclick={() => (chama = 'pede')}>Refazer o convite</button>{/if}</div>{/if}
        </div></Grupo>
      {/if}

      {#if c.situacao === 'implantacao'}
        <Grupo titulo="A chegada"><ol>{#each PASSOS as p, i (p)}{const n = $derived(i + 1)}<li class={{ feito: n < c.passo, vez: n === c.passo }}><i>{#if n < c.passo}<Icone nome="certo" />{:else}{n}{/if}</i><span class="cresce">{p}</span>{#if !posso('clientes')}{:else if n === c.passo}<button class="bt tinta" disabled={indo} onclick={async () => { indo = true; await passo(c); indo = false; }}>{n < 5 ? 'Pronto' : 'Pôr no ar'}</button>{:else if n === c.passo - 1}<button class="bt solto" disabled={indo} onclick={() => vai({ passo: n }, `Voltou para ${p.toLowerCase()}.`, { passo: c.passo })}>Voltar aqui</button>{/if}</li>{/each}</ol></Grupo>
      {/if}

      <section><h2>Plano</h2><EscolhePlano {planos} valor={c.plano.id} usuarios={c.usuarios} parado={indo || !posso('cobranca')} onmuda={(p) => vai({ plano: p }, `${c.nome} agora está no plano ${planos.find((x) => x.id === p)?.nome}.`, { plano: c.plano.id })} />
        {#if preco === null}<div class="linha larga quebra paga"><span class="cresce">Paga {reais(c.valor ?? doPlano)} por mês{c.valor === null ? ', o preço do plano' : ', valor combinado'}, no dia {c.dia_vence}.</span>{#if posso('cobranca')}<button class="bt" onclick={() => { preco = noCampo(c.valor ?? doPlano); dia = c.dia_vence; }}>Combinar outro</button>{/if}</div>
        {:else}<form class="pilha caixa surge" onsubmit={(e) => { e.preventDefault(); void combina(); }}><div class="par"><label class="campo"><span>Por mês</span><input class="entrada" inputmode="decimal" data-foco bind:value={preco} /></label><label class="campo"><span>Vence no dia</span><input class="entrada" type="number" min="1" max="28" required bind:value={dia} /></label></div><div class="linha"><button class="bt tinta" disabled={indo}>Guardar</button>{#if c.valor !== null}<button type="button" class="bt" onclick={() => { preco = noCampo(doPlano); }}>Preço do plano</button>{/if}<button type="button" class="bt solto" onclick={() => (preco = null)}>Desistir</button></div></form>{/if}
      </section>

      {#if c.situacao !== 'encerrada'}<DaClinica {c} onmudou={() => { onmexeu(); void historia(); }} />{/if}

      {#if posso('clientes', 'cobranca')}<section><h2>Situação</h2>
        {#if parar}
          {const q = $derived(parar)}
          <form class="pilha surge" onsubmit={(e) => { e.preventDefault(); void situa(q, `${c.nome}: ${SITUACAO[q].t.toLowerCase()}.`); }}>
            <label class="campo"><span>{q === 'atencao' ? 'O que está acontecendo' : 'O que a gerência da clínica vai ler'}</span><textarea class="entrada" rows="3" required minlength="3" maxlength="300" data-foco bind:value={aviso}></textarea></label>
            <div class="moldes">{#each MOLDES[q] as m (m)}<button type="button" class="pilula" onclick={() => (aviso = m)}>{m}</button>{/each}</div>
            {#if q !== 'atencao'}<ul class="efeito"><li>Ninguém escreve: nem agenda, nem prontuário, nem caixa.</li><li>Todos continuam lendo e baixando o que é da clínica.</li><li>Nada se apaga, e dá para voltar na hora.</li></ul>{/if}
            <div class="linha"><button type="button" class="bt" onclick={() => (parar = null)}>Voltar</button><button class={['bt cresce', q === 'atencao' ? 'tinta' : 'critico']} disabled={indo || aviso.trim().length < 3}>{q === 'suspensa' ? 'Suspender agora' : q === 'encerrada' ? 'Encerrar o contrato' : 'Marcar'}</button></div>
          </form>
        {:else}
          <div class="linha quebra">
            {#if parada || c.situacao === 'atencao'}<button class="bt tinta" disabled={indo} onclick={() => situa('ativa', `${c.nome} está ativa.`)}>{parada ? 'Voltar a funcionar' : 'Resolvido'}</button>{:else}<button class="bt" onclick={() => { aviso = ''; parar = 'atencao'; }}>Pede atenção</button>{/if}
            {#if !parada}<button class="bt critico" onclick={() => { aviso = ''; parar = 'suspensa'; }}>Suspender</button>{/if}
            {#if c.situacao !== 'encerrada'}<button class="bt solto" onclick={() => { aviso = ''; parar = 'encerrada'; }}>Encerrar o contrato</button>{/if}
          </div>
        {/if}</section>{/if}

      <section><h2>Anotações e o que a Silvea fez</h2>
        {#if posso('clientes', 'cobranca')}<form class="linha nota" onsubmit={(e) => { e.preventDefault(); void anota(); }}><input class="entrada cresce" aria-label="Anotar" placeholder="O que ficou combinado" maxlength="600" bind:value={nota} /><button class="bt" disabled={indo || nota.trim().length < 3}>Anotar</button></form>{/if}
        {#if passou?.length}<ul class="passou">{#each passou as r (r.id)}<li><time>{alta(diaFalado(partes(r.quando, FUSO).dia, partes(agora, FUSO).dia))}, {horaDe(r.quando, FUSO)}</time><span>{r.quem ?? 'O servidor'} {conta(r, planos)}</span></li>{/each}</ul>{/if}</section>
    </div>
  {/snippet}
</Pop>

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
  blockquote {
    margin: 0;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  blockquote small {
    display: block;
    margin-bottom: 2px;
    color: var(--atencao);
    font-size: 12.5px;
    font-weight: 550;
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
  .par {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .paga {
    margin-top: 10px;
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
</style>
