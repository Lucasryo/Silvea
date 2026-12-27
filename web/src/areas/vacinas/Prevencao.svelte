<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, partes, somaDias } from '../../nucleo/tempo';
  import type { Dia } from '../../nucleo/tipos';
  import Duvida from '../Duvida.svelte';
  import { escreve, leNumero } from '../numero';
  import { faltaOuFaz } from '../tempo';
  import type { Animal, Prevencao, TipoPrevencao } from '../tipos';
  import { dizPrevencao, PREVENCOES } from './regra';

  /** O que foi dado hoje, com o peso do dia. A próxima é a pessoa quem escreve: a Silvea não tem calendário. */
  interface Props { paciente: string; tipo?: TipoPrevencao | undefined; produto?: string; usados: string[]; onvolta: () => void; onpronto: () => void }
  const { paciente, tipo, produto = '', usados, onvolta, onpronto }: Props = $props();
  const id = uuid7();
  const eu = $props.id();
  // svelte-ignore state_referenced_locally
  let v = $state<{ tipo: TipoPrevencao | null; produto: string; dado_em: Dia; peso: string; proxima_em: string; em_casa: boolean }>({ tipo: tipo ?? null, produto, dado_em: sessao.hoje, peso: '', proxima_em: '', em_casa: false });
  let pesado = $state('');
  let erro = $state('');
  let indo = $state(false);
  let nasceu = $state<Dia | null>(null);
  /** O que a pessoa já respondeu: o peso é esse mesmo, ou o produto foi dado de novo. */
  let duvida = $state.raw<{ diz: string; sim: string; mais: { conferido?: true; outra?: true } } | null>(null);
  $effect(() => { void JSON.stringify(v); duvida = null; });
  const ATALHOS = [[30, '30 dias'], [90, '3 meses'], [180, '6 meses'], [365, '1 ano']] as const;
  const daqui = (n: number): Dia => somaDias(v.dado_em || sessao.hoje, n);
  onMount(() => void le<Animal>(`/pacientes/${paciente}/animal`).then((a) => {
    nasceu = a.nascimento;
    if (!a.peso || v.peso) return;
    v.peso = escreve(a.peso.kg);
    pesado = `pesado ${faltaOuFaz(partes(a.peso.em, sessao.fuso).dia, sessao.hoje)}`;
  }, () => {}));
  async function guarda(e?: SubmitEvent, mais: { conferido?: true; outra?: true } = {}): Promise<void> {
    e?.preventDefault();
    const peso = leNumero(v.peso);
    if (!v.tipo) return void (erro = 'Escolha o que foi dado.');
    if (v.produto.trim().length < 2) return void (erro = 'Escreva o produto.');
    if (Number.isNaN(peso) || (peso !== null && peso <= 0)) return void (erro = 'Confira o peso, em quilos.');
    if (nasceu && v.dado_em < nasceu) return void (erro = `Esta data é de antes do nascimento, em ${diaCheio(nasceu)}. Confira as duas.`);
    indo = true;
    erro = '';
    duvida = null;
    try {
      const p = await pede<Prevencao>('POST', `/pacientes/${paciente}/prevencoes`, { id, tipo: v.tipo, produto: v.produto.trim(), dado_em: v.dado_em, peso_kg: peso, proxima_em: v.proxima_em || null, em_casa: v.em_casa, ...mais }, { repete: true });
      avisos.mostra(`${dizPrevencao(p)} na carteira`);
      onpronto();
    } catch (x) {
      if (ehErro(x, 'confira_medida')) duvida = { diz: recado(x), sim: 'O peso é esse', mais: { ...mais, conferido: true } };
      else if (ehErro(x, 'ja_anotada')) duvida = { diz: recado(x), sim: 'Foi dado de novo', mais: { ...mais, outra: true } };
      else erro = recado(x);
      indo = false;
    }
  }
</script>

<form class="pilha sobe" onsubmit={guarda}>
  <div class="campo"><span id="{eu}-t">O que foi dado</span><div class="linha quebra" role="group" aria-labelledby="{eu}-t">{#each PREVENCOES as p, i (p.v)}<button type="button" class="pilula" data-foco={!i && !tipo ? true : undefined} aria-pressed={v.tipo === p.v} onclick={() => (v.tipo = p.v)}>{p.t}</button>{/each}</div></div>
  <label class="campo"><span>Produto</span><input class="entrada" list="{eu}-p" bind:value={v.produto} autocomplete="off" maxlength="120" /><datalist id="{eu}-p">{#each usados as u (u)}<option value={u}></option>{/each}</datalist></label>
  <div class="dois">
    <label class="campo"><span>Dia</span><input class="entrada" type="date" min={nasceu} max={sessao.hoje} bind:value={v.dado_em} /></label>
    <label class="campo"><span>Peso, kg</span><input class="entrada" inputmode="decimal" autocomplete="off" bind:value={v.peso} oninput={() => (pesado = '')} />{#if pesado}<small class="apoio">{pesado}</small>{/if}</label>
  </div>
  <label class="marca"><input type="checkbox" bind:checked={v.em_casa} /><span>O tutor deu em casa</span></label>
  <div class="campo"><label for="{eu}-d">Próxima</label>
    <div class="linha quebra"><input id="{eu}-d" class="entrada data" type="date" min={somaDias(v.dado_em || sessao.hoje, 1)} bind:value={v.proxima_em} />{#each ATALHOS as [n, t] (n)}<button type="button" class="pilula" aria-pressed={v.proxima_em === daqui(n)} onclick={() => (v.proxima_em = v.proxima_em === daqui(n) ? '' : daqui(n))}>{t}</button>{/each}</div>
    <small class="apoio">Quem diz é você. Em branco, ninguém é chamado.</small></div>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if duvida}<Duvida texto={duvida.diz} sim={duvida.sim} {indo} onsim={() => guarda(undefined, duvida!.mais)} />{/if}
  <div class="linha"><button type="button" class="bt cresce" onclick={onvolta}>Voltar</button><button class="bt tinta cresce" disabled={indo}>Guardar na carteira</button></div>
</form>

<style>
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    align-items: start;
  }
  .data {
    width: 160px;
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: var(--alvo);
  }
  .campo label {
    font-size: 13px;
  }
</style>
