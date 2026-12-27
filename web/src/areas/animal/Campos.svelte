<script lang="ts" module>
  import type { Especie } from '../tipos';
  export interface DoAnimal { nome: string; especie: Especie; raca: string; sexo: 'macho' | 'femea' | null; castrado: boolean | null; pelagem: string; microchip: string; nascimento: string; estimado: boolean; /** O que está errado na idade digitada. A ficha não se guarda assim. */ idadeRuim?: string }
  export const vazio = (nome = ''): DoAnimal => ({ nome, especie: 'cao', raca: '', sexo: null, castrado: null, pelagem: '', microchip: '', nascimento: '', estimado: false });
  /** O corpo do pedido: campo em branco vai nulo, para a ficha não guardar texto vazio. */
  export const paraMandar = (a: DoAnimal): Record<string, unknown> => ({ especie: a.especie, raca: a.raca.trim() || null, sexo: a.sexo, castrado: a.castrado, pelagem: a.pelagem.trim() || null, microchip: a.microchip.trim() || null, nascimento: a.nascimento || null, nascimento_estimado: a.estimado });
</script>

<script lang="ts">
  import { le } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { ESPECIES } from '../dados';
  import { idadeCurta, nascimentoDe } from '../tempo';

  let { a = $bindable(), completo = false }: { a: DoAnimal; completo?: boolean } = $props();
  const id = $props.id();
  let racas = $state.raw<string[]>([]);
  $effect(() => {
    const e = a.especie;
    le<{ itens: string[] }>(`/racas?especie=${e}`).then((r) => e === a.especie && (racas = r.itens), () => (racas = []));
  });
  let quanto = $state('');
  let em = $state<'anos' | 'meses'>('anos');
  /** Quem adotou não sabe o dia: diz a idade, e o dia fica marcado como estimado. */
  function pelaIdade(): void {
    const n = Number(quanto.trim().replace(',', '.'));
    a.idadeRuim = '';
    if (!quanto.trim()) return void (a.estimado && ((a.nascimento = ''), (a.estimado = false)));
    if (!Number.isInteger(n) || n < 0 || n > 99) {
      a.nascimento = '';
      a.estimado = false;
      return void (a.idadeRuim = 'Escreva só o número, de 0 a 99. Meio ano, conte em meses.');
    }
    a.nascimento = nascimentoDe(n, em, sessao.hoje);
    a.estimado = true;
  }
  const SEXO = [{ v: 'macho', t: 'Macho' }, { v: 'femea', t: 'Fêmea' }] as const;
</script>

<div class="campo"><span id="{id}-e">Espécie</span>
  <div class="ops" role="radiogroup" aria-labelledby="{id}-e">{#each ESPECIES as e (e.v)}<button type="button" class="pilula" role="radio" aria-checked={a.especie === e.v} onclick={() => { if (a.especie !== e.v) a.raca = ''; a.especie = e.v; }}>{e.t}</button>{/each}</div>
</div>
<div class="dois">
  <label class="campo"><span>Raça</span><input class="entrada" list="{id}-r" bind:value={a.raca} autocomplete="off" maxlength="60" placeholder="Sem raça definida" /><datalist id="{id}-r">{#each racas as r (r)}<option value={r}></option>{/each}</datalist></label>
  <div class="campo"><span id="{id}-s">Sexo</span><div class="ops" role="group" aria-labelledby="{id}-s">{#each SEXO as s (s.v)}<button type="button" class="pilula" aria-pressed={a.sexo === s.v} onclick={() => (a.sexo = a.sexo === s.v ? null : s.v)}>{s.t}</button>{/each}<button type="button" class="pilula" aria-pressed={a.castrado === true} onclick={() => (a.castrado = a.castrado ? null : true)}>{a.sexo === 'femea' ? 'Castrada' : 'Castrado'}</button></div></div>
</div>
<div class="dois">
  <div class="campo"><label for="{id}-q">Idade</label><div class="idade"><input id="{id}-q" class="entrada" inputmode="numeric" maxlength="4" bind:value={quanto} oninput={pelaIdade} autocomplete="off" aria-invalid={a.idadeRuim ? 'true' : undefined} aria-describedby={a.idadeRuim ? `${id}-r2` : undefined} />{#each ['anos', 'meses'] as const as v (v)}<button type="button" class="pilula" aria-pressed={em === v} onclick={() => { em = v; pelaIdade(); }}>{v}</button>{/each}</div>{#if a.idadeRuim}<small class="erro" role="alert" id="{id}-r2">{a.idadeRuim}</small>{/if}</div>
  <label class="campo"><span>Ou o dia em que nasceu</span><input class="entrada" type="date" max={sessao.hoje} bind:value={a.nascimento} oninput={() => { a.estimado = false; a.idadeRuim = quanto = ''; }} />{#if a.nascimento}<small class="apoio">{idadeCurta(a.nascimento, sessao.hoje)}{a.estimado ? ', pela idade contada' : ''}</small>{/if}</label>
</div>
{#if completo}
  <div class="dois">
    <label class="campo"><span>Pelagem</span><input class="entrada" bind:value={a.pelagem} maxlength="80" autocomplete="off" /></label>
    <label class="campo"><span>Microchip</span><input class="entrada" bind:value={a.microchip} inputmode="numeric" maxlength="20" autocomplete="off" /></label>
  </div>
{/if}

<style>
  .ops {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
    gap: 12px;
  }
  .idade {
    display: grid;
    grid-template-columns: minmax(48px, 1fr) auto auto;
    gap: 5px;
  }
  .campo label {
    font-size: 13px;
  }
  @media (max-width: 430px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
