<script lang="ts">
  import { onMount } from 'svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Carteirinha from './Carteirinha.svelte';
  import { nivel, quantas, renova, sobra, tomDe, type Conta, type Inteira, type Mensalidade, type Uso } from './regra';

  /** Uma pessoa no plano: o que ainda pode usar, o que já usou e as mensalidades. Todo uso se desfaz. */
  interface Props { id: Id; de: Origem; onfecha: () => void; onmudou?: () => void; compromisso?: Id | undefined }
  const { id, de, onfecha, onmudou, compromisso }: Props = $props();
  let d = $state.raw<Inteira | null>(null);
  let conta = $state.raw<Conta | null>(null);
  let parte = $state<'' | 'sai' | 'dependente' | 'libera'>('');
  let motivo = $state<string | null>(null);
  let papel = $state.raw<Origem | null>(null);
  let quem = $state<Id | null>(null);
  let libera = $state<{ procedimento_id: Id; nome: string; porque: string } | null>(null);
  let texto = $state('');
  let erro = $state('');
  let indo = $state(false);
  const base = $derived(`/clube/adesoes/${id}`);
  const a = $derived(d?.adesao);
  const c = $derived(a?.contrato);
  const ativa = $derived(a?.situacao === 'ativa');
  const cuida = $derived(sessao.pode('EditarFinanceiro'));
  const pessoa = $derived(quem ?? a?.titular.id ?? '');
  async function busca(): Promise<void> {
    try {
      d = await le<Inteira>(base);
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['clube', 'caixa'], () => void busca());
  });
  async function faz(f: () => Promise<Inteira>): Promise<boolean> {
    if (indo) return false;
    indo = true;
    erro = '';
    try {
      d = await f();
      onmudou?.();
      return true;
    } catch (e) {
      erro = recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  const FORA = ['na_espera', 'em_atraso', 'limite_usado'];
  async function usa(procedimento_id: Id, nome: string, liberado?: string): Promise<void> {
    const uso = uuid7();
    let porque = '';
    const ok = await faz(() => pede<Inteira>('POST', `${base}/usos`, { id: uso, paciente_id: pessoa, procedimento_id, compromisso_id: compromisso, liberado }, { repete: true }).catch((e: unknown) => {
      if (cuida && !liberado && FORA.includes((e as { codigo?: string }).codigo ?? '')) porque = recado(e);
      throw e;
    }));
    if (ok) {
      parte = '';
      libera = null;
      texto = '';
      avisos.mostra(`${nome}: uso anotado no plano`, () => void desfaz(d?.usos.find((u) => u.id === uso)));
    } else if (porque) {
      erro = '';
      libera = { procedimento_id, nome, porque };
      parte = 'libera';
    }
  }
  async function desfaz(u: Uso | undefined): Promise<void> {
    if (u && (await faz(() => pede<Inteira>('POST', `/clube/usos/${u.id}/desfazer`, { versao: u.versao })))) avisos.mostra(`${u.procedimento.nome} voltou para o plano`);
  }
  async function abreSaida(): Promise<void> {
    parte = 'sai';
    motivo = null;
    try {
      conta = await le<Conta>(`${base}/conta`);
    } catch (e) {
      erro = recado(e);
    }
  }
  async function sai(): Promise<void> {
    if (!a || !motivo) return;
    if (await faz(() => pede<Inteira>('POST', `${base}/cancelar`, { versao: a.versao, motivo }))) {
      parte = '';
      avisos.mostra(`${a.titular.nome} saiu do plano`, () => void volta());
    }
  }
  const volta = async (): Promise<void> => void (a && d && (await faz(() => pede<Inteira>('POST', `${base}/reabrir`, { versao: d!.adesao.versao }))) && avisos.mostra(`${a.titular.nome} voltou para o plano`));
  const poe = (p: Id, dentro: boolean): Promise<boolean> => faz(() => pede<Inteira>('PUT', `${base}/pessoas/${p}`, { versao: a!.versao, dentro }));
  const meses = $derived([...(d?.mensalidades ?? [])].reverse().slice(-12));
  /** A mensalidade que já venceu, ou vence hoje: quem está na frente paga aqui, e o plano volta a valer. */
  const paga = $derived(cuida || sessao.pode('ReceberNoBalcao') ? (d?.mensalidades ?? []).filter((m) => m.situacao === 'previsto' && m.vence_em <= sessao.hoje).sort((x, y) => x.numero - y.numero)[0] : undefined);
  const DIZ = { pago: 'recebida', vencida: 'venceu e não entrou', futura: 'ainda vai vencer', fora: 'saiu do caixa' };
  function caixa(m: Mensalidade): void {
    onfecha();
    rota.vai(`/caixa?mes=${m.vence_em.slice(0, 7)}&dia=${m.vence_em}`);
  }
</script>

<Pop titulo={a?.titular.nome ?? 'Plano'} sub={c ? `${reais(c.preco)} por mês, vence dia ${a!.dia_vence}` : ''} tipo="gaveta" largura={440} {de} {onfecha}>
  {#snippet children(fecha)}
    {#if d && a && c}
      <div class="pilha">
        <Carteirinha plano={c.nome} nome={a.titular.nome} desde={a.inicio} nivel={nivel(d.saldo)} parado={!ativa} clinica={sessao.clinica?.nome ?? ''} />
        {#if !ativa}<p class="fora"><b>Saiu do plano.</b> {a.motivo}</p>
        {:else if d.libera_em > sessao.hoje}<p class="nota">Começa a valer em {diaCheio(d.libera_em)}.</p>{/if}
        {#if a.atrasadas}<p class="fora">{plural(a.atrasadas, 'mensalidade venceu', 'mensalidades venceram')} e não {a.atrasadas > 1 ? 'entraram' : 'entrou'}. Até receber, o uso fica parado.</p>{/if}

        {#if paga && !parte}<button class="bt todo" onclick={(e) => (pedidos.receber = { id: a.titular.id, nome: a.titular.nome, so: true, conta: paga.lancamento_id, de: origemDe(e) })}>Receber {reais(paga.valor)}</button>{/if}

        {#if parte === 'sai'}
          <section class="pilha sobe">
            <h2>Antes de tirar {primeiro(a.titular.nome)} do plano</h2>
            {#if conta}<dl>
              <div><dt>Já pagou{conta.meses_pagos ? `, em ${plural(conta.meses_pagos, 'mês', 'meses')}` : ''}</dt><dd>{reais(conta.pago)}</dd></div>
              <div><dt>Usou, pelo preço da tabela</dt><dd>{reais(conta.usado_na_tabela)}</dd></div>
              <div><dt>Continua devendo</dt><dd>{reais(conta.deve)}</dd></div>
              <div><dt>Sai do caixa, {plural(conta.meses_que_saem, 'mês', 'meses')}</dt><dd>{reais(conta.sai_do_caixa)}</dd></div>
            </dl>{/if}
            <Chips nome="Por que está saindo" opcoes={['Vai mudar de cidade', 'Usa pouco', 'Pesou no bolso', 'Entrou por engano', 'Outro motivo'].map((m) => ({ v: m, t: m }))} valor={motivo} onmuda={(v) => (motivo = v)} />
            <div class="linha"><button class="bt cresce" onclick={() => (parte = '')}>Voltar</button><button class="bt critico cresce" disabled={!motivo || indo} onclick={sai}>Tirar do plano</button></div>
          </section>
        {:else if parte === 'libera' && libera}
          <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); if (libera && texto.trim().length > 1) void usa(libera.procedimento_id, libera.nome, texto.trim()); }}>
            <h2>Liberar {libera.nome.toLowerCase()} mesmo assim?</h2>
            <p class="apoio">{libera.porque} O motivo fica no histórico com o seu nome.</p>
            <!-- svelte-ignore a11y_autofocus -->
            <label class="campo"><span>Motivo</span><input class="entrada" maxlength="200" autofocus bind:value={texto} /></label>
            <div class="linha"><button type="button" class="bt cresce" onclick={() => (parte = '')}>Voltar</button><button class="bt tinta cresce" disabled={texto.trim().length < 2 || indo}>Liberar</button></div>
          </form>
        {:else}
          <section>
            <h2>O que o plano inclui</h2>
            {#if a.pessoas.length > 1 && ativa}<div class="quem"><Chips nome="Quem vai usar" opcoes={a.pessoas.map((p) => ({ v: p.id, t: primeiro(p.nome) }))} valor={pessoa} onmuda={(v) => (quem = v)} /></div>{/if}
            <ul>
              {#each c.inclui as i (i.procedimento_id)}
                {const s = $derived(d.saldo.find((x) => x.procedimento_id === i.procedimento_id))}
                {const resta = $derived(s ? sobra(s) : 0)}
                <li>
                  <span class="cresce"><b>{i.nome}</b><small>{quantas(i)}{#if s && resta === 0}. Já usou, volta em {diaCurto(s.volta_em)}{/if}</small></span>
                  {#if s && s.vezes !== null && s.vezes <= 8}<span class="gotas" role="img" aria-label="{s.usadas} de {s.vezes} usadas">{#each { length: s.vezes }, n (n)}<i class={{ usada: n < s.usadas }}></i>{/each}</span>{:else if s}<small>{plural(s.usadas, 'vez', 'vezes')}</small>{/if}
                  {#if ativa}<button class="bt" disabled={indo || (resta === 0 && !cuida)} onclick={() => usa(i.procedimento_id, i.nome)}>{resta === 0 ? 'Usar a mais' : 'Usar'}</button>{/if}
                </li>
              {/each}
              {#if c.desconto}<li><span class="cresce"><b>{c.desconto}% a menos</b><small>em tudo que o plano não inclui</small></span></li>{/if}
            </ul>
          </section>
          {#if meses.length}
            <section>
              <h2>Mensalidades</h2>
              <div class="ano">{#each meses as m (m.numero)}{const t = $derived(tomDe(m, sessao.hoje))}<button class={t} title="{diaCheio(m.vence_em)}, {reais(m.valor)}, {DIZ[t]}" aria-label="Mês {m.numero}, {diaCheio(m.vence_em)}, {reais(m.valor)}, {DIZ[t]}. Ver no caixa" disabled={!sessao.pode('VerFinanceiro')} onclick={() => caixa(m)}><i></i><small>{diaCurto(m.vence_em).slice(3)}</small></button>{/each}</div>
              {#if ativa && renova(a, sessao.hoje)}<div class="linha larga"><p class="apoio cresce">A última prevista vence em {diaCurto(a.vai_ate!)}.</p><button class="bt" disabled={indo} onclick={async () => { if (await faz(() => pede<Inteira>('POST', `${base}/renovar`, { versao: a.versao }))) avisos.mostra('Mais doze meses no caixa'); }}>Renovar por um ano</button></div>{/if}
            </section>
          {/if}
          {#if c.dependentes || a.pessoas.length > 1}
            <section>
              <h2>Quem está junto</h2>
              <ul>
                {#each a.pessoas as p (p.id)}<li><span class="cresce"><Pessoa id={p.id} nome={p.nome} />{#if p.titular}<small>titular</small>{/if}</span>{#if ativa && !p.titular}<button class="bt solto" disabled={indo} onclick={async () => { if (await poe(p.id, false)) avisos.mostra(`${p.nome} saiu`, () => void poe(p.id, true)); }}>Tirar</button>{/if}</li>{/each}
              </ul>
              {#if parte === 'dependente'}<AchaPaciente rotulo="Quem entra" foco onescolhe={async (p) => { if (p && (await poe(p.id, true))) { parte = ''; avisos.mostra(`${p.nome} entrou no plano`, () => void poe(p.id, false)); } }} />
              {:else if ativa && a.pessoas.length - 1 < c.dependentes}<button class="bt" onclick={() => (parte = 'dependente')}>Pôr dependente</button>{/if}
            </section>
          {/if}
          {#if d.usos.length}
            <section>
              <h2>Já usou</h2>
              <ul>
                {#each d.usos.slice(0, 12) as u (u.id)}<li class={{ desfeito: u.desfeito_em }}><span class="cresce"><b>{u.procedimento.nome}</b><small>{diaCheio(u.dia)}, {primeiro(u.paciente.nome)}. {u.desfeito_em ? 'Desfeito' : `Vale ${reais(u.valor)} na tabela`}{u.liberado ? `. Liberado: ${u.liberado}` : ''}</small></span>{#if !u.desfeito_em}<button class="bt solto" disabled={indo} onclick={() => desfaz(u)}>Desfazer</button>{/if}</li>{/each}
              </ul>
            </section>
          {/if}
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if !parte}
          <div class="linha">{#if sessao.pode('VerFichaPaciente')}<button class="bt cresce" onclick={() => { fecha(); rota.vai(`/pacientes/${a.titular.id}`); }}>Abrir a ficha</button>{/if}{#if ativa}<button class="bt critico cresce" onclick={abreSaida}>Tirar do plano</button>{:else}<button class="bt tinta cresce" disabled={indo} onclick={volta}>Voltar para o plano</button>{/if}</div>
          {#if sessao.pode('VenderPacote')}<button class="bt todo" onclick={(e) => (papel = origemDe(e))}>Imprimir o contrato</button>{/if}
          <p class="apoio">{d.aviso}</p>
        {/if}
      </div>
    {:else if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {/snippet}
</Pop>
{#if papel && a}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Contrato do plano" sub={a.titular.nome} folhas={[{ nome: 'Contrato', caminho: `${base}/papel` }]} de={papel!} onfecha={() => (papel = null)} />{/await}{/if}

<style>
  h2 {
    margin-bottom: 6px;
    font-size: 14px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    border-top: 1px solid var(--linha);
  }
  li:first-child {
    border-top: 0;
  }
  li b {
    display: block;
    font-weight: 550;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .quem {
    margin: 4px 0 8px;
  }
  .gotas {
    display: flex;
    gap: 5px;
  }
  .gotas i {
    width: 11px;
    height: 11px;
    border: 1.5px solid var(--link);
    border-radius: 0 50% 50% 50%;
    transform: rotate(45deg);
    transition: background-color 420ms var(--curva);
  }
  .usada {
    background: var(--cor);
  }
  .ano {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 4px;
    margin-bottom: 8px;
  }
  .ano button {
    display: grid;
    justify-items: center;
    gap: 5px;
    min-height: 44px;
    padding: 0;
    border-radius: 7px;
  }
  .ano button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .ano i {
    width: 100%;
    height: 20px;
    border: 1px solid var(--linha-forte);
    border-radius: 5px;
  }
  .ano small {
    font-size: 11.5px;
  }
  .pago i {
    border-color: var(--feito);
    background: var(--feito);
  }
  .vencida i {
    border-color: var(--critico);
    background: repeating-linear-gradient(135deg, var(--critico-suave) 0 4px, var(--critico) 4px 5px);
  }
  .fora i {
    border-style: dashed;
    opacity: 0.6;
  }
  .desfeito b {
    color: var(--tinta-2);
    text-decoration: line-through;
  }
  p.fora,
  .nota {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    padding: 10px 13px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13.5px;
  }
  .nota {
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 0;
    border-bottom: 1px solid var(--linha);
  }
  dd {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
