<script lang="ts">
  import { untrack } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import PopCompromisso from '../agenda/PopCompromisso.svelte';
  import { le, recado } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { anos, horaDe, idade } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Compromisso, Id, Lista, Paciente, PacienteCurto } from '../nucleo/tipos';
  import Ficha from '../pacientes/Ficha.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import NovoPaciente from '../pecas/NovoPaciente.svelte';
  import Pop from '../pecas/Pop.svelte';
  import PopLink from '../pecas/PopLink.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** A lista de um lado, a pessoa do outro. O telefone toca, três letras e a ficha já está na mão. */
  const id = $derived(rota.pedacos[0] === 'pacientes' ? rota.pedacos[1] : undefined);
  let p = $state.raw<Paciente | null>(null);
  let erroFicha = $state('');
  let texto = $state('');
  let itens = $state.raw<PacienteCurto[]>([]);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let buscou = $state(false);
  let t: ReturnType<typeof setTimeout> | undefined;
  let corta: AbortController | undefined;
  let caixa = $state<HTMLElement>();

  async function busca(mais = false): Promise<void> {
    corta?.abort();
    const c = (corta = new AbortController());
    try {
      const l = await le<Lista<PacienteCurto>>(`/pacientes?busca=${encodeURIComponent(texto.trim())}${mais && cursor ? `&cursor=${encodeURIComponent(cursor)}` : ''}`, { sinal: c.signal });
      itens = mais ? [...itens, ...l.itens] : l.itens;
      cursor = l.cursor ?? null;
      erro = '';
      buscou = true;
      // Sobrou uma pessoa só: a ficha já abre ao lado, sem Enter.
      if (!mais && itens.length === 1 && !cursor && texto.trim().length > 2 && innerWidth > 1020) rota.vai(`/pacientes/${itens[0]!.id}`, true);
    } catch (e) {
      if (!c.signal.aborted) erro = recado(e);
    }
  }
  untrack(() => void busca());
  function digita(): void {
    clearTimeout(t);
    t = setTimeout(() => void busca(), 160);
  }
  $effect(() => {
    const x = id;
    erroFicha = '';
    if (untrack(() => p?.id) === x && x) return;
    if (!x) return void (p = null);
    le<Paciente>(`/pacientes/${x}`).then((r) => { if (x === id) p = r; }, (e: unknown) => { if (x === id) { p = null; erroFicha = recado(e); } });
  });
  const nomeDe = (x: { nome: string; nome_social?: string | null }): string => x.nome_social ?? x.nome;
  /** Quem está aqui agora vem primeiro, enquanto ninguém procura. */
  const aqui = $derived(new Map(agenda.doDia(sessao.hoje).filter((c) => c.situacao === 'chegou' || c.situacao === 'atendimento').map((c) => [c.paciente.id, c])));
  const agora = $derived(texto.trim() ? [] : [...aqui.values()].map((c) => ({ id: c.paciente.id, nome: c.paciente.nome, sub: c.situacao === 'atendimento' ? 'em atendimento' : `na recepção desde ${horaDe(c.chegou_em ?? c.inicio, sessao.fuso)}` })));
  const letra = (x: PacienteCurto): string => semAcento(nomeDe(x))[0]!.toUpperCase();
  const ordem = $derived([...agora.map((a) => a.id), ...itens.filter((x) => !agora.some((a) => a.id === x.id)).map((x) => x.id)]);
  const resto = $derived(itens.filter((x) => !agora.some((a) => a.id === x.id)));

  function anda(e: KeyboardEvent): void {
    if (e.key === 'Enter' && ordem[0] && !ordem.includes(id ?? '')) return void rota.vai(`/pacientes/${ordem[0]}`);
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const i = ordem.indexOf(id ?? '');
    const n = ordem[Math.max(0, Math.min(ordem.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))];
    if (!n) return;
    rota.vai(`/pacientes/${n}`, true);
    caixa?.querySelector(`[data-id="${n}"]`)?.scrollIntoView({ block: 'nearest' });
  }
  type Aberto = { q: 'novo'; de: Origem } | { q: 'horario'; id: Id; de: Origem } | { q: 'celular'; c: Compromisso; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (x: Aberto): void => void (pop === x && (pop = null));
  function mudou(n: Paciente): void {
    p = n;
    itens = itens.map((x) => (x.id === n.id ? n : x));
  }
</script>

{#snippet linha(x: { id: Id; nome: string }, sub: string, vivo: boolean)}
  <button class={['um', { vez: x.id === id }]} data-id={x.id} aria-current={x.id === id ? 'true' : undefined} onclick={() => rota.vai(`/pacientes/${x.id}`)}>
    <Rosto nome={x.nome} t={38} {vivo} /><span class="cresce"><b class="corta">{x.nome}</b><small class="corta">{sub}</small></span>
  </button>
{/snippet}

<div class={['tela', { ficha: id }]}>
  <aside aria-label="Pacientes">
    <div class="busca">
      <label><Icone nome="busca" /><input type="search" placeholder="Nome ou telefone" aria-label="Procurar paciente" autocomplete="off" spellcheck="false" bind:value={texto} oninput={digita} onkeydown={anda} {@attach (n) => { if (!id && matchMedia('(hover: hover)').matches) n.focus(); }} /></label>
      {#if sessao.pode('EditarPaciente')}<button class="bt so" aria-label="Ficha nova" onclick={(e) => (pop = { q: 'novo', de: origemDe(e) })}><Icone nome="mais" /></button>{/if}
    </div>
    <div class="lista" bind:this={caixa}>
      {#if agora.length}<h2>Na clínica agora</h2>{#each agora as x (x.id)}{@render linha(x, x.sub, true)}{/each}{/if}
      {#each resto as x, i (x.id)}
        {#if !texto.trim() && (i === 0 || letra(x) !== letra(resto[i - 1]!))}<h2>{letra(x)}</h2>{/if}
        {@render linha({ id: x.id, nome: nomeDe(x) }, [anos(idade(x.nascimento, sessao.hoje)), x.convenio ?? 'particular'].filter(Boolean).join(', '), false)}
      {/each}
      {#if cursor}<button class="bt solto todo" onclick={() => busca(true)}>Mostrar mais</button>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p><button class="bt" onclick={() => busca()}>Tentar de novo</button>
      {:else if buscou && !itens.length}
        <div class="nada"><p class="apoio">{texto.trim() ? `Ninguém com "${texto.trim()}". Tente o telefone ou só o começo do nome.` : 'Nenhuma ficha ainda.'}</p>
          {#if sessao.pode('EditarPaciente')}<button class="bt tinta" onclick={(e) => (pop = { q: 'novo', de: origemDe(e) })}>{texto.trim() && !/\d/.test(texto) ? `Criar a ficha de ${texto.trim()}` : 'Criar uma ficha'}</button>{/if}</div>
      {/if}
    </div>
  </aside>
  <div class="miolo">
    {#if id}<button class="bt solto voltar" onclick={() => rota.vai('/pacientes')}><Icone nome="esq" t={18} />Pacientes</button>{/if}
    {#if p && p.id === id}{#key p.id}<Ficha paciente={p} onmudou={mudou} onhorario={(c, de) => { agenda.aplica(c); pop = { q: 'horario', id: c.id, de }; }} />{/key}
    {:else if erroFicha}<Vazio titulo="Não abriu" texto={erroFicha}><button class="bt" onclick={() => rota.vai('/pacientes')}>Ver a lista</button></Vazio>
    {:else if !id}<Vazio titulo="Quem você procura?" texto="Escreva o começo do nome, o telefone ou o CPF. As setas andam pela lista." />{/if}
  </div>
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'novo'}
      <Pop titulo="Ficha nova" sub="O nome já basta para começar." de={x.de} largura={440} onfecha={() => some(x)}>
        {#snippet children(fecha)}<NovoPaciente nome={/\d/.test(texto) ? '' : texto.trim()} onpronto={(n) => { fecha(); texto = ''; void busca(); rota.vai(`/pacientes/${n.id}`); }} />{/snippet}
      </Pop>
    {:else if x.q === 'horario'}<PopCompromisso id={x.id} de={x.de} onfecha={() => some(x)} onmuda={(c) => { pedidos.muda = c; rota.vai('/agenda'); }} oncelular={(c) => (pop = { q: 'celular', c, de: x.de })} />
    {:else}<PopLink assunto="preconsulta" id={x.c.id} nome={x.c.paciente.nome} de={x.de} onfecha={() => some(x)} />{/if}
  {/key}
{/if}

<style>
  .tela {
    display: grid;
    grid-template-columns: 320px minmax(0, 1fr);
    min-height: 100dvh;
  }
  aside {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    height: 100dvh;
    border-right: 1px solid var(--linha);
  }
  .busca {
    display: flex;
    gap: 8px;
    padding: 26px 16px 12px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
    min-width: 0;
    height: var(--alvo-g);
    padding: 0 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    color: var(--tinta-2);
  }
  label:focus-within {
    border-color: var(--cor);
    box-shadow: 0 0 0 1px var(--cor);
  }
  input {
    flex: 1;
    min-width: 0;
    height: var(--alvo);
    border: 0;
    outline: 0;
    background: none;
    color: var(--tinta);
    font-size: 14px;
  }
  .busca .bt {
    height: var(--alvo-g);
  }
  .lista {
    flex: 1;
    min-height: 0;
    padding: 0 10px 20px;
    overflow: auto;
    scrollbar-width: thin;
  }
  .lista h2 {
    padding: 14px 10px 4px;
    font-size: 13px;
    font-weight: 600;
    letter-spacing: 0;
    color: var(--tinta-3);
  }
  .um {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 46px;
    padding: 6px 10px;
    border-radius: var(--r);
    text-align: left;
  }
  .um:hover {
    background: var(--nevoa);
  }
  .um.vez {
    background: var(--suave);
  }
  .um span {
    min-width: 0;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .nada {
    display: grid;
    gap: 14px;
    justify-items: start;
    padding: 16px 10px;
  }
  .nada .bt {
    height: auto;
    min-height: var(--alvo);
    white-space: normal;
  }
  .miolo {
    min-width: 0;
    padding: 28px 32px 60px;
  }
  .voltar {
    display: none;
    margin: -8px 0 8px -12px;
  }
  @media (max-width: 1020px) {
    .tela {
      display: block;
    }
    aside {
      position: static;
      height: auto;
      border: 0;
    }
    .busca {
      position: sticky;
      top: 0;
      z-index: 2;
      padding-top: 16px;
      background: #fff;
    }
    .tela.ficha aside,
    .tela:not(.ficha) .miolo {
      display: none;
    }
    .miolo {
      padding: 16px 16px 40px;
    }
    .voltar {
      display: inline-flex;
    }
  }
</style>
