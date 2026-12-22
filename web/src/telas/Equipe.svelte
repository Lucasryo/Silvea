<script lang="ts">
  import { onMount } from 'svelte';
  import { alertas, DIZ_CARGO, efetivas, estado, GRUPOS, igual, noCargo, PERMS, vira, type Acesso } from '../acesso/permissoes';
  import PopPessoa from '../acesso/PopPessoa.svelte';
  import DoProfissional from '../cadastro/DoProfissional.svelte';
  import Topo from '../config/Topo.svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import Chave from '../modulos/Chave.svelte';
  import { CARGOS } from '../modulos/regra';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { TELAS } from '../nucleo/telas';
  import { primeiro, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Desfazer from '../pecas/Desfazer.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  /** O cargo é o ponto de partida. O que foge dele aparece marcado, e nada muda antes de guardar. */
  let v = $state.raw<PessoaDaEquipe[] | null>(null);
  let erro = $state('');
  let id = $state<Id | null>(rota.pedacos[1] ?? null);
  let novo = $state.raw<Acesso | null>(null);
  let busca = $state('');
  let indo = $state(false);
  let pop = $state.raw<{ q: 'nova' | 'cargo' | 've' | 'nome' | 'sai' | 'fator' | 'papel'; de: Origem; atende?: Id } | null>(null);
  let nome = $state('');
  const eu = $derived(sessao.eu!.usuario.id);
  async function carrega(): Promise<void> {
    try {
      v = (await le<{ itens: PessoaDaEquipe[] }>('/equipe')).itens;
      erro = '';
      if (!id && innerWidth > 900) id = (v.find((p) => p.ativo && p.id !== eu) ?? v[0])?.id ?? null;
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void carrega());
  const p = $derived(v?.find((x) => x.id === id) ?? null);
  const antes = $derived<Acesso | null>(p && { cargo: p.cargo, mais: p.mais, menos: p.menos });
  const a = $derived(novo ?? antes);
  const mudou = $derived(Boolean(novo && antes && !igual(novo, antes)));
  const minha = $derived(p?.id === eu);
  const travada = $derived(minha || !p?.ativo || (sessao.eu!.usuario.cargo !== 'Gerencia' && Boolean(p && (p.cargo === 'Gerencia' || p.permissoes.includes('GerenciarUsuarios')))));
  const nomeCargo = (c: string): string => CARGOS.find((x) => x.v === c)?.t ?? c;
  function escolhe(x: Id): void {
    if (mudou) return void avisos.ruim(`Guarde ou desista do que mudou em ${primeiro(p!.nome)} antes.`);
    novo = null;
    id = x;
  }
  const muda = (x: string): void => void (novo = vira(a!, x));
  const troca = (n: PessoaDaEquipe): void => void (v = v!.map((x) => (x.id === n.id ? n : x)));
  async function manda(alvo: PessoaDaEquipe, corpo: object): Promise<PessoaDaEquipe | null> {
    indo = true;
    try {
      const n = await pede<PessoaDaEquipe>('PATCH', `/equipe/${alvo.id}`, { versao: alvo.versao, ...corpo });
      troca(n);
      return n;
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await carrega();
      return null;
    } finally {
      indo = false;
    }
  }
  async function guarda(): Promise<void> {
    const de = p!, era = antes!;
    const n = await manda(de, novo!);
    if (!n) return;
    novo = null;
    avisos.mostra(`Acesso de ${primeiro(de.nome)} mudado. A pessoa entra de novo já com ele.`, () => void manda(n, era));
  }
  /** Quem atende tem uma ficha à parte, com conselho e RQE. É ela que sai no papel. */
  async function papel(quem: Id, de: Origem): Promise<void> {
    try {
      const l = (await le<{ itens: { id: Id; ativo: boolean; usuario: { id: Id } | null }[] }>('/profissionais')).itens;
      const x = l.find((y) => y.usuario?.id === quem);
      if (x) pop = { q: 'papel', de, atende: x.id };
      else avisos.ruim('Esta pessoa ainda não atende na agenda.');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  async function liga(ativo: boolean, fecha?: () => void): Promise<void> {
    const n = await manda(p!, { ativo });
    fecha?.();
    if (n) avisos.mostra(ativo ? `${primeiro(n.nome)} pode entrar de novo.` : `${primeiro(n.nome)} não entra mais. O que fez continua no histórico.`, () => void manda(n, { ativo: !ativo }));
  }
  const grupos = $derived(GRUPOS.map((g) => ({ ...g, v: PERMS.filter((x) => x.g === g.v && semAcento(`${g.t} ${x.nome} ${x.diz}`).includes(semAcento(busca))) })).filter((g) => g.v.length));
  /** As telas que a pessoa abriria com o acesso que está na tela agora. */
  const telas = $derived(a ? sessao.como(efetivas(a), () => TELAS.filter((t) => t.dentro !== '' && t.pode())) : []);
</script>

<div class="pagina">
  <Topo titulo="Quem pode o quê" sub="O cargo é o ponto de partida. O que foge dele fica marcado."><button class="bt tinta" onclick={(e) => (pop = { q: 'nova', de: origemDe(e) })}><Icone nome="mais" t={18} />Pessoa nova</button></Topo>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>{/if}
  {#if v}
    <div class={['duas', { dentro: p }]}>
      <ul class="gente">{#each [...v].sort((x, y) => Number(y.ativo) - Number(x.ativo) || x.nome.localeCompare(y.nome, 'pt-BR')) as x, i (x.id)}
        <li class="sobe" style:--i={i}><button class={{ vez: x.id === id, fora: !x.ativo }} aria-current={x.id === id ? 'true' : undefined} onclick={() => escolhe(x.id)}><Rosto nome={x.nome} t={42} /><span class="cresce"><b class="corta">{x.nome}</b><small>{x.ativo ? nomeCargo(x.cargo) : 'não entra mais'}{x.id === eu ? ', você' : ''}</small></span>{#if x.mais.length}<i class="mais">+{x.mais.length}</i>{/if}{#if x.menos.length}<i class="menos">-{x.menos.length}</i>{/if}</button></li>{/each}</ul>
      {#if p && a}
        <section class="quem" aria-label={p.nome}>
          <button class="bt solto voltar" onclick={() => { novo = null; id = null; }}><Icone nome="esq" t={18} />Toda a equipe</button>
          <header>
            <div class="cresce"><h2>{p.nome}{#if !travada}<button class="bt solto so" aria-label="Mudar o nome" onclick={(e) => { nome = p!.nome; pop = { q: 'nome', de: origemDe(e) }; }}><Icone nome="lapis" t={17} /></button>{/if}</h2>
              <p class="apoio">{p.email}{p.tem_pin ? '' : '. Ainda sem PIN'}{p.fator ? '. Entra com a segunda chave' : ''}</p></div>
            <button class="bt" disabled={travada} onclick={(e) => (pop = { q: 'cargo', de: origemDe(e) })}><span class="apoio">Cargo</span>{nomeCargo(a.cargo)}<Icone nome="baixo" t={16} /></button>
            <button class="bt" onclick={(e) => (pop = { q: 've', de: origemDe(e) })}><Icone nome="olho" t={18} />O que {primeiro(p.nome)} vê</button>
            {#if p.ativo && (p.cargo === 'Profissional' || p.cargo === 'Enfermagem')}<button class="bt" onclick={(e) => void papel(p!.id, origemDe(e))}><Icone nome="documento" t={18} />Carimbo</button>{/if}
          </header>
          {#if minha}<p class="nota">Este é o seu acesso. Para mudar, peça a outra pessoa da gerência.</p>
          {:else if !p.ativo}<p class="nota linha larga"><span>{primeiro(p.nome)} não entra mais. Nada do que fez se perdeu.</span><button class="bt" disabled={indo} onclick={() => liga(true)}>Deixar entrar de novo</button></p>
          {:else if travada}<p class="nota">Só a gerência mexe em quem é da gerência ou dá acessos.</p>{/if}
          {#each alertas(a) as w (w.id)}<p class="alerta surge"><Icone nome="alerta" /><span class="cresce"><b>{w.titulo}</b>{w.texto}</span>{#if !travada}<button class="bt link" onclick={() => muda(w.tira)}>Tirar</button>{/if}</p>{/each}
          <label class="acha"><Icone nome="busca" t={18} /><input type="search" placeholder="Achar uma permissão" aria-label="Achar uma permissão" bind:value={busca} /></label>
          <div class="grupos">
            {#each grupos as g, i (g.v)}
              <section class="sobe" style:--i={i}>
                <h3>{g.t}<span class="bolas" aria-hidden="true">{#each g.v as x (x.id)}<i class={estado(a, x.id)}></i>{/each}</span></h3>
                <ul>{#each g.v as x (x.id)}{const e = $derived(estado(a, x.id))}
                  <li class={e}><Chave nome={x.nome} on={e === 'cargo' || e === 'mais'} onmuda={() => { if (travada) avisos.ruim(minha ? 'Ninguém muda o próprio acesso.' : 'Este acesso não muda por aqui.'); else muda(x.id); }} /><span class="cresce"><b>{x.nome}</b><small>{x.diz}</small></span>{#if e === 'mais'}<em class="etiqueta atencao">a mais</em>{:else if e === 'menos'}<em class="etiqueta">a menos</em>{/if}</li>{/each}</ul>
              </section>
            {/each}
          </div>
          {#if !travada && p.fator}<button class="bt solto sai" onclick={(e) => (pop = { q: 'fator', de: origemDe(e) })}><Icone nome="celular" t={18} />{primeiro(p.nome)} perdeu o celular</button>{/if}
          {#if !travada}<button class="bt solto sai" onclick={(e) => (pop = { q: 'sai', de: origemDe(e) })}><Icone nome="sair" t={18} />{primeiro(p.nome)} saiu da clínica</button>{/if}
          {#if mudou}<div class="barra surge" role="status"><span class="cresce"><b>{a.mais.length} a mais e {a.menos.length} a menos que {nomeCargo(a.cargo)}</b><small>{primeiro(p.nome)} sai dos aparelhos e entra de novo com o acesso novo.</small></span><button class="bt claro" onclick={() => (novo = null)}>Desistir</button><button class="bt branco" disabled={indo} onclick={guarda}>Guardar</button></div>{/if}
        </section>
      {/if}
    </div>
  {/if}
</div>

{#if pop?.q === 'nova'}<PopPessoa de={pop.de} onfecha={() => (pop = null)} onpronto={(n) => { v = [...v!, n]; novo = null; id = n.id; }} />
{:else if pop?.q === 'cargo' && a}
  <Pop titulo="Cargo de {primeiro(p!.nome)}" de={pop.de} largura={380} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="cargos">{#each CARGOS.filter((c) => c.v !== 'Gerencia' || sessao.eu!.usuario.cargo === 'Gerencia') as c (c.v)}<button class={{ vez: a!.cargo === c.v }} aria-pressed={a!.cargo === c.v} onclick={() => { novo = noCargo(a!, c.v); fecha(); }}><b>{c.t}</b><small>{DIZ_CARGO[c.v]}</small></button>{/each}</div>{/snippet}</Pop>
{:else if pop?.q === 've' && p}
  <Pop titulo="O menu de {primeiro(p.nome)}" sub={mudou ? 'Já com o que você mudou, antes de guardar.' : 'O que aparece quando a pessoa entra.'} de={pop.de} largura={320} onfecha={() => (pop = null)}>
    {#snippet children()}<ul class="menu">{#each telas as t, i (t.raiz)}<li class={['sobe', { filha: t.dentro }]} style:--i={i}><Icone nome={t.icone} />{t.nome}</li>{:else}<li class="apoio">Nenhuma tela. Ligue ao menos Ver a agenda.</li>{/each}</ul>{/snippet}
  </Pop>
{:else if pop?.q === 'nome' && p}
  <Pop titulo="Nome" de={pop.de} largura={360} onfecha={() => (pop = null)}>{#snippet children(fecha)}<form class="pilha" onsubmit={async (e) => { e.preventDefault(); if (await manda(p!, { nome: nome.trim() })) fecha(); }}><input class="entrada" aria-label="Nome" maxlength="120" data-foco bind:value={nome} /><button class="bt tinta todo" disabled={indo || nome.trim().length < 2}>Guardar</button></form>{/snippet}</Pop>
{:else if pop?.atende && p}
  <Pop titulo="{primeiro(p.nome)} no papel" sub="Toque em qualquer parte do carimbo para mudar." de={pop.de} largura={390} onfecha={() => (pop = null)}>{#snippet children()}<DoProfissional id={pop!.atende!} />{/snippet}</Pop>
{:else if pop?.q === 'fator' && p}
  <Desfazer titulo="Tirar a segunda chave de {primeiro(p.nome)}?" sub="Confirme com a pessoa, por voz ou ao vivo. Pedido por mensagem pode ser golpe." volta={['A entrada volta a ser só com a senha.']} junto={['Os aparelhos onde a pessoa está dentro fecham agora.', 'Os códigos de reserva param de valer.']} pede="pin" acao="Tirar a segunda chave" de={pop.de} onfecha={() => (pop = null)} onfaz={async (o) => { const alvo = p!; await pede('POST', `/equipe/${alvo.id}/fator/zerar`, o); await carrega(); avisos.mostra(`${primeiro(alvo.nome)} entra só com a senha e pode ligar outro celular.`); }} />
{:else if pop?.q === 'sai' && p}
  <Pop titulo="{primeiro(p.nome)} saiu da clínica?" de={pop.de} largura={380} onfecha={() => (pop = null)}>{#snippet children(fecha)}<ul class="efeito"><li>Os aparelhos dessa pessoa fecham na hora.</li><li>O que ela escreveu e assinou continua com o nome dela.</li><li>Dá para deixar entrar de novo quando quiser.</li></ul><button class="bt critico todo" data-foco disabled={indo} onclick={() => liga(false, fecha)}>Encerrar o acesso</button>{/snippet}</Pop>{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: 270px minmax(0, 1fr);
    gap: 36px;
    align-items: start;
  }
  .gente {
    position: sticky;
    top: 20px;
    margin: 0 -10px;
  }
  .gente button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 50px;
    padding: 8px 10px;
    border-radius: var(--r);
    text-align: left;
  }
  .gente button:hover {
    background: var(--nevoa);
  }
  .gente button.vez {
    background: var(--suave);
  }
  .gente .cresce {
    min-width: 0;
  }
  .fora b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  .gente i {
    padding: 2px 7px;
    border-radius: 999px;
    font-size: 11.5px;
    font-style: normal;
    font-weight: 600;
  }
  .gente i.mais {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .gente i.menos {
    border: 1px dashed var(--tinta-3);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .quem {
    display: grid;
    gap: 14px;
    min-width: 0;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  h2 {
    display: flex;
    align-items: center;
    font-size: 19px;
  }
  .nota,
  .alerta {
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .alerta {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 8px 10px 16px;
    background: var(--atencao-suave);
  }
  .alerta b {
    display: block;
    color: var(--atencao);
  }
  .alerta > :global(svg) {
    flex: none;
    color: var(--atencao);
  }
  .acha {
    display: flex;
    align-items: center;
    gap: 10px;
    border-bottom: 1px solid var(--linha-forte);
    color: var(--tinta-2);
  }
  .acha:focus-within {
    border-color: var(--cor);
  }
  .acha input {
    flex: 1;
    height: var(--alvo);
    border: 0;
    outline: 0;
    background: none;
    color: var(--tinta);
  }
  .grupos {
    columns: 2 330px;
    column-gap: 36px;
  }
  .grupos section {
    break-inside: avoid;
    padding-bottom: 20px;
  }
  h3 {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 40px;
    font-size: 14px;
  }
  .bolas {
    display: flex;
    gap: 5px;
  }
  .bolas i {
    width: 10px;
    height: 10px;
    border: 1.5px solid var(--linha-forte);
    border-radius: 50%;
    transition: background-color 240ms;
  }
  .bolas .cargo {
    border-color: var(--tinta);
    background: var(--tinta);
  }
  .bolas .mais {
    border-color: var(--atencao);
    background: var(--atencao);
  }
  .bolas .menos {
    border-color: var(--tinta-3);
    background: linear-gradient(135deg, transparent 42%, var(--tinta-3) 42% 58%, transparent 58%);
  }
  .grupos li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 50px;
    margin-left: -4px;
    padding: 4px 0;
    border-top: 1px solid var(--linha);
  }
  .grupos li.nao b,
  .grupos li.menos b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  em {
    font-style: normal;
  }
  .sai {
    justify-self: start;
    margin-left: -14px;
    color: var(--critico);
  }
  .barra {
    position: sticky;
    bottom: 16px;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 12px 12px 20px;
    border-radius: var(--r-g);
    background: var(--tinta);
    color: #fff;
    box-shadow: var(--sombra-alta);
  }
  .barra small {
    color: #fff;
    opacity: 0.82;
  }
  .barra .claro {
    border-color: transparent;
    background: none;
    color: #fff;
  }
  .barra .branco {
    background: #fff;
    color: var(--tinta);
  }
  .voltar {
    display: none;
  }
  .cargos {
    display: grid;
    gap: 2px;
    margin: 0 -10px;
  }
  .cargos button {
    min-height: 48px;
    padding: 8px 12px;
    border-radius: var(--r);
    text-align: left;
  }
  .cargos button:hover {
    background: var(--nevoa);
  }
  .cargos button.vez {
    background: var(--suave);
  }
  .menu li {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: var(--alvo);
    font-weight: 500;
  }
  .menu .filha {
    min-height: 34px;
    padding-left: 34px;
    font-size: 13px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  .menu .filha :global(svg) {
    display: none;
  }
  .efeito {
    display: grid;
    gap: 8px;
    margin: 0 0 18px;
    padding-left: 18px;
    list-style: disc;
  }
  @media (max-width: 900px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
    .gente {
      position: static;
    }
    .dentro .gente {
      display: none;
    }
    .voltar {
      display: inline-flex;
      justify-self: start;
      margin: -10px 0 -8px -14px;
    }
    header .cresce {
      flex-basis: 100%;
    }
    .barra {
      flex-wrap: wrap;
      bottom: 82px;
    }
    .barra .cresce {
      flex-basis: 100%;
    }
    .barra .bt {
      flex: 1;
    }
  }
</style>
