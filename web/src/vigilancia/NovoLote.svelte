<script lang="ts">
  import { recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, somaDias } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { type Aparelho, cria, type Lote, type Lotes } from './dados';

  /** O que entrou na autoclave. Quem já embalou isto antes só toca no nome: quantidade e validade vêm da última vez. */
  interface Props { autoclaves: Aparelho[]; antes: Lotes['antes']; metodos: string[]; de: Origem; onfecha: () => void; onfez: (l: Lote) => void }
  const { autoclaves, antes, metodos, de, onfecha, onfez }: Props = $props();
  // svelte-ignore state_referenced_locally
  let aparelho = $state(autoclaves[0]!.id);
  // svelte-ignore state_referenced_locally
  let metodo = $state(metodos[0] ?? '');
  let implante = $state(false);
  let biologico = $state(false);
  let linhas = $state<{ o_que: string; quantos: number; vence_em: Dia | null }[]>([]);
  let novo = $state('');
  let indo = $state(false);
  let erro = $state('');
  const id = uuid7();
  const total = $derived(linhas.reduce((t, l) => t + l.quantos, 0));
  const ja = (n: string): boolean => linhas.some((l) => semAcento(l.o_que) === semAcento(n));
  function poe(o_que: string, quantos = 1, dias?: number): void {
    const n = o_que.trim();
    if (n.length < 2 || ja(n)) return;
    const visto = antes.find((a) => semAcento(a.o_que) === semAcento(n));
    const d = dias ?? visto?.dias;
    linhas.push({ o_que: n, quantos, vence_em: d === undefined ? null : somaDias(sessao.hoje, d) });
  }
  const falta = $derived(!linhas.length ? 'Ponha ao menos um pacote.' : linhas.some((l) => !l.vence_em) ? 'Falta dizer até quando usar cada pacote.' : metodo.trim().length < 2 ? 'Falta o método.' : total > 200 ? 'Cabem até 200 pacotes num lote.' : '');
  const certo = $derived(metodo.trim().length > 1 && linhas.length > 0 && linhas.every((l) => l.vence_em) && total <= 200);
  async function guarda(): Promise<void> {
    indo = true;
    erro = '';
    try {
      onfez(await cria<Lote>('/ciclos', { id, aparelho_id: aparelho, metodo: metodo.trim(), implante, biologico, pacotes: linhas }));
    } catch (e) {
      erro = recado(e);
      indo = false;
    }
  }
</script>

<Pop capa="estoque" titulo="Começar lote" sub="O que vai na autoclave agora." tipo="centro" largura={500} {de} {onfecha}>
  <div class="pilha">
    {#if autoclaves.length > 1}<div class="campo"><span>Autoclave</span><div class="linha quebra" role="radiogroup" aria-label="Autoclave">{#each autoclaves as a (a.id)}<button class="pilula" role="radio" aria-checked={a.id === aparelho} onclick={() => (aparelho = a.id)}>{a.nome}</button>{/each}</div></div>{/if}
    <div class="campo"><span>Pacotes</span>
      {#if antes.length}<div class="linha quebra">{#each antes.filter((a) => !ja(a.o_que)).slice(0, 10) as a (a.o_que)}<button class="pilula alta" onclick={() => poe(a.o_que, a.quantos, a.dias)}>{a.o_que}</button>{/each}</div>{/if}
      <form class="linha" onsubmit={(e) => { e.preventDefault(); poe(novo); novo = ''; }}><input class="entrada" maxlength="80" aria-label="Outro pacote" placeholder={antes.length ? 'Outro pacote' : 'Kit curativo'} bind:value={novo} /><button class="bt" disabled={novo.trim().length < 2 || ja(novo)}>Pôr</button></form>
      <ul>{#each linhas as l, i (l.o_que)}<li class="sobe">
        <b class="cresce">{l.o_que}</b><Passo nome="Quantos de {l.o_que}" texto={String(l.quantos)} onmenos={() => (l.quantos > 1 ? l.quantos-- : linhas.splice(i, 1))} onmais={() => l.quantos++} mais={total < 200} />
        <span class="vale"><span class="apoio">Usar até</span><Data nome="Usar {l.o_que} até" valor={l.vence_em} min={sessao.hoje} curto dica="Escolher" onmuda={(x) => (l.vence_em = x)} /></span>
      </li>{/each}</ul>
      {#if linhas.some((l) => !l.vence_em)}<p class="apoio">A data limite é a que a clínica validou para esta embalagem. Na próxima vez ela já vem preenchida.</p>{/if}
    </div>
    <div class="campo"><label for="met">Método</label>{#if metodos.length > 1}<div class="linha quebra">{#each metodos as m (m)}<button class="pilula" aria-pressed={metodo === m} onclick={() => (metodo = m)}>{m}</button>{/each}</div>{/if}<input id="met" class="entrada" maxlength="80" placeholder="Como está no visor da autoclave" bind:value={metodo} /></div>
    <div class="linha quebra"><button class="pilula alta" aria-pressed={biologico} disabled={implante} onclick={() => (biologico = !biologico)}>Leva indicador biológico</button><button class="pilula alta" aria-pressed={implante} onclick={() => { implante = !implante; if (implante) biologico = true; }}>Tem implante</button></div>
    {#if implante}<p class="apoio">Carga com implante só libera depois do biológico negativo.</p>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </div>
  {#snippet pe()}<span class="apoio cresce" role="status">{falta ? falta : total ? `${plural(total, 'etiqueta', 'etiquetas')}${linhas[0]?.vence_em && linhas.every((l) => l.vence_em === linhas[0]!.vence_em) ? `, até ${diaCheio(linhas[0].vence_em)}` : ''}` : ''}</span><button class="bt tinta" disabled={!certo || indo} onclick={guarda}>{indo ? 'Guardando' : 'Guardar e etiquetar'}</button>{/snippet}
</Pop>

<style>
  .alta {
    min-height: 44px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 10px 0;
    border-bottom: 1px solid var(--linha);
  }
  li b {
    flex-basis: 150px;
    font-weight: 600;
  }
  .vale {
    display: flex;
    align-items: center;
    gap: 8px;
  }
</style>
