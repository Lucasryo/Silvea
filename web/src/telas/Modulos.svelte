<script lang="ts">
  import { onMount } from 'svelte';
  import Chave from '../modulos/Chave.svelte';
  import PopModulo from '../modulos/PopModulo.svelte';
  import PopQuem from '../modulos/PopQuem.svelte';
  import { breve, dizQuem, escolhido, faltam, filtra, fixo, funciona, GRUPOS, param, resumo, type Filtro, type Uso } from '../modulos/regra';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { aoVivo } from '../nucleo/sessao.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista as junta, plural, primeiro } from '../nucleo/texto';
  import type { Modulo, PessoaEquipe } from '../nucleo/tipos';
  import Espia from '../pecas/Espia.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  let todos = $state.raw<Modulo[]>([]);
  let equipe = $state.raw<PessoaEquipe[] | null>(null);
  let erro = $state('');
  let grupo = $state('agenda');
  let filtro = $state<Filtro>('tudo');
  let busca = $state('');
  let indo = $state<string[]>([]);
  let estreou = false;
  type Aberto = { q: 'ver' | 'quem' | 'junto' | 'para'; id: string; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const eu = $derived(sessao.eu!.usuario.id);
  const alvo = $derived(pop && todos.find((m) => m.id === pop!.id));
  const vistos = $derived(filtra(todos, grupo, filtro, busca));
  const nome = (id: string): string => primeiro(equipe?.find((p) => p.id === id)?.nome ?? (id === eu ? sessao.eu!.usuario.nome : 'uma pessoa'));
  const emTeste = $derived(todos.find((m) => m.estado === 'teste' && m.versao > 0 && funciona(todos, m)));

  async function carrega(): Promise<void> {
    try {
      todos = (await le<{ itens: Modulo[] }>('/modulos')).itens;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void carrega();
    if (sessao.pode('GerenciarUsuarios')) le<{ itens: PessoaEquipe[] }>('/equipe').then((r) => (equipe = r.itens.filter((p) => p.ativo))).catch(() => {});
    const para = [aoVivo.ouve('modulos', () => void (indo.length || carrega())), aoVivo.ouve('recarregue', () => void carrega())];
    return () => para.forEach((f) => f());
  });

  const troca = (m: Modulo): void => void (todos = todos.map((x) => (x.id === m.id ? m : x)));
  /** Muda na hora e volta se o servidor recusar. */
  async function grava(m: Modulo, u: Uso): Promise<boolean> {
    if (indo.includes(m.id)) return false;
    indo = [...indo, m.id];
    troca({ ...m, ...u });
    try {
      troca(await pede<Modulo>('PUT', `/modulos/${m.id}`, { ...u, versao: m.versao }));
      return true;
    } catch (e) {
      troca(m);
      if (ehErro(e, 'versao_antiga')) {
        await carrega();
        avisos.ruim(`${m.nome} mudou em outro computador. Mostrei como está agora.`);
      } else avisos.ruim(recado(e));
      return false;
    } finally {
      indo = indo.filter((x) => x !== m.id);
    }
  }
  const uso = (m: Modulo, estado: Modulo['estado']): Uso => ({ estado, cargos: m.cargos, usuarios: m.usuarios, porcentagem: m.porcentagem });
  const agora = (id: string): Modulo => todos.find((m) => m.id === id)!;

  async function liga(m: Modulo): Promise<void> {
    // Quem já estava ligado e só esperava o outro mantém quem usa: basta ligar o que falta.
    const juntos = [...faltam(todos, m), ...(escolhido(m) ? [] : [m])];
    for (const x of juntos) if (!(await grava(agora(x.id), uso(x, 'ligado')))) return;
    const desfaz = async (): Promise<void> => {
      for (const x of [...juntos].reverse()) await grava(agora(x.id), uso(x, 'desligado'));
    };
    if (!estreou) {
      estreou = true;
      festa.mostra(`${m.nome} está ligado`, 'Desligar nunca apaga nada');
    }
    avisos.mostra(juntos.length > 1 ? `${junta(juntos.map((x) => x.nome))}: ligados` : `${m.nome}: ligado`, desfaz);
  }
  async function desliga(m: Modulo): Promise<void> {
    if (await grava(m, uso(m, 'desligado'))) avisos.mostra(`${m.nome}: desligado. Nada foi apagado`, () => void grava(agora(m.id), uso(m, m.estado)));
  }
  function vira(m: Modulo, de: Origem): void {
    if (escolhido(m)) {
      if (param(todos, m).length) pop = { q: 'para', id: m.id, de };
      else void desliga(m);
    } else if (faltam(todos, m).length) pop = { q: 'junto', id: m.id, de };
    else void liga(m);
  }
  async function guarda(m: Modulo, u: Uso): Promise<void> {
    if (await grava(m, u)) avisos.mostra(`${m.nome}: ${dizQuem(u, nome).replace(/^./, (c) => c.toLowerCase())}`, () => void grava(agora(m.id), uso(m, m.estado)));
  }
  const conta = (g: string): { n: number; t: number; v: Modulo[] } => {
    const v = todos.filter((m) => m.grupo === g);
    return { n: v.filter(escolhido).length, t: v.length, v };
  };
</script>

<div class="pagina">
  <header class="linha larga quebra">
    <div><h1>Ligue só o que a clínica usa</h1><p class="apoio">{todos.length ? resumo(todos) : 'Buscando os módulos'}</p></div>
    <label class="busca"><Icone nome="busca" /><input class="entrada" type="search" placeholder="Buscar: faltas, Pix, foto" aria-label="Buscar módulo" bind:value={busca} /></label>
  </header>
  {#if erro && !todos.length}<Vazio titulo="Não deu para buscar" texto={erro}><button class="bt tinta" onclick={carrega}>Tentar de novo</button></Vazio>{/if}
  {#if emTeste}
    {const m = $derived(emTeste)}
    <aside class="cartao linha quebra vivo sobe"><span class="cresce"><b>{m.nome} está em teste</b><small>{dizQuem(m, nome).replace('Em teste, ', 'Usando agora: ')}. Deu certo?</small></span><button class="bt" onclick={(e) => (pop = { q: 'quem', id: m.id, de: origemDe(e) })}>Mudar quem testa</button><button class="bt tinta" disabled={indo.includes(m.id)} onclick={() => guarda(m, { estado: 'ligado', cargos: [], usuarios: [], porcentagem: 100 })}>Liberar para todos</button></aside>
  {/if}
  {#if todos.length}
    <div class="meio">
      <nav aria-label="Grupos">
        {#each GRUPOS as g, i (g.v)}
          {const c = $derived(conta(g.v))}
          <Espia largura={250}>
            <button class={['grupo sobe', { aqui: !busca && filtro === 'tudo' && grupo === g.v }]} style:--i={i} aria-current={!busca && filtro === 'tudo' && grupo === g.v ? 'true' : undefined} onclick={() => { grupo = g.v; filtro = 'tudo'; busca = ''; }}><i><b style:transform="translateY({100 - (100 * c.n) / c.t}%)"></b></i><span><strong>{g.t}</strong><small>{c.n ? `${c.n} de ${c.t} ligados` : `${c.t} ${c.v.every(breve) ? 'em breve' : 'para ligar'}`}</small></span></button>
            {#snippet cartao()}<h3>{c.n ? 'Ligados aqui' : 'Nada ligado aqui'}</h3><ul class="ligados">{#each c.v.filter(escolhido) as m (m.id)}<li class={{ teste: m.estado === 'teste' }}>{m.nome}</li>{/each}</ul>{/snippet}
          </Espia>
        {/each}
      </nav>
      <section aria-live="polite">
        <div class="linha larga quebra topo"><h2>{busca || filtro !== 'tudo' ? plural(vistos.length, 'módulo', 'módulos') : GRUPOS.find((g) => g.v === grupo)?.t}</h2><div class="rola"><Segmento nome="Mostrar" opcoes={[{ v: 'tudo', t: 'Tudo' }, { v: 'ligados', t: 'Ligados' }, { v: 'teste', t: 'Em teste' }, { v: 'desligados', t: 'Desligados' }, { v: 'breve', t: 'Em breve' }]} valor={filtro} onmuda={(v) => (filtro = v)} /></div></div>
        {#key `${grupo}${filtro}`}
          <ul>
            {#each vistos as m, i (m.id)}
              {const on = $derived(escolhido(m))}
              <li class="sobe" style:--i={Math.min(i, 10)}>
                <button class="diz" onclick={(e) => (pop = { q: 'ver', id: m.id, de: origemDe(e) })}><b class={{ fraco: !on }}>{m.nome}</b><small>{m.texto}</small></button>
                {#if fixo(m)}<span class="etiqueta"><Icone nome="cadeado" t={14} />Sempre ligado</span>
                {:else if breve(m)}<span class="etiqueta">Em breve</span>
                {:else}
                  {#if on && !funciona(todos, m)}<button class="bt parado" onclick={(e) => (pop = { q: 'junto', id: m.id, de: origemDe(e) })}>Falta {faltam(todos, m)[0]!.nome}</button>
                  {:else if on}<button class={['bt quem', { teste: m.estado === 'teste' }]} aria-label="Quem usa {m.nome}: {dizQuem(m, nome)}" onclick={(e) => (pop = { q: 'quem', id: m.id, de: origemDe(e) })}>{dizQuem(m, nome)}<Icone nome="baixo" t={16} /></button>{/if}
                  <Chave nome={m.nome} {on} espera={indo.includes(m.id)} onmuda={(e) => vira(m, origemDe(e))} />
                {/if}
              </li>
            {:else}<li><Vazio titulo="Nada por aqui" texto={busca ? 'Nenhum módulo com essa palavra.' : 'Nenhum módulo neste filtro.'} /></li>{/each}
          </ul>
        {/key}
      </section>
    </div>
  {/if}
</div>

{#if pop && alvo}
  <!-- svelte-ignore state_referenced_locally -->
  {const de = pop.de}
  {const m = $derived(alvo)}
  {#if pop.q === 'ver'}
    {#key pop.id}<PopModulo {m} {todos} quem={dizQuem(m, nome)} {de} onfecha={() => (pop = null)} onvira={(d) => vira(agora(m.id), d)} onquem={(d) => (pop = { q: 'quem', id: m.id, de: d })} onabre={(x, d) => (pop = { q: 'ver', id: x.id, de: d })} />{/key}
  {:else if pop.q === 'quem'}<PopQuem {m} {equipe} {eu} {de} onfecha={() => (pop = null)} onguarda={(u) => guarda(m, u)} />
  {:else if pop.q === 'junto'}
    {const f = $derived(faltam(todos, m))}
    <Pop titulo="{m.nome} precisa de mais {f.length > 1 ? f.length : 'um'}" sub="Ligo na ordem certa. Dá para desfazer." {de} largura={420} onfecha={() => (pop = null)}>
      {#snippet children(fecha)}
        <div class="pilha">
          <ol class="cadeia">{#each [...f, m] as x, i (x.id)}<li class="sobe" style:--i={i}><b>{x.nome}</b><small>{x.id === m.id ? (escolhido(m) ? 'volta a funcionar' : 'o que você pediu') : 'vem junto'}</small></li>{/each}</ol>
          <button class="bt tinta todo" data-foco onclick={() => { const x = m; fecha(); void liga(x); }}>Ligar {escolhido(m) ? f.map((x) => x.nome).join(' e ') : f.length > 1 ? `os ${f.length + 1}` : 'os dois'}</button>
        </div>
      {/snippet}
    </Pop>
  {:else}
    {const v = $derived(param(todos, m))}
    <Pop titulo="Desligar {m.nome}?" sub="{v.length === 1 ? 'Este precisa dele e para junto' : `Estes ${v.length} precisam dele e param junto`}. Nada é apagado, tudo volta ao religar." {de} largura={420} onfecha={() => (pop = null)}>
      {#snippet children(fecha)}
        <div class="pilha">
          <ul class="cadeia solta">{#each v as x, i (x.id)}<li class="sobe" style:--i={i}><b>{x.nome}</b><small>para junto</small></li>{/each}</ul>
          <div class="linha"><button class="bt cresce" data-foco onclick={fecha}>Deixar ligado</button><button class="bt tinta cresce" onclick={() => { const x = m; fecha(); void desliga(x); }}>Desligar</button></div>
        </div>
      {/snippet}
    </Pop>
  {/if}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 22px;
    align-content: start;
  }
  h1 + p {
    margin-top: 8px;
    font-size: 16px;
  }
  .busca {
    position: relative;
    width: 320px;
    max-width: 100%;
  }
  .busca > :global(svg) {
    position: absolute;
    left: 14px;
    top: 14px;
    color: var(--tinta-2);
  }
  .busca input {
    padding-left: 44px;
  }
  .vivo {
    padding: 14px 16px 14px 20px;
    border-color: var(--ambar);
  }
  .meio {
    display: grid;
    grid-template-columns: 214px minmax(0, 1fr);
    gap: 44px;
    align-items: start;
  }
  nav {
    display: grid;
    gap: 2px;
  }
  nav :global(.dono) {
    display: block;
  }
  .grupo {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 52px;
    padding: 6px 12px;
    border-radius: 14px;
  }
  .grupo:hover {
    background: var(--nevoa);
  }
  .aqui,
  .aqui:hover {
    background: var(--suave);
    color: var(--link);
  }
  .grupo i {
    width: 8px;
    height: 28px;
    border-radius: 8px;
    background: var(--linha);
    overflow: hidden;
  }
  .grupo i b {
    display: block;
    height: 100%;
    border-radius: 8px;
    background: var(--cor);
    transition: transform 520ms var(--curva);
  }
  strong,
  b {
    font-weight: 600;
  }
  strong {
    display: block;
  }
  small {
    display: block;
    font-size: 13.5px;
    color: var(--tinta-2);
  }
  .ligados li {
    padding-top: 6px;
  }
  .ligados .teste::after {
    content: ' em teste';
    color: var(--atencao);
  }
  .topo {
    min-height: 48px;
    margin-bottom: 12px;
  }
  section > ul > li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 68px;
    border-top: 1px solid var(--linha);
  }
  .diz {
    flex: 1;
    min-width: 0;
    align-self: stretch;
    padding: 10px 0;
  }
  .diz b {
    display: block;
    font-size: 16px;
  }
  .diz:hover b {
    color: var(--link);
  }
  .fraco {
    color: var(--tinta-2);
  }
  .quem {
    border-color: var(--linha);
    color: var(--tinta-2);
    font-size: 14px;
  }
  .quem.teste,
  .parado {
    color: var(--atencao);
    font-size: 14px;
  }
  .cadeia {
    display: grid;
    gap: 14px;
  }
  .cadeia li {
    position: relative;
    padding: 12px 16px;
    border-radius: 14px;
    background: var(--suave);
  }
  .cadeia li + li::before {
    content: '';
    position: absolute;
    left: 28px;
    top: -14px;
    width: 8px;
    height: 14px;
    background: var(--cor);
  }
  .solta {
    gap: 8px;
  }
  .solta li {
    background: var(--nevoa);
  }
  .solta li + li::before {
    display: none;
  }
  @media (max-width: 1000px) {
    .meio {
      grid-template-columns: minmax(0, 1fr);
      gap: 18px;
    }
    nav {
      display: flex;
      overflow-x: auto;
      margin-inline: -16px;
      padding: 2px 16px;
    }
    .grupo {
      width: max-content;
      border: 1px solid var(--linha);
    }
  }
  @media (max-width: 560px) {
    .busca {
      width: 100%;
    }
    section > ul > li {
      flex-wrap: wrap;
      gap: 0 8px;
      padding: 6px 0;
    }
    .diz {
      flex: 1 1 calc(100% - 80px);
      padding: 6px 0;
    }
    .quem,
    .parado {
      order: 2;
    }
    .vivo .bt {
      flex: 1;
    }
  }
</style>
