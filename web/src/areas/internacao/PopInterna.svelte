<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { uuid7 } from '../../nucleo/id';
  import AchaPaciente from '../../pecas/AchaPaciente.svelte';
  import DeHoje from '../../pecas/DeHoje.svelte';
  import Rosto from '../../pecas/Rosto.svelte';
  import Icone from '../../pecas/Icone.svelte';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import type { Internado } from '../tipos';

  /** Internar ou mudar: quem, onde, por quê, e o que fazer de quantas em quantas horas. */
  interface Props { x?: Internado | null; box?: string; paciente?: { id: string; nome: string } | null; livres: string[]; de?: Origem | undefined; onfecha: () => void; onpronto: (x: Internado) => void }
  const { x = null, box: comeca = '', paciente = null, livres, de, onfecha, onpronto }: Props = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let quem = $state.raw<{ id: string; nome: string } | null>(x ? x.paciente : paciente);
  // svelte-ignore state_referenced_locally
  let box = $state(x?.box ?? comeca);
  // svelte-ignore state_referenced_locally
  let motivo = $state(x?.motivo ?? '');
  // svelte-ignore state_referenced_locally
  let cuidados = $state<{ id?: string; k: string; texto: string; h: number }[]>(x?.cuidados.map((c) => ({ id: c.id, k: c.id, texto: c.texto, h: c.a_cada_h })) ?? []);
  let texto = $state('');
  let h = $state(8);
  let erro = $state('');
  let indo = $state(false);
  const HORAS = [1, 2, 3, 4, 6, 8, 12, 24];
  const COSTUMA = ['Temperatura', 'Olhar o soro', 'Água', 'Comida', 'Remédio da receita', 'Curativo', 'Levar para fora'];
  function poe(t = texto): void {
    if (!t.trim()) return;
    cuidados.push({ k: uuid7(), texto: t.trim(), h });
    texto = '';
  }
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    poe();
    if (!quem) return void (erro = 'Escolha o animal.');
    if (!box.trim()) return void (erro = 'Em qual box?');
    indo = true;
    erro = '';
    try {
      const l = cuidados.filter((c) => c.texto.trim()).map((c) => ({ ...(c.id && { id: c.id }), texto: c.texto.trim(), a_cada_h: c.h }));
      const r = x ? await pede<Internado>('PATCH', `/internacao/${x.id}`, { versao: x.versao, box: box.trim(), motivo: motivo.trim(), cuidados: l }) : await pede<Internado>('POST', '/internacao', { id, paciente_id: quem.id, box: box.trim(), motivo: motivo.trim(), cuidados: l }, { repete: true });
      fecha();
      onpronto(r);
    } catch (y) {
      erro = recado(y);
    }
    indo = false;
  }
</script>

<Pop capa={x ? undefined : 'paciente'} titulo={x ? `${x.paciente.nome}, ${x.box}` : 'Internar'} {de} tipo="gaveta" largura={480} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      {#if !x && !paciente}
        {#if quem}<p class="linha sobe"><Rosto nome={quem.nome} t={36} /><b class="cresce corta">{quem.nome}</b><button type="button" class="bt solto" onclick={() => (quem = null)}>Trocar</button></p>
        {:else}<AchaPaciente escolhido={null} onescolhe={(p) => (quem = p && { id: p.id, nome: p.nome_social ?? p.nome })} foco /><DeHoje limite={3} onescolhe={(p) => (quem = p)} />{/if}
      {/if}
      <div class="campo"><label for="box-{id}">Box</label><input id="box-{id}" class="entrada" bind:value={box} maxlength="40" autocomplete="off" />
        {#if livres.length}<div class="linha quebra">{#each livres as b (b)}<button type="button" class="pilula" aria-pressed={box === b} onclick={() => (box = b)}>{b}</button>{/each}</div>{/if}</div>
      <label class="campo"><span>Por que fica</span><textarea class="entrada" rows="2" bind:value={motivo} maxlength="500"></textarea></label>
      <fieldset>
        <legend>Cuidados</legend>
        {#each cuidados as c (c.k)}<div class="c"><input class="entrada" bind:value={c.texto} aria-label="Cuidado" maxlength="200" /><select class="entrada" bind:value={c.h} aria-label="De quantas em quantas horas">{#each [...new Set([...HORAS, c.h])].sort((a, b) => a - b) as n (n)}<option value={n}>a cada {n} h</option>{/each}</select><button type="button" class="bt so solto" aria-label="Tirar {c.texto}" title="Tirar" onclick={() => (cuidados = cuidados.filter((q) => q.k !== c.k))}><Icone nome="x" /></button></div>{/each}
        <div class="c"><input class="entrada" bind:value={texto} placeholder="O que fazer" aria-label="Novo cuidado" maxlength="200" onkeydown={(e) => { if (e.key === 'Enter' && texto.trim()) { e.preventDefault(); poe(); } }} /><select class="entrada" bind:value={h} aria-label="De quantas em quantas horas">{#each HORAS as n (n)}<option value={n}>a cada {n} h</option>{/each}</select><button type="button" class="bt solto" disabled={!texto.trim()} onclick={() => poe()}>Pôr</button></div>
        <div class="linha quebra">{#each COSTUMA.filter((t) => !cuidados.some((c) => c.texto === t)) as t (t)}<button type="button" class="pilula" onclick={() => poe(t)}>{t}</button>{/each}</div>
      </fieldset>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>{x ? 'Guardar' : 'Internar'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  fieldset {
    display: grid;
    gap: 8px;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 6px;
    font-weight: 500;
  }
  .campo label {
    font-weight: 500;
  }
  .c {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 128px 48px;
    gap: 6px;
    align-items: center;
  }
  .quebra {
    gap: 6px;
  }
</style>
