<script lang="ts">
  import { casa, ordemDe } from '../areas/areas.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import Chave from '../modulos/Chave.svelte';
  import PopModulo from '../modulos/PopModulo.svelte';
  import PopQuem from '../modulos/PopQuem.svelte';
  import { barrado, breve, dizQuem, escolhido, faltam, filtra, fixo, funciona, GRUPOS, NO_AR, param, type Uso } from '../modulos/regra';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { aoVivo } from '../nucleo/sessao.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista as junta, primeiro } from '../nucleo/texto';
  import type { Modulo, PessoaEquipe } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  let todos = $state.raw<Modulo[]>([]);
  let pediu = $state.raw<string[]>([]);
  let motivos = $state.raw<Record<string, string>>({});
  let equipe = $state.raw<PessoaEquipe[] | null>(null);
  let erro = $state('');
  let filtro = $state<'tudo' | 'ligados' | 'teste'>('tudo');
  let busca = $state('');
  let indo = $state<string[]>([]);
  let estreou = false;
  type Aberto = { q: 'ver' | 'quem' | 'junto' | 'para'; id: string; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const eu = $derived(sessao.eu!.usuario.id);
  const alvo = $derived(pop && todos.find((m) => m.id === pop!.id));
  // Só o que funciona hoje. O que ainda está sendo feito não aparece: ninguém compra promessa.
  const mostra = $derived(todos.filter((m) => !breve(m) && NO_AR.has(m.id) && m.fora !== 'ainda_nao'));
  const vistos = $derived(filtra(mostra, '', filtro === 'tudo' ? 'usar' : filtro, busca));
  const grupos = $derived(GRUPOS.map((g) => { const m = vistos.filter((x) => x.grupo === g.v); return { ...g, m, on: m.filter((x) => escolhido(x) && !barrado(x)).length }; }).filter((g) => g.m.length));
  const nome = (id: string): string => primeiro(equipe?.find((p) => p.id === id)?.nome ?? (id === eu ? sessao.eu!.usuario.nome : 'uma pessoa'));
  const emTeste = $derived(mostra.find((m) => m.estado === 'teste' && m.versao > 0 && !barrado(m) && funciona(todos, m)));

  async function carrega(): Promise<void> {
    try {
      const r = await le<{ itens: Modulo[]; pedidos: string[]; motivos: Record<string, string> }>('/modulos');
      todos = r.itens;
      pediu = r.pedidos;
      motivos = r.motivos;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  let area = $state.raw<Origem | null>(null);
  const areas = $derived(casa.v ? ordemDe(casa.v).map((x) => casa.v!.itens.find((a) => a.id === x)?.nome ?? '') : []);
  onMount(() => {
    void carrega();
    casa.busca().catch(() => {});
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
  async function quer(m: Modulo): Promise<void> {
    pediu = [...pediu, m.id];
    try {
      await pede('POST', `/modulos/${m.id}/pedir`);
      avisos.mostra(`Pedido enviado. A Silvea responde sobre ${m.nome}.`);
    } catch (e) {
      pediu = pediu.filter((x) => x !== m.id);
      avisos.ruim(recado(e));
    }
  }
  async function guarda(m: Modulo, u: Uso): Promise<void> {
    if (await grava(m, u)) avisos.mostra(`${m.nome}: ${dizQuem(u, nome).replace(/^./, (c) => c.toLowerCase())}`, () => void grava(agora(m.id), uso(m, m.estado)));
  }
</script>

<Faixa>
  <Abas nome="Mostrar" opcoes={[{ v: 'tudo', t: 'Todos' }, { v: 'ligados', t: 'Ligados', n: todos.length ? mostra.filter((m) => escolhido(m) && !barrado(m)).length : undefined }, { v: 'teste', t: 'Em teste', n: todos.length ? mostra.filter((m) => escolhido(m) && m.estado === 'teste').length : undefined }]} valor={filtro} onmuda={(v) => (filtro = v)} naFaixa />
  <span class="cresce"></span>
  <Acha bind:valor={busca} nome="Procurar módulo" dica="Faltas, Pix, foto" />
</Faixa>
<div class="pagina">
  {#if erro && !todos.length}<Vazio titulo="Não deu para buscar" texto={erro}><button class="bt" onclick={carrega}>Tentar de novo</button></Vazio>
  {:else if !todos.length}<Osso n={10} />
  {:else}
    {#if casa.v}<div class="area linha quebra"><span class="cresce"><b>{areas.length ? junta(areas) : 'Diga o que a clínica faz'}</b><small>{areas.length ? `A tela diz ${pal.um}, e o atendimento traz as ferramentas da área.` : 'A palavra da tela e as ferramentas do atendimento mudam com a área.'}</small></span><button class="bt" onclick={(e) => (area = origemDe(e))}>{areas.length ? 'Mudar a área' : 'Escolher a área'}</button></div>{/if}
    {#if emTeste}
      {const m = $derived(emTeste)}
      <aside class="linha quebra teste"><span class="cresce"><b>{m.nome} está em teste.</b> {dizQuem(m, nome).replace('Em teste, ', 'Usando agora: ')}. Deu certo?</span><button class="bt" onclick={(e) => (pop = { q: 'quem', id: m.id, de: origemDe(e) })}>Mudar quem testa</button><button class="bt" disabled={indo.includes(m.id)} onclick={() => guarda(m, { estado: 'ligado', cargos: [], usuarios: [], porcentagem: 100 })}>Liberar para todos</button></aside>
    {/if}
    {#if vistos.length}
      <Tabela nome="Módulos" vez={filtro}>
        {#snippet alto()}<th>Módulo</th><th>Quem usa</th><th class="acao">Ligado</th>{/snippet}
        {#snippet linhas()}
          {#each grupos as g (g.v)}
            <tr class="dia"><td class="inteira" colspan="3">{g.t}<span>{g.on ? `${g.on} de ${g.m.length} ${g.on === 1 ? 'ligado' : 'ligados'}` : ''}</span></td></tr>
            {#each g.m as m (m.id)}
              {const on = $derived(escolhido(m) && !barrado(m))}
              <tr data-id={m.id} class="toca" onclick={naLinha((e) => (pop = { q: 'ver', id: m.id, de: origemDe(e) }))}>
                <td class="um"><Quem nome={m.nome} sub={m.fora === 'parado' ? (motivos[m.id] ?? m.texto) : m.texto} fraco={!on} onabre={(e) => (pop = { q: 'ver', id: m.id, de: origemDe(e) })} /></td>
                <td class="inteira quem">
                  {#if m.fora === 'parado'}<span class="etiqueta atencao">Parado pela Silvea</span>
                  {:else if m.fora === 'plano'}<span class="apoio">{pediu.includes(m.id) ? 'Pedido enviado' : 'Fora do plano de vocês'}</span>
                  {:else if on && !fixo(m) && !funciona(todos, m)}<button class="bt parado" onclick={(e) => (pop = { q: 'junto', id: m.id, de: origemDe(e) })}>Falta {faltam(todos, m)[0]!.nome}</button>
                  {:else if on && !fixo(m)}<button class={['bt solto', { teste: m.estado === 'teste' }]} aria-label="Quem usa {m.nome}: {dizQuem(m, nome)}" onclick={(e) => (pop = { q: 'quem', id: m.id, de: origemDe(e) })}>{dizQuem(m, nome)}<Icone nome="baixo" /></button>
                  {:else if fixo(m)}<span class="apoio">Todos</span>{/if}
                </td>
                <td class="acao dois">{#if m.fora === 'plano'}{#if !pediu.includes(m.id)}<button class="bt" aria-label="Quero usar {m.nome}" onclick={() => quer(m)}>Quero usar</button>{/if}{:else if m.fora === 'parado'}<span class="so-leitor">Volta sozinho</span>{:else if fixo(m)}<span class="etiqueta">Sempre ligado</span>{:else}<Chave nome={m.nome} {on} espera={indo.includes(m.id)} onmuda={(e) => vira(m, origemDe(e))} />{/if}</td>
              </tr>
            {/each}
          {/each}
        {/snippet}
      </Tabela>
      <p class="miudo pe">Desligar esconde da equipe e nunca apaga o que foi feito.</p>
    {:else}<Vazio titulo={busca.trim() ? `Nada com "${busca.trim()}"` : 'Nenhum módulo em teste'} texto={busca.trim() ? 'Tente outra palavra, como falta, estoque ou receita.' : 'Para testar, toque em quem usa um módulo e escolha as pessoas.'} />{/if}
  {/if}
</div>

{#if area}<Pop titulo="O que a clínica faz" sub="Veja o que muda antes de confirmar." de={area} tipo="gaveta" largura={760} onfecha={() => (area = null)}>{#snippet children(fecha)}{#await import('../areas/Escolha.svelte') then { default: Escolha }}<Escolha onpronto={() => { fecha(); void carrega(); }} />{/await}{/snippet}</Pop>{/if}
{#if pop && alvo}
  <!-- svelte-ignore state_referenced_locally -->
  {const de = pop.de}
  {const m = $derived(alvo)}
  {#if pop.q === 'ver'}
    {#key pop.id}<PopModulo {m} {todos} motivo={motivos[m.id] ?? ''} pedido={pediu.includes(m.id)} onquer={() => quer(m)} quem={dizQuem(m, nome)} {de} onfecha={() => (pop = null)} onvira={(d) => vira(agora(m.id), d)} onquem={(d) => (pop = { q: 'quem', id: m.id, de: d })} onabre={(x, d) => (pop = { q: 'ver', id: x.id, de: d })} />{/key}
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
          <ul class="cadeia">{#each v as x, i (x.id)}<li class="sobe" style:--i={i}><b>{x.nome}</b><small>para junto</small></li>{/each}</ul>
          <div class="linha"><button class="bt cresce" data-foco onclick={fecha}>Deixar ligado</button><button class="bt tinta cresce" onclick={() => { const x = m; fecha(); void desliga(x); }}>Desligar</button></div>
        </div>
      {/snippet}
    </Pop>
  {/if}
{/if}

<style>
  .area {
    margin-bottom: 16px;
    padding: 10px 10px 10px 16px;
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  .area b,
  .area small {
    display: block;
  }
  .area b {
    font-weight: 600;
  }
  .area small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .teste.linha {
    margin-bottom: 14px;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  b {
    font-weight: 600;
  }
  button.teste,
  .parado {
    color: var(--atencao);
  }
  .quem .solto {
    margin-left: -13px;
  }
  .acao :global(button) {
    margin-left: auto;
  }
  .pe {
    margin-top: 12px;
  }
  .cadeia {
    padding: 0;
    list-style: none;
  }
  .cadeia li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 2px;
    border-bottom: 1px solid var(--linha);
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 760px) {
    .quem:not(:has(button, .etiqueta)) {
      display: none !important;
    }
  }
</style>
