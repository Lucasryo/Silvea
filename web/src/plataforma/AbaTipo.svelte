<script lang="ts">
  import type { Jeito } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { lista } from '../nucleo/texto';
  import EscolheTipo from './EscolheTipo.svelte';
  import Miniatura from './Miniatura.svelte';
  import { posso } from './posso.svelte';
  import { JEITO, nomeDoTipo, oQueMuda, recursos, type Tipo } from './tipos';

  /** O sistema que esta clínica usa. Trocar mostra antes o que entra, o que sai e que nada se apaga. */
  interface Props { c: ClinicaDaPlataforma; planos: Plano[]; onmudou: (c: ClinicaDaPlataforma) => void; onmexeu: () => void }
  const { c, planos, onmudou, onmexeu }: Props = $props();
  let novas = $state.raw<AreaId[] | null>(null);
  let novo = $state<Jeito | null>(null);
  let indo = $state(false);
  let erro = $state('');
  let deCada = $state.raw<Record<string, string[]>>({});
  le<{ itens: { id: string; modulos: string[] }[] }>('/plataforma/areas').then((r) => (deCada = Object.fromEntries(r.itens.map((a) => [a.id, a.modulos]))), () => {});
  const era = $derived<Tipo>({ ids: c.areas.ids, jeito: c.areas.jeito });
  const fica = $derived<Tipo>({ ids: novas ?? era.ids, jeito: novo ?? era.jeito });
  const outroTipo = $derived(fica.ids.join() !== era.ids.join());
  const mudou = $derived(outroTipo || fica.jeito !== era.jeito);
  /** Versão zero: ninguém escolheu, e a clínica abre como médica. */
  const nunca = $derived(c.areas.versao === 0);
  const plano = $derived(planos.find((p) => p.id === c.plano.id));
  const fora = $derived([...new Set(fica.ids.flatMap((a) => deCada[a] ?? []))].filter((m) => plano?.fora.includes(m) && !c.modulos.includes(m)));
  const t = $derived(oQueMuda(era, fica, c.modulos, fora));
  const titulo = $derived(!outroTipo ? `${nomeDoTipo(era.ids)}, ${JEITO[fica.jeito].t.toLowerCase()}` : fica.ids.length === era.ids.length && fica.ids.every((a) => era.ids.includes(a)) ? `${nomeDoTipo(fica.ids.slice(0, 1))} passa a ser a principal` : `De ${nomeDoTipo(era.ids)} para ${nomeDoTipo(fica.ids)}`);

  const resumo = $derived.by(() => {
    const [e, s] = [t.entram.length, t.saem.length];
    const l = [e && `${e > 1 ? 'entram' : 'entra'} ${e}`, s && `${s > 1 ? 'saem' : 'sai'} ${s}`].filter(Boolean).join(', ');
    return `${l ? l.charAt(0).toUpperCase() + l.slice(1) : 'O menu é o mesmo'}. Nada se apaga.`;
  });

  interface Gravou { areas: AreaId[]; jeito: Jeito; versao: number; ligou: string[]; fora: string[] }
  const grava = (x: Tipo, versao: number): Promise<Gravou> => pede('PUT', `/plataforma/clinicas/${c.id}/areas`, { areas: x.ids, jeito: x.jeito, versao }, { repete: false });
  const mostra = (casa: ClinicaDaPlataforma, r: Gravou): void => {
    onmudou({ ...casa, areas: { ids: r.areas, jeito: r.jeito, versao: r.versao }, modulos: [...new Set([...casa.modulos, ...r.ligou])] });
    onmexeu();
  };
  const larga = (): void => {
    novas = novo = null;
    erro = '';
  };
  async function troca(): Promise<void> {
    const [antes, casa, primeira] = [era, c, nunca && !mudou];
    indo = true;
    erro = '';
    try {
      const r = await grava(fica, c.areas.versao);
      mostra(casa, r);
      larga();
      const volta = (): void => void grava(antes, r.versao).then((x) => {
        mostra(casa, x);
        if (r.ligou.length) avisos.mostra(`Voltou para ${nomeDoTipo(x.areas)}. Continua ligado: ${recursos(r.ligou)}.`);
      }, (e: unknown) => avisos.ruim(recado(e)));
      avisos.mostra(`${casa.nome} usa ${nomeDoTipo(r.areas)}.${r.fora.length ? ` O plano não leva ${recursos(r.fora)}.` : ''}`, primeira ? undefined : volta);
    } catch (e) {
      erro = recado(e);
      // Alguém trocou antes: a clínica vem de novo, e a escolha desta pessoa continua na tela.
      if (ehErro(e, 'versao_antiga')) onmexeu();
    }
    indo = false;
  }
</script>

{#if !posso('clientes')}<div class="so-ver"><Miniatura areas={era.ids} jeito={era.jeito} clinica={c.nome} {fora} usa={c.modulos} /></div>
{:else}
  {#if nunca && !mudou}<p class="aviso">Ninguém escolheu ainda. Enquanto isso, ela abre como clínica médica.</p>{/if}
  <EscolheTipo valor={fica.ids} jeito={fica.jeito} clinica={c.nome} {fora} usa={c.modulos} onmuda={(a) => (novas = a)} onjeito={(j) => (novo = j)} />
  {#if mudou}
    <section class="surge" aria-live="polite">
      <h3>O que muda</h3>
      <dl>
        {#if t.entram.length}<dt>Entra</dt><dd>{lista(t.entram)}</dd>{/if}
        {#if t.saem.length}<dt>Sai da vista</dt><dd>{lista(t.saem)}</dd>{/if}
        {#if t.palavras.length}<dt>Palavras</dt><dd>{lista(t.palavras)}</dd>{/if}
        {#if fora.length}<dt>Fora do plano</dt><dd class="falta">{recursos(fora)}. Dá para liberar em Recursos.</dd>{/if}
      </dl>
      <p class="apoio">Nada se apaga: o que sai da vista volta inteiro se o tipo voltar. Quem está com o sistema aberto lá recebe o menu novo na hora.</p>
    </section>
    <!-- Anda junto com a rolagem: quem escolhe no alto já vê o que vai confirmar. -->
    <div class="barra sobe"><span class="cresce"><b>{titulo}</b>{#if erro}<small class="erro" role="alert">{erro}</small>{:else}<small>{resumo}</small>{/if}</span><button class="bt solto" onclick={larga}>Deixar como está</button><button class="bt tinta" disabled={indo} onclick={troca}>Trocar</button></div>
  {:else if nunca}{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<button class="bt fica" disabled={indo} onclick={troca}>É clínica médica mesmo</button>
  {:else if fora.length}<p class="apoio fica">O plano {c.plano.nome} não leva {recursos(fora)}. Dá para liberar em Recursos.</p>{/if}
{/if}

<style>
  .so-ver {
    container: tipo / inline-size;
  }
  .aviso {
    margin-bottom: 14px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  section {
    display: grid;
    gap: 12px;
    margin-top: 20px;
    padding-top: 18px;
    border-top: 1px solid var(--linha);
  }
  h3 {
    font-size: 15px;
    font-weight: 600;
  }
  dl {
    display: grid;
    grid-template-columns: 112px minmax(0, 1fr);
    gap: 7px 12px;
    margin: 0;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
  }
  .falta {
    color: var(--atencao);
  }
  .barra {
    position: sticky;
    bottom: 0;
    z-index: 2;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 16px;
    padding: 10px 10px 10px 16px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    box-shadow: 0 10px 30px rgb(23 24 26 / 0.14);
  }
  .barra span {
    flex: 1 1 200px;
  }
  .barra button:first-of-type {
    margin-left: auto;
  }
  .barra b,
  .barra small {
    display: block;
  }
  .barra b {
    font-weight: 600;
  }
  .barra small {
    font-size: 13px;
  }
  .barra small:not(.erro) {
    color: var(--tinta-2);
  }
  .fica {
    margin-top: 16px;
  }
</style>
