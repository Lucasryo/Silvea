<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { diaCurto } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { abreTexto, comeca, doBanco, leOfx, livres, manda, resolvida, type Escolha, type Par } from './extrato';

  /** O extrato de um lado, as contas da clínica do outro. A Silvea junta e diz por quê; a pessoa confirma. */
  const { de, onfecha, onmudou }: { de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  let v = $state<Escolha[]>([]);
  let lendo = $state(false);
  let sobre = $state(false);
  let erro = $state('');
  let indo = $state(false);
  let campo = $state<HTMLInputElement>();
  const POR_VEZ = 200;

  async function abre(a: File | undefined): Promise<void> {
    if (!a) return;
    erro = '';
    lendo = true;
    try {
      if (a.size > 5_000_000) throw new Error('grande');
      const linhas = leOfx(abreTexto(await a.arrayBuffer()));
      if (!linhas.length) throw new Error('vazio');
      const r = await pede<{ itens: Par[] }>('POST', '/caixa/extrato', { itens: linhas });
      const par = new Map(r.itens.map((p) => [p.id, p]));
      v = linhas.map((l) => comeca(l, par.get(l.id)!));
    } catch (e) {
      erro = e instanceof Error && e.message === 'vazio' ? 'Não achei lançamentos neste arquivo. No site do banco, exporte o extrato em OFX.' : e instanceof Error && e.message === 'grande' ? 'Arquivo grande demais. Exporte um mês por vez.' : recado(e);
    } finally {
      lendo = false;
      if (campo) campo.value = '';
    }
  }
  const da = (...j: string[]): Escolha[] => v.filter((e) => j.includes(e.p.jeito));
  const GRUPOS = $derived([
    { t: 'Achei a conta', v: da('certo') },
    { t: 'Parece ser', v: da('provavel') },
    { t: 'Você escolhe', v: da('duvida') },
    { t: 'Ninguém esperava', v: da('sem') },
  ].filter((g) => g.v.length));
  const jaVi = $derived(da('ja'));
  const ja = $derived(jaVi.length);
  const vao = $derived(v.filter(resolvida));
  const entra = $derived(vao.reduce((s, e) => s + Math.max(e.l.valor, 0), 0));
  const sai = $derived(vao.reduce((s, e) => s + Math.max(-e.l.valor, 0), 0));

  async function confirma(fecha: () => void): Promise<void> {
    if (!vao.length || indo) return;
    indo = true;
    erro = '';
    const quantos = vao.length;
    const [e1, s1] = [entra, sai];
    try {
      // Cada parte é tudo ou nada: o que já foi some da lista, e o resto pode tentar de novo.
      for (let parte = vao.slice(0, POR_VEZ); parte.length; parte = v.filter(resolvida).slice(0, POR_VEZ)) {
        await pede('POST', '/caixa/extrato/confirmar', { itens: parte.map((e) => manda(e, uuid7)) });
        const foi = new Set(parte.map((e) => e.l.id));
        v = v.filter((e) => !foi.has(e.l.id));
      }
      fecha();
      onmudou();
      festa.mostra('Caixa igual ao banco', `${plural(quantos, 'linha conferida', 'linhas conferidas')}: ${[e1 && `entraram ${reais(e1)}`, s1 && `saíram ${reais(s1)}`].filter(Boolean).join(', ')}`);
    } catch (e) {
      erro = recado(e);
      onmudou();
    } finally {
      indo = false;
    }
  }
</script>

{#snippet linha(e: Escolha, i: number)}
  <li class={{ fora: !e.sim && e.p.jeito !== 'sem' && e.p.jeito !== 'duvida' }} style:--i={Math.min(i, 14)}>
    <span class="marca">{#if e.p.jeito === 'certo' || e.p.jeito === 'provavel'}<Caixinha nome="Confirmar {reais(Math.abs(e.l.valor))} de {doBanco(e.l.texto)}" sim={e.sim} onmuda={() => (e.sim = !e.sim)} />{/if}</span>
    <div class="banco"><b>{e.l.valor < 0 ? '\u2212 ' : ''}{reais(Math.abs(e.l.valor))}</b><small class="corta" title={e.l.texto}>{diaCurto(e.l.dia)}, {doBanco(e.l.texto)}</small></div>
    <i class={['fio', e.p.jeito, { solto: !resolvida(e) }]} aria-hidden="true"></i>
    <div class="conta">
      {#if e.p.jeito === 'sem'}
        <input class="entrada" aria-label="O que é {doBanco(e.l.texto)}" maxlength="200" placeholder={e.l.valor < 0 ? 'Lançar como, ex.: tarifa do banco' : 'Lançar como, ex.: aluguel da sala'} bind:value={e.novo} oninput={() => (e.sim = true)} />
      {:else if e.p.jeito === 'duvida'}
        {const v2 = $derived(livres(e, v))}
        <select class="entrada" aria-label="De quem é {reais(Math.abs(e.l.valor))} em {diaCurto(e.l.dia)}" value={e.conta ?? ''} onchange={(x) => { e.conta = x.currentTarget.value || null; e.sim = Boolean(e.conta); }}><option value="">{v2.length ? 'De quem é?' : 'Sem conta livre'}</option>{#each v2 as o (o.id)}<option value={o.id}>{o.nome ?? o.descricao}, {o.nome ? `${o.descricao}, ` : ''}{diaCurto(o.vence_em)}</option>{/each}</select>{#if v2.length && e.p.porque.startsWith('A primeira') && !e.conta}<small>{e.p.porque}</small>{/if}
      {:else}
        {const o = $derived(e.p.opcoes[0]!)}
        <b class="corta">{o.nome ?? o.descricao}</b><small class={e.p.jeito}>{e.p.porque}</small>
      {/if}
    </div>
  </li>
{/snippet}

<Pop titulo="Conferir com o extrato" sub={v.length ? `${plural(v.length, 'linha', 'linhas')} do banco${ja ? `, ${plural(ja, 'já estava', 'já estavam')} no caixa` : ''}` : 'O arquivo do banco encontra as contas da clínica'} tipo="gaveta" largura={680} {de} {onfecha}>
  {#snippet children()}
    {#if lendo}<Osso n={7} alto={52} />
    {:else if !v.length}
      <label class={['solta', { sobre }]} ondragover={(e) => { e.preventDefault(); sobre = true; }} ondragleave={() => (sobre = false)} ondrop={(e) => { e.preventDefault(); sobre = false; void abre(e.dataTransfer?.files[0]); }}>
        <Icone nome="baixa" t={26} /><b>Solte aqui o extrato em OFX</b><span class="apoio">ou toque para escolher. Todo banco exporta, no menu do extrato.</span>
        <input bind:this={campo} class="so-leitor" type="file" accept=".ofx,.OFX,application/x-ofx" onchange={(e) => void abre(e.currentTarget.files?.[0])} />
      </label>
      <p class="miudo">O arquivo fica no seu computador. Vão só dia, valor e descrição, e a descrição não é guardada.</p>
    {:else}
      {#each GRUPOS as g (g.t)}
        <h3>{g.t}<span>{g.v.length}</span></h3>
        <ul>{#each g.v as e, i (e.l.id)}{@render linha(e, i)}{/each}</ul>
      {:else}<p class="apoio nada">Tudo o que está neste extrato já estava no caixa.</p>{/each}
      {#if ja}<details><summary>{plural(ja, 'linha que já estava', 'linhas que já estavam')} no caixa</summary><ul class="antes">{#each jaVi as e (e.l.id)}<li><span class="cresce corta">{diaCurto(e.l.dia)}, {doBanco(e.l.texto)}</span><span class="apoio corta">{e.p.opcoes[0]?.nome ?? e.p.opcoes[0]?.descricao ?? e.p.porque}</span><b>{reais(Math.abs(e.l.valor))}</b></li>{/each}</ul></details>{/if}
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {/snippet}
  {#snippet pe(fecha)}
    {#if v.length}<p class="cresce soma" role="status">{vao.length ? [entra && `Entram ${reais(entra)}`, sai && `saem ${reais(sai)}`].filter(Boolean).join(' e ').replace(/^s/, 'S') : 'Nada marcado'}</p>{/if}
    <button class="bt tinta" disabled={!vao.length || indo} onclick={() => confirma(fecha)}>{vao.length ? `Confirmar ${vao.length}` : 'Confirmar'}</button>
  {/snippet}
</Pop>

<style>
  .solta {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 44px 20px;
    border: 1.5px dashed var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--bandeja);
    text-align: center;
    cursor: pointer;
    transition: border-color 160ms, background 160ms;
  }
  .solta:hover,
  .solta:focus-within,
  .sobre {
    border-color: var(--cor);
    background: var(--suave);
  }
  .solta + .miudo {
    margin-top: 12px;
  }
  h3 {
    display: flex;
    gap: 8px;
    margin: 18px 0 4px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
  }
  h3:first-child {
    margin-top: 0;
  }
  h3 span {
    color: var(--tinta-3);
    font-weight: 400;
  }
  li {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) 44px minmax(0, 1fr);
    align-items: center;
    gap: 10px;
    min-height: 56px;
    padding: 7px 0;
    animation: chega 320ms calc(var(--i) * 35ms) var(--curva) backwards;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  @keyframes chega {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .fora .banco,
  .fora .conta {
    opacity: 0.55;
  }
  b {
    display: block;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  small.certo {
    color: var(--feito);
  }
  /* O fio liga o banco à conta: cheio quando é certeza, tracejado quando é palpite. */
  .fio {
    position: relative;
    height: 0;
    border-top: 2px solid var(--feito);
    transform-origin: left;
    animation: liga 420ms calc(180ms + var(--i) * 35ms) var(--curva) backwards;
  }
  .fio.provavel,
  .fio.duvida,
  .fio.sem {
    border-top-style: dashed;
    border-color: var(--cor);
  }
  .fio.solto {
    border-color: var(--linha-forte);
  }
  .fio::after {
    content: '';
    position: absolute;
    top: -5px;
    right: -2px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: inherit;
    background: var(--feito);
  }
  .fio.provavel::after,
  .fio.duvida::after,
  .fio.sem::after {
    background: var(--cor);
  }
  .fio.solto::after {
    background: var(--linha-forte);
  }
  @keyframes liga {
    from {
      transform: scaleX(0);
    }
  }
  details {
    margin-top: 20px;
    color: var(--tinta-2);
  }
  summary {
    min-height: var(--alvo);
    align-content: center;
    cursor: pointer;
  }
  .antes li {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
    min-height: 38px;
    animation: none;
  }
  .soma {
    font-weight: 600;
  }
  .nada {
    padding: 30px 0;
    text-align: center;
  }
  @media (max-width: 560px) {
    li {
      grid-template-columns: 26px minmax(0, 1fr);
    }
    .fio {
      display: none;
    }
    .conta {
      grid-column: 2;
    }
  }
</style>
