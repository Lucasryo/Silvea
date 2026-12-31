<script lang="ts">
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { ErroApi, le, recado } from '../../nucleo/api';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../../nucleo/tempo';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import { especie } from '../dados';
  import Curva from '../ficha/Curva.svelte';
  import { escreve } from '../numero';
  import { faltaOuFaz, idadeCurta } from '../tempo';
  import { telefone } from '../../pacientes/diz';
  import type { Animal, Linha, Tutor } from '../tipos';

  /** Quem é o bicho, num olhar: espécie, raça, idade e o peso com a curva. Embaixo, de quem é e quem mais mora com ele. */
  const { paciente, nome, curva = null, onobito }: { paciente: string; nome: string; curva?: Linha | null; /** O óbito foi registrado ou desfeito: quem mostra a ficha lê de novo. */ onobito?: () => void } = $props();
  let a = $state.raw<Animal | null>(null);
  let tutor = $state.raw<Tutor | null>(null);
  let erro = $state('');
  let falta = $state(false);
  let pop = $state.raw<{ q: 'muda' | 'tutor' | 'novo' | 'pessoa' | 'completa' | 'obito'; de: Origem } | null>(null);
  async function busca(): Promise<void> {
    try {
      a = await le<Animal>(`/pacientes/${paciente}/animal`);
      erro = '';
      falta = false;
      tutor = await le<Tutor>(`/tutores/${a.tutor.id}`).catch(() => null);
    } catch (e) {
      // Ficha importada, ou de antes de a clínica atender bicho: existe, só não diz que animal é.
      falta = e instanceof ErroApi && e.status === 404;
      erro = falta ? '' : recado(e);
    }
  }
  $effect(() => void (paciente && busca()));
  $effect(() => vigia(['paciente'], () => void busca()));
  const outros = $derived(tutor?.animais.filter((x) => x.id !== paciente) ?? []);
  const edita = $derived(sessao.pode('EditarPaciente'));
  const linha = $derived(a ? [a.raca ?? 'Sem raça definida', a.sexo === 'femea' ? 'fêmea' : a.sexo, a.castrado ? (a.sexo === 'femea' ? 'castrada' : 'castrado') : '', a.pelagem?.toLowerCase()].filter(Boolean).join(', ') : '');
  const fecha = (): void => void (pop = null);
</script>

{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
{#if falta}
  <section class="animal sobe" aria-label="O animal">
    <h2>{nome}</h2>
    <p class="sub">Falta dizer a espécie e quem é o tutor. Com isso entram o peso, as vacinas e a dose por quilo.</p>
    {#if edita}<button class="bt completa" onclick={(e) => (pop = { q: 'completa', de: origemDe(e) })}>Completar</button>{/if}
  </section>
{/if}
{#if a}
  <section class="animal sobe" aria-label="O animal">
    <header class="linha larga"><h2>{nome}</h2>{#if edita && !a.obito}<button class="bt solto" onclick={(e) => (pop = { q: 'muda', de: origemDe(e) })}>Mudar</button>{/if}</header>
    {#if a.obito}<p class="morreu"><span class="cresce"><b>Morreu em {diaCheio(a.obito.quando)}</b><small>A ficha fica para leitura.</small></span><button class="bt solto" onclick={(e) => (pop = { q: 'obito', de: origemDe(e) })}>Ver</button></p>{/if}
    <p class="sub">{linha}</p>
    <dl>
      <div><dt>Espécie</dt><dd>{especie(a.especie, a.sexo)}</dd></div>
      <div><dt>Idade</dt><dd>{idadeCurta(a.nascimento, a.obito?.quando ?? sessao.hoje) || 'Não sabe'}{#if a.nascimento_estimado && a.nascimento}<small>contada</small>{/if}</dd></div>
      <div><dt>Peso</dt><dd>{#if a.peso}{escreve(a.peso.kg, 2)} kg<small>{faltaOuFaz(partes(a.peso.em, sessao.fuso).dia, sessao.hoje)}</small>{:else}Sem pesar{/if}</dd></div>
    </dl>
    {#if curva && curva.pontos.length > 1}<Curva s={curva} casas={2} alto={64} />{/if}
    {#if a.microchip}<p class="miudo">Microchip {a.microchip}</p>{/if}
  </section>
  <section class="dono">
    <div class="linha larga"><button class="pessoa" onclick={(e) => (pop = { q: 'pessoa', de: origemDe(e) })}><b>{a.tutor.nome}</b><small>Tutor{a.tutor.telefone ? `. ${telefone(a.tutor.telefone)}` : ''}</small></button>{#if edita}<button class="bt solto" onclick={(e) => (pop = { q: 'tutor', de: origemDe(e) })}>Trocar</button>{/if}</div>
    {#if tutor}<div class="mais">
      {#each outros as x (x.id)}<button class="bt" onclick={() => rota.vai(`/pacientes/${x.id}`)}>{x.nome}<small>{x.obito ? 'morreu' : especie(x.especie).toLowerCase()}</small></button>{/each}
      {#if edita}<button class="bt solto" onclick={(e) => (pop = { q: 'novo', de: origemDe(e) })}>Outro animal deste tutor</button>{/if}
    </div>{/if}
  </section>
{/if}

{#if pop?.q === 'completa'}
  {#await import('./NovoAnimal.svelte') then { default: Novo }}<Pop capa="paciente" titulo="Completar a ficha" sub={nome} de={pop!.de} tipo="centro" largura={480} onfecha={fecha}>{#snippet children(f)}<Novo {nome} completa={paciente} onpronto={() => { f(); void busca(); }} />{/snippet}</Pop>{/await}
{/if}
{#if pop && a}
  {#if pop.q === 'obito'}{#await import('./PopObito.svelte') then { default: PopObito }}<PopObito {paciente} {nome} de={pop!.de} onfecha={fecha} onpronto={() => { void busca(); onobito?.(); }} />{/await}
  {:else if pop.q === 'muda'}{#await import('./Muda.svelte') then { default: Muda }}<Pop capa="paciente" titulo="Mudar a ficha" sub={nome} de={pop!.de} tipo="centro" largura={480} onfecha={fecha}>{#snippet children(f)}<Muda a={a!} {nome} onpronto={(x) => { a = x; f(); }} />{/snippet}</Pop>{/await}
  {:else if pop.q === 'novo' && tutor}{#await import('./NovoAnimal.svelte') then { default: Novo }}<Pop capa="paciente" titulo="Novo animal" sub="De {tutor!.nome}" de={pop!.de} tipo="centro" largura={480} onfecha={fecha}>{#snippet children(f)}<Novo tutor={tutor!} onpronto={(p) => { f(); rota.vai(`/pacientes/${p.id}`); }} />{/snippet}</Pop>{/await}
  {:else if pop.q === 'tutor'}{#await import('./TrocaTutor.svelte') then { default: Troca }}<Pop capa="tutor" titulo="Trocar de tutor" sub="{nome} hoje é de {a!.tutor.nome}" de={pop!.de} largura={400} onfecha={fecha}>{#snippet children(f)}<Troca a={a!} onpronto={() => { f(); void busca(); }} />{/snippet}</Pop>{/await}
  {:else if pop.q === 'pessoa' && tutor}{#await import('./DoTutor.svelte') then { default: Do }}<Pop titulo={tutor!.nome} sub="Mudou aqui, muda em todos os animais desta pessoa." de={pop!.de} largura={420} onfecha={fecha}>{#snippet children(f)}<Do t={tutor!} onpronto={() => { f(); void busca(); }} />{/snippet}</Pop>{/await}{/if}
{/if}

<style>
  .completa {
    margin-top: 10px;
  }
  h2 {
    font-size: 17px;
    overflow-wrap: anywhere;
  }
  header .bt {
    margin-right: -10px;
  }
  .morreu {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 0 8px;
    padding: 8px 6px 8px 12px;
    border-radius: var(--r);
    background: var(--feito-suave);
    color: var(--feito);
  }
  .morreu b {
    font-weight: 600;
  }
  .sub {
    color: var(--tinta-2);
  }
  dl {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    margin: 12px 0 10px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
  }
  dl > div {
    padding: 8px 12px;
  }
  dl > div + div {
    border-left: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  dd {
    font-size: 15px;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 400;
  }
  .dono {
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
  }
  .pessoa {
    overflow-wrap: anywhere;
    min-height: var(--alvo);
    text-align: left;
    border-radius: 6px;
  }
  .pessoa:hover b {
    color: var(--link);
  }
  .pessoa b {
    font-weight: 600;
  }
  .mais {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  .mais small {
    display: inline;
    margin-left: 6px;
  }
  .mais .solto {
    padding: 0 8px;
    color: var(--link);
  }
  .miudo {
    margin-top: 6px;
  }
</style>
