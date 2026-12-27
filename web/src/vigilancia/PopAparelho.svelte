<script lang="ts">
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, somaDias } from '../nucleo/tempo';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Cita from './Cita.svelte';
  import { type Aparelho, cria, grau, muda, numero, type Sugestao, TIPO, type TipoAparelho, TURNO, type Turno, TURNOS } from './dados';

  interface Props { a: Aparelho | null; sugestoes: Sugestao[]; de: Origem; onmudou: (a: Aparelho) => void; onfecha: () => void }
  const { a, sugestoes, de, onmudou, onfecha }: Props = $props();
  // svelte-ignore state_referenced_locally
  let f = $state({ tipo: (a?.tipo ?? null) as TipoAparelho | null, nome: a?.nome ?? '', onde: a?.onde ?? '', de: a?.faixa ? grau(a.faixa.de) : '', ate: a?.faixa ? grau(a.faixa.ate) : '', turnos: [...(a?.turnos ?? [])], todo_dia: a?.todo_dia ?? false, calibrado_ate: a?.calibrado_ate ?? null, revisado_ate: a?.revisado_ate ?? null });
  let erro = $state('');
  let indo = $state(false);
  /** O servidor só sugere a geladeira de vacina a quem vacina. A que já existe continua com o nome dela. */
  const vacina = $derived(sugestoes.some((s) => s.tipo === 'geladeira_vacina'));
  const TIPOS = $derived(Object.entries(TIPO).filter(([t]) => t !== 'geladeira_vacina' || vacina));
  const sug = $derived(sugestoes.find((s) => s.tipo === f.tipo));
  const le = (t: string): number | null => numero(t.trim().replace('\u2212', '-').replace('.', ','));
  const falta = $derived(!f.tipo ? 'Escolha o que é, para guardar.' : f.nome.trim().length < 2 ? 'Falta o nome.' : '');
  const vaziaFaixa = $derived(!f.de.trim() && !f.ate.trim());
  const faixaCerta = $derived(vaziaFaixa || (le(f.de) !== null && le(f.ate) !== null && le(f.de)! < le(f.ate)!));
  function escolhe(t: TipoAparelho): void {
    if (f.tipo && f.nome === TIPO[f.tipo]) f.nome = '';
    f.tipo = t;
    if (!f.nome.trim()) f.nome = TIPO[t];
    // Número pronto só quando há norma: nos outros, quem sabe é a bula, o fabricante e o responsável técnico.
    const s = sugestoes.find((x) => x.tipo === t);
    f.de = s ? grau(s.faixa.de) : '';
    f.ate = s ? grau(s.faixa.ate) : '';
    f.turnos = s ? [...s.turnos] : [];
  }
  const vira = (t: Turno): void => void (f.turnos = f.turnos.includes(t) ? f.turnos.filter((x) => x !== t) : TURNOS.filter((x) => x === t || f.turnos.includes(x)));
  async function guarda(fecha: () => void, ativo?: boolean): Promise<void> {
    indo = true;
    erro = '';
    const corpo = { nome: f.nome, onde: f.onde.trim() || null, faixa: vaziaFaixa ? null : { de: le(f.de), ate: le(f.ate) }, turnos: f.turnos, todo_dia: f.todo_dia, calibrado_ate: f.calibrado_ate, revisado_ate: f.revisado_ate };
    try {
      const r = a ? await muda<Aparelho>(`/aparelhos/${a.id}`, ativo === undefined ? { versao: a.versao, ...corpo } : { versao: a.versao, ativo }) : await cria<Aparelho>('/aparelhos', { tipo: f.tipo, ...corpo });
      onmudou(r);
      fecha();
      avisos.mostra(ativo === false ? `${r.nome} saiu de uso. As leituras ficam.` : `${r.nome} guardado.`);
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

{#snippet data(nome: string, chave: 'calibrado_ate' | 'revisado_ate', dica: string)}
  <div class="campo"><span>{nome}</span><div class="linha"><Data {nome} valor={f[chave]} {dica} min={somaDias(sessao.hoje, -3650)} onmuda={(x: Dia) => (f[chave] = x)} />{#if f[chave]}<button class="bt solto" onclick={() => (f[chave] = null)}>Tirar</button>{/if}</div></div>
{/snippet}
<Pop capa="aparelho" titulo={a ? a.nome : 'Aparelho novo'} tipo="centro" largura={440} {de} {onfecha}>
  <div class="pilha">
    {#if !a}<div class="campo"><span>O que é</span><div class="linha quebra" role="radiogroup" aria-label="O que é">{#each TIPOS as [t, n] (t)}<button class="pilula" role="radio" aria-checked={f.tipo === t} onclick={() => escolhe(t as TipoAparelho)}>{n}</button>{/each}</div></div>{/if}
    {#if f.tipo}
      <label class="campo"><span>Nome, como a equipe chama</span><input class="entrada" maxlength="80" bind:value={f.nome} /></label>
      <label class="campo"><span>Onde fica</span><input class="entrada" maxlength="80" placeholder={vacina ? 'Sala de vacina' : 'Sala de material'} bind:value={f.onde} /></label>
      <div class="campo"><span>Faixa de temperatura, em °C</span>
        <div class="linha"><span class="apoio">de</span><input class="entrada curta" inputmode="text" aria-label="Menor temperatura" bind:value={f.de} /><span class="apoio">a</span><input class="entrada curta" inputmode="text" aria-label="Maior temperatura" bind:value={f.ate} /></div>
        {#if !faixaCerta}<p class="erro">Escreva as duas, com a menor primeiro.</p>
        {:else if sug}<p class="apoio">{sug.porque}</p>{#each sug.normas as n, i (n.id)}<Cita norma={n} onde={sug.onde[i]} />{/each}
        {:else}<p class="apoio">Quem define é a clínica, pelo que o fabricante pede. Sem faixa, nada é marcado como fora.</p>{/if}
      </div>
      <div class="campo"><span>Ler a temperatura em qual turno</span><div class="linha quebra">{#each TURNOS as t (t)}<button class="pilula" aria-pressed={f.turnos.includes(t)} onclick={() => vira(t)}>{alta(TURNO[t])}</button>{/each}</div>
        <p class="apoio">{f.turnos.length ? 'Cada turno pede a própria leitura. Manhã até 12h, tarde até 18h.' : 'Sem turno, o aparelho não cobra leitura.'}</p>
        {#if f.turnos.length}<button class="pilula" aria-pressed={f.todo_dia} onclick={() => (f.todo_dia = !f.todo_dia)}>{f.todo_dia ? 'Também com a clínica fechada' : 'Só nos dias em que a clínica abre'}</button>{/if}
      </div>
      {@render data('Calibrado até', 'calibrado_ate', 'Escolher a data do certificado')}
      {@render data('Revisão até', 'revisado_ate', 'Escolher a data da revisão')}
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if falta && !erro}<p class="miudo" role="status">{falta}</p>{/if}
  </div>
  {#snippet pe(fecha)}
    {#if a}<button class="bt solto" disabled={indo} onclick={() => guarda(fecha, !a.ativo)}>{a.ativo ? 'Tirar de uso' : 'Voltar a usar'}</button><span class="cresce"></span>{/if}
    <button class="bt tinta" disabled={!f.tipo || f.nome.trim().length < 2 || !faixaCerta || indo} onclick={() => guarda(fecha)}>Guardar</button>
  {/snippet}
</Pop>

<style>
  .curta {
    width: 92px;
  }
</style>
