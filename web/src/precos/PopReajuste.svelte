<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import { agenda } from '../agenda/estado.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { cento, leCento, reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import type { Centavos, Id, Procedimento } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import type { Tipo } from '../salas/catalogo';
  import { andou, type Muda, PASSOS, previa } from './regra';

  /** A conta acontece na frente da pessoa, preço por preço. O que ela vê é o que vai: o servidor não recalcula. */
  interface Props { tipos: Tipo[]; tabela: Procedimento[]; de: Origem; onfecha: () => void; onmudou: () => void }
  const { tipos, tabela, de, onfecha, onmudou }: Props = $props();
  let para = $state<'sobe' | 'baixa'>('sobe');
  let texto = $state('5');
  let passo = $state<Centavos>(100);
  const fora = new SvelteSet<Id>();
  let erro = $state('');
  let indo = $state(false);
  const quanto = $derived(leCento(texto));
  const v = $derived(previa(tipos, tabela, (para === 'sobe' ? 1 : -1) * (quanto ?? 0), passo));
  const grupos = $derived([{ t: 'Com hora marcada', v: v.atendimentos }, { t: 'Cobrados à parte', v: v.procedimentos }].filter((g) => g.v.length));
  const vai = $derived((l: Muda[]) => l.filter((m) => !fora.has(m.id) && andou(m)));
  const n = $derived(vai(v.atendimentos).length + vai(v.procedimentos).length);
  const todos = $derived([...v.atendimentos, ...v.procedimentos]);
  const curto = (id: Id): string => agenda.profissionais.find((p) => p.id === id)?.curto ?? 'Quem atende';
  const vira = (id: Id): void => void (fora.has(id) ? fora.delete(id) : fora.add(id));
  async function aplica(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    const linha = (m: Muda) => ({ id: m.id, versao: m.versao, preco: m.para });
    try {
      await pede('POST', '/precos/reajuste', {
        atendimentos: vai(v.atendimentos).map((m) => ({ ...linha(m), pessoas: m.pessoas.filter((p) => p.de !== p.para).map((p) => ({ id: p.id, preco: p.para })) })),
        procedimentos: vai(v.procedimentos).map(linha),
      });
      onmudou();
      fecha();
      avisos.mostra(`${plural(n, 'preço mudou', 'preços mudaram')}. O que já foi cobrado fica como estava.`);
    } catch (e) {
      if (ehErro(e, 'versao_antiga')) {
        onmudou();
        erro = 'Alguém mudou um preço agora. A lista já está com os valores novos: confira e aplique de novo.';
      } else erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

{#snippet valor(a: Centavos, b: Centavos)}<span class="de">{reais(a)}</span><span class="seta" aria-hidden="true">→</span><span class="so-leitor">passa para</span><b>{reais(b)}</b>{/snippet}

<Pop capa="preco" titulo="Reajustar preços" sub="Confira cada um antes. Nada muda até você aplicar." tipo="gaveta" largura={500} {de} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      <div class="linha quebra conta">
        <Segmento nome="Subir ou baixar" opcoes={[{ v: 'sobe', t: 'Subir' }, { v: 'baixa', t: 'Baixar' }]} valor={para} onmuda={(x) => (para = x)} />
        <label class="cento"><span class="so-leitor">Quantos por cento</span><input class="entrada" data-foco inputmode="decimal" maxlength="6" autocomplete="off" aria-invalid={quanto === null} bind:value={texto} /><i>%</i></label>
      </div>
      <div class="linha quebra" role="radiogroup" aria-label="Arredondar">{#each PASSOS as p (p.v)}<button class="pilula" role="radio" aria-checked={passo === p.v} onclick={() => (passo = p.v)}>{p.t}</button>{/each}</div>
      {#each grupos as g (g.t)}
        <section aria-label={g.t}>
          <h3>{g.t}</h3>
          <ul>
            {#each g.v as m (m.id)}
              <li class={{ fora: fora.has(m.id) }}>
                <label><input type="checkbox" checked={!fora.has(m.id)} onchange={() => vira(m.id)} /><span class="cresce corta">{m.nome}</span>{#if m.de !== null}{@render valor(m.de, m.para!)}{/if}</label>
                {#each m.pessoas as p (p.id)}<p><span class="cresce">com {curto(p.id)}</span>{@render valor(p.de, p.para)}</p>{/each}
              </li>
            {/each}
          </ul>
        </section>
      {:else}<p class="apoio">Nenhum serviço tem preço ainda. Ponha o primeiro na lista, e o reajuste aparece aqui.</p>{/each}
    </div>
  {/snippet}
  {#snippet pe(fecha)}
    {#if erro}<p class="erro cresce" role="alert">{erro}</p>{:else}<span class="miudo cresce">{quanto === null ? 'Escreva a porcentagem, como 5 ou 6,5.' : todos.length ? 'Quem já está marcado e ainda não pagou passa a ver o preço novo.' : ''}</span>{/if}
    <button class="bt tinta" disabled={!n || indo || quanto === null} onclick={() => aplica(fecha)}>{n && quanto ? `${para === 'sobe' ? 'Subir' : 'Baixar'} ${plural(n, 'preço', 'preços')} em ${cento(quanto)}` : 'Aplicar'}</button>
  {/snippet}
</Pop>

<style>
  .conta {
    align-items: center;
  }
  .cento {
    position: relative;
  }
  .cento input {
    width: 92px;
    padding-right: 30px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .cento i {
    position: absolute;
    top: 50%;
    right: 12px;
    color: var(--tinta-2);
    font-style: normal;
    transform: translateY(-50%);
    pointer-events: none;
  }
  h3 {
    margin-bottom: 6px;
    font-size: 13px;
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  label:has([type='checkbox']),
  p:not(.apoio, .erro) {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: max(42px, var(--alvo));
    padding: 0 12px;
    font-variant-numeric: tabular-nums;
  }
  label:has([type='checkbox']) {
    cursor: pointer;
  }
  li p:not(.apoio, .erro) {
    min-height: 32px;
    padding-left: 38px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  [type='checkbox'] {
    width: 17px;
    height: 17px;
    margin: 0;
    accent-color: var(--cor);
  }
  .de,
  .seta {
    color: var(--tinta-3);
  }
  b {
    min-width: 74px;
    font-weight: 600;
    text-align: right;
  }
  .fora {
    color: var(--tinta-3);
  }
  .fora b,
  .fora .seta {
    visibility: hidden;
  }
</style>
