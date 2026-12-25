<script lang="ts">
  import type { Modulo, PessoaEquipe } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { CARGOS, quemDe, usoDe, type Uso } from './regra';

  /** Quem usa. Cada toque só muda aqui; vale para a clínica quando a pessoa confirma. */
  interface Props { m: Modulo; equipe: PessoaEquipe[] | null; eu: string; de: Origem; onfecha: () => void; onguarda: (u: Uso) => void }
  const { m, equipe, eu, de, onfecha, onguarda }: Props = $props();
  // svelte-ignore state_referenced_locally
  let u = $state<Uso>({ estado: m.estado, cargos: [...m.cargos], usuarios: [...m.usuarios], porcentagem: m.porcentagem });
  const q = $derived(quemDe(u));
  const ninguem = $derived(q === 'cargo' ? !u.cargos.length : q === 'teste' && !u.usuarios.length && !u.porcentagem);
  const vira = <T,>(v: T[], x: T): T[] => (v.includes(x) ? v.filter((y) => y !== x) : [...v, x]);
</script>

<Pop capa="gente" titulo="Quem usa" sub={m.nome} {de} largura={360} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <Segmento nome="Quem usa" cheio opcoes={[{ v: 'todos', t: 'Todos' }, { v: 'cargo', t: 'Por cargo' }, { v: 'teste', t: 'Em teste' }]} valor={q} onmuda={(v) => (u = usoDe(v, u, eu))} />
      {#if q === 'todos'}<p class="apoio surge">Aparece para toda pessoa que tem permissão.</p>
      {:else if q === 'cargo'}
        <div class="ops surge" role="group" aria-label="Cargos">{#each CARGOS as c, i (c.v)}<button class="op sobe" style:--i={i} aria-pressed={u.cargos.includes(c.v)} onclick={() => (u.cargos = vira(u.cargos, c.v))}>{c.t}</button>{/each}</div>
      {:else}
        <div class="surge pilha">
          {#if equipe}<div class="gente" role="group" aria-label="Pessoas">{#each equipe as p, i (p.id)}<button class="sobe" style:--i={i} aria-pressed={u.usuarios.includes(p.id)} onclick={() => (u.usuarios = vira(u.usuarios, p.id))}><Rosto nome={p.nome} t={34} /><span class="cresce">{p.nome}</span><i>{#if u.usuarios.includes(p.id)}<Icone nome="certo" />{/if}</i></button>{/each}</div>{/if}
          <div><p class="rotulo">E mais uma parte da equipe</p>
            <Segmento nome="Parte da equipe" cheio opcoes={[0, 10, 25, 50, 100].map((n) => ({ v: String(n), t: n ? `${n}%` : 'Não' }))} valor={String(u.porcentagem)} onmuda={(v) => (u.porcentagem = Number(v))} />
            <p class="miudo">O sorteio é fixo: quem entra não sai no dia seguinte.</p>
          </div>
        </div>
      {/if}
      <button class="bt tinta todo" disabled={ninguem} onclick={() => { const v = $state.snapshot(u); fecha(); onguarda(v); }}>{ninguem ? 'Escolha alguém' : 'Guardar'}</button>
    </div>
  {/snippet}
</Pop>

<style>
  .ops {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .op {
    min-height: var(--alvo);
    padding: 0 16px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-weight: 500;
  }
  .op[aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .gente button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: var(--alvo-g);
    padding: 4px 10px;
    border-radius: var(--r);
  }
  .gente button:hover {
    background: var(--nevoa);
  }
  .gente i {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 1.5px solid var(--tinta-3);
    border-radius: var(--r-p);
  }
  [aria-pressed='true'] i {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .rotulo {
    margin-bottom: 8px;
  }
  .miudo {
    margin-top: 8px;
  }
</style>
