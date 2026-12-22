<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import type { Convenio } from '../dinheiro/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Centavos, Procedimento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** A tabela de preços se edita onde está: toca, escreve, Enter. Grava uma linha por vez e dá para desfazer. */
  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  const f = new Fonte(async () => (await tudo<Procedimento>('/procedimentos')).itens);
  const c = new Fonte(async () => (await tudo<Convenio>('/convenios')).itens);
  const veConvenio = sessao.pode('VerFaturamento') || sessao.pode('VerFinanceiro') || sessao.pode('LancarAtendimento');
  onMount(() => {
    void f.busca();
    if (veConvenio) void c.busca();
    return vigia(['procedimento', 'convenio'], () => { if (!edita) { void f.busca(); if (veConvenio) void c.busca(); } });
  });
  let busca = $state('');
  let edita = $state<{ id: string; campo: 'nome' | 'preco'; texto: string } | null>(null);
  let indo = $state<string | null>(null);
  let novo = $state({ nome: '', preco: '', conv: '' });
  let erroNovo = $state('');
  const ordena = <T extends { nome: string }>(v: T[]): T[] => [...v].sort((a, b) => a.nome.localeCompare(b.nome, 'pt-BR'));
  const vistos = $derived(ordena(f.dado ?? []).filter((p) => semAcento(p.nome).includes(semAcento(busca.trim()))));
  const vivos = $derived((f.dado ?? []).filter((p) => p.ativo !== false).length);

  async function grava(p: Procedimento, muda: { nome?: string; preco?: Centavos; ativo?: boolean }, diz: string, desfaz = true): Promise<void> {
    indo = p.id;
    const antes = { nome: p.nome, preco: p.preco, ativo: p.ativo !== false };
    const troca = (x: Procedimento): void => void (f.dado = (f.dado ?? []).map((y) => (y.id === x.id ? x : y)));
    troca({ ...p, ...muda });
    try {
      const r = await pede<Procedimento>('PUT', `/procedimentos/${p.id}`, { ...antes, ...muda, versao: p.versao });
      troca(r);
      avisos.mostra(diz, desfaz ? () => void grava(f.dado!.find((x) => x.id === p.id)!, antes, `${antes.nome}: voltou como era`, false) : undefined);
    } catch (e) {
      troca(p);
      if (ehErro(e, 'versao_antiga')) {
        await f.busca();
        avisos.ruim(`${p.nome} mudou em outro computador. Mostrei como está agora.`);
      } else avisos.ruim(recado(e));
    } finally {
      indo = null;
    }
  }
  function fim(p: Procedimento, vale: boolean): void {
    const e = edita;
    if (!e || e.id !== p.id) return;
    if (!vale) return void (edita = null);
    if (e.campo === 'preco') {
      const v = leReais(e.texto);
      if (v === null) return avisos.ruim('Escreva só o valor, como 400 ou 80,50.');
      edita = null;
      if (v !== p.preco) void grava(p, { preco: v }, `${p.nome}: de ${reais(p.preco)} para ${reais(v)}`);
    } else {
      const n = e.texto.trim();
      edita = null;
      if (n.length > 1 && n !== p.nome) void grava(p, { nome: n }, `Agora se chama ${n}`);
    }
  }
  const tecla = (e: KeyboardEvent, p: Procedimento): void => {
    if (e.key === 'Enter' || e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); fim(p, e.key === 'Enter'); }
  };
  const foca = (n: HTMLInputElement): void => { n.focus(); n.select(); };
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const preco = leReais(novo.preco);
    if (novo.nome.trim().length < 2 || preco === null) return void (erroNovo = 'Escreva o nome e o preço.');
    erroNovo = '';
    try {
      const r = await pede<Procedimento>('PUT', `/procedimentos/${uuid7()}`, { versao: 0, nome: novo.nome.trim(), preco });
      f.dado = [...(f.dado ?? []), r];
      novo = { ...novo, nome: '', preco: '' };
      avisos.mostra(`${r.nome} entrou na tabela, ${reais(r.preco)}`);
    } catch (x) {
      erroNovo = recado(x);
    }
  }
  async function convenio(x: Convenio | null, muda: Partial<Convenio>): Promise<void> {
    try {
      const r = await pede<Convenio>('PUT', `/convenios/${x?.id ?? uuid7()}`, { versao: x?.versao ?? 0, nome: x?.nome ?? novo.conv.trim(), ativo: x?.ativo ?? true, ...muda });
      c.dado = x ? (c.dado ?? []).map((y) => (y.id === r.id ? r : y)) : [...(c.dado ?? []), r];
      if (!x) novo.conv = '';
      avisos.mostra(x ? `${r.nome}: ${r.ativo ? 'de volta à lista' : 'guardado, o histórico continua'}` : `${r.nome} entrou na lista`);
    } catch (e) {
      avisos.ruim(recado(e));
      void c.busca();
    }
  }
</script>

{#if f.dado}
  <div class="tela">
    <section>
      <div class="linha larga topo">
        <div class="cresce"><h2>{plural(vivos, 'procedimento na tabela', 'procedimentos na tabela')}</h2><p class="apoio">{pode ? 'Toque no nome ou no preço para mudar. Orçamento já montado não muda.' : 'Quem cuida do faturamento muda os preços.'}</p></div>
        <Acha nome="Procurar procedimento" dica="Procurar na tabela" bind:valor={busca} />
      </div>
      <ul class="lista">
        {#each vistos as p, i (p.id)}
          {const guardado = $derived(p.ativo === false)}
          <li class={['sobe', { guardado, indo: indo === p.id }]} style:--i={Math.min(i, 12)}>
            {#if edita?.id === p.id && edita.campo === 'nome'}<input class="entrada cresce" maxlength="120" aria-label="Nome de {p.nome}" bind:value={edita.texto} onkeydown={(e) => tecla(e, p)} onblur={() => fim(p, true)} {@attach foca} />
            {:else if pode && !guardado}<button class="cresce nome" aria-label="Mudar o nome de {p.nome}" onclick={() => (edita = { id: p.id, campo: 'nome', texto: p.nome })}>{p.nome}</button>
            {:else}<span class="cresce nome">{p.nome}{#if guardado}<small>fora da tabela</small>{/if}</span>{/if}
            {#if edita?.id === p.id && edita.campo === 'preco'}<input class="entrada preco" inputmode="decimal" aria-label="Preço de {p.nome}" bind:value={edita.texto} onkeydown={(e) => tecla(e, p)} onblur={() => fim(p, true)} {@attach foca} />
            {:else if pode && !guardado}<button class="preco" aria-label="Mudar o preço de {p.nome}, hoje {reais(p.preco)}" onclick={() => (edita = { id: p.id, campo: 'preco', texto: noCampo(p.preco) })}>{reais(p.preco)}</button>
            {:else}<span class="preco">{reais(p.preco)}</span>{/if}
            {#if pode}<button class="bt solto so" disabled={indo === p.id} aria-label={guardado ? `Voltar ${p.nome} para a tabela` : `Tirar ${p.nome} da tabela`} onclick={() => grava(p, { ativo: guardado }, guardado ? `${p.nome}: de volta à tabela` : `${p.nome}: fora da tabela. O histórico continua`)}><Icone nome={guardado ? 'volta' : 'x'} t={16} /></button>{/if}
          </li>
        {:else}<li class="apoio">Nada com esse nome.</li>{/each}
        {#if pode && !busca}
          <li><form class="novo" onsubmit={cria}><input class="entrada" maxlength="120" placeholder="Novo procedimento" aria-label="Nome do novo procedimento" bind:value={novo.nome} /><input class="entrada" inputmode="decimal" placeholder="Preço" aria-label="Preço do novo procedimento" bind:value={novo.preco} /><button class="bt">Incluir</button></form></li>
        {/if}
      </ul>
      {#if erroNovo}<p class="erro" role="alert">{erroNovo}</p>{/if}
    </section>
    {#if veConvenio}
      <section>
        <div class="topo"><h2>Convênios</h2><p class="apoio">Aparecem nas guias, no caixa e nas regras de repasse.</p></div>
        <ul class="lista">
          {#each ordena(c.dado ?? []) as x, i (x.id)}<li class={['sobe', { guardado: !x.ativo }]} style:--i={i}><span class="cresce nome">{x.nome}{#if !x.ativo}<small>guardado</small>{/if}</span>{#if pode}<button class="bt solto so" aria-label={x.ativo ? `Guardar ${x.nome}` : `Voltar ${x.nome}`} onclick={() => convenio(x, { ativo: !x.ativo })}><Icone nome={x.ativo ? 'x' : 'volta'} t={16} /></button>{/if}</li>
          {:else}<li class="apoio">{c.erro || 'Nenhum convênio ainda.'}</li>{/each}
          {#if pode}<li><form class="novo" onsubmit={(e) => { e.preventDefault(); if (novo.conv.trim().length > 1) void convenio(null, {}); }}><input class="entrada" maxlength="120" placeholder="Novo convênio" aria-label="Nome do novo convênio" bind:value={novo.conv} /><button class="bt">Incluir</button></form></li>{/if}
        </ul>
      </section>
    {/if}
  </div>
{:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
{:else}<Osso n={8} />{/if}

<style>
  .tela {
    display: grid;
    grid-template-columns: minmax(0, 1.7fr) minmax(0, 1fr);
    gap: 24px;
    align-items: start;
  }
  .topo {
    min-height: 50px;
    margin-bottom: 12px;
  }
  h2 {
    font-size: 14px;
  }
  .lista {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .lista .so {
    color: var(--tinta-3);
  }
  .lista .so:hover {
    color: var(--tinta);
  }
  .lista .entrada {
    min-height: var(--alvo);
  }
  .lista li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 48px;
    padding: 4px 8px 4px 10px;
    transition: opacity 180ms;
  }
  .lista li + li {
    border-top: 1px solid var(--linha);
  }
  .nome,
  .preco {
    min-height: var(--alvo);
    padding: 0 10px;
    border-radius: var(--r-p);
  }
  span.nome,
  span.preco {
    display: grid;
    align-content: center;
  }
  .preco {
    width: 128px;
    flex: none;
    text-align: right;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  button.nome:hover,
  button.preco:hover {
    background: var(--suave);
    color: var(--link);
  }
  .guardado > span {
    color: var(--tinta-3);
  }
  .indo {
    opacity: 0.6;
  }
  small {
    font-size: 12.5px;
    font-weight: 400;
  }
  .novo {
    display: flex;
    gap: 8px;
    width: 100%;
    padding: 6px 0;
  }
  .novo input + input {
    width: 110px;
    flex: none;
  }
  .erro {
    margin-top: 10px;
  }
  @media (max-width: 1000px) {
    .tela {
      grid-template-columns: minmax(0, 1fr);
      gap: 28px;
    }
  }
  @media (max-width: 480px) {
    .topo {
      flex-wrap: wrap;
    }
    .preco {
      width: 104px;
    }
    .novo {
      flex-wrap: wrap;
    }
    .novo input + input {
      flex: 1;
    }
  }
</style>
