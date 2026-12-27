<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { alta as alta1, diaCheio, diaFalado, horaDe, partes } from '../../nucleo/tempo';
  import type { Instante } from '../../nucleo/tipos';
  import { lista } from '../../nucleo/texto';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { especie } from '../dados';
  import type { Internado } from '../tipos';

  /** O box por dentro: anotar no cuidado, o que já foi feito e a alta. */
  interface Props { x: Internado; cuidado?: string; de?: Origem | undefined; onfecha: () => void; onmudou: () => void; onmuda: (de: Origem) => void }
  const { x, cuidado = '', de, onfecha, onmudou, onmuda }: Props = $props();
  type Feito = { id: string; cuidado_id: string; texto: string; quando: Instante; por: string; nota: string | null };
  let feitos = $state.raw<Feito[] | null>(null);
  // svelte-ignore state_referenced_locally
  let qual = $state(cuidado || (x.cuidados[0]?.id ?? ''));
  let nota = $state('');
  let alta = $state(false);
  let texto = $state('');
  let erro = $state('');
  let indo = $state(false);
  const edita = sessao.pode('EditarProntuario');
  /** Quem cuida do box marca o que fez: a enfermagem checa sem escrever no prontuário. */
  const cuida = edita || sessao.pode('ChecarInfusao');
  const cita = $derived(x.cuidados.find((c) => c.id === qual)?.alergia);
  /** Um por cuidado marcado: o toque repetido chega ao servidor como o mesmo. */
  let id = uuid7();
  const busca = (): Promise<void> => le<{ feitos?: Feito[] }>(`/internacao/${x.id}`).then((r) => void (feitos = [...(r.feitos ?? [])].sort((a, b) => b.quando.localeCompare(a.quando))), (e: unknown) => void ((feitos = []), (erro = recado(e))));
  onMount(() => void busca());
  const dias = $derived.by(() => {
    const m = new Map<string, Feito[]>();
    for (const f of feitos ?? []) {
      const d = partes(f.quando, sessao.fuso).dia;
      m.set(d, [...(m.get(d) ?? []), f]);
    }
    return [...m];
  });
  async function faz(f: () => Promise<unknown>, depois: () => void): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await f();
      onmudou();
      depois();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo="{x.paciente.nome}, {x.box}" sub="{especie(x.paciente.especie)}, de {x.paciente.tutor.nome}. Desde {diaCheio(partes(x.desde, sessao.fuso).dia)}, {horaDe(x.desde, sessao.fuso)}." {de} tipo="gaveta" largura={460} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if x.paciente.alergias?.length}<p class="alergia"><Icone nome="alerta" /><b>Alergia: {lista(x.paciente.alergias)}</b></p>{/if}
      {#if x.motivo}<p>{x.motivo}</p>{/if}
      <div class="linha quebra"><button class="bt" onclick={() => { rota.vai(`/pacientes/${x.paciente.id}`); fecha(); }}>Abrir a ficha</button>{#if x.paciente.tutor.telefone}<a class="bt" href="tel:{x.paciente.tutor.telefone}">Ligar para {x.paciente.tutor.nome.split(' ')[0]}</a>{/if}{#if edita}<button class="bt" onclick={(e) => onmuda(de ?? origemDe(e))}>Mudar box e cuidados</button><button class="bt" aria-expanded={alta} onclick={() => (alta = !alta)}>Dar alta</button>{/if}</div>
      {#if alta}
        <form class="pilha caixa surge" onsubmit={(e) => { e.preventDefault(); void faz(() => pede('POST', `/internacao/${x.id}/alta`, { versao: x.versao, nota: texto.trim() }), () => { fecha(); avisos.mostra(`${x.paciente.nome} teve alta. ${x.box} está livre`); }); }}>
          <label class="campo"><span>Como sai, e o que o tutor precisa saber</span><textarea class="entrada" rows="3" bind:value={texto} maxlength="4000"></textarea></label><button class="bt tinta" disabled={indo}>Dar alta a {x.paciente.nome}</button></form>
      {:else if cuida && x.cuidados.length}
        <form class="pilha caixa" onsubmit={(e) => { e.preventDefault(); void faz(() => pede('POST', `/internacao/${x.id}/cuidados/${qual}/fiz`, { id, nota: nota.trim() || null }, { repete: true }), () => { id = uuid7(); nota = ''; qual = ''; void busca(); }); }}>
          <div class="linha quebra" role="group" aria-label="O que foi feito">{#each x.cuidados as c (c.id)}<button type="button" class="pilula" aria-pressed={qual === c.id} onclick={() => { if (qual !== c.id) id = uuid7(); qual = c.id; }}>{c.texto}, a cada {c.a_cada_h} h</button>{/each}</div>
          {#if cita}<p class="alergia" role="status"><span><b>{x.paciente.nome} tem alergia a {lista(cita)}, e este cuidado cita.</b> Confira com quem prescreveu antes de dar.</span></p>{/if}
          <div class="linha"><input class="entrada cresce" data-foco bind:value={nota} maxlength="500" placeholder="O que viu ou mediu" aria-label="Anotação do cuidado" /><button class="bt tinta" disabled={indo || !qual}>{cita ? 'Fiz, conferi a alergia' : 'Fiz'}</button></div></form>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !feitos}<Osso n={5} alto={34} />{:else if !feitos.length}<p class="apoio">O que for feito aparece aqui, com hora e nome.</p>
      {:else}{#each dias as [d, l] (d)}<section><h3>{alta1(diaFalado(d, sessao.hoje))}</h3>{#each l as f (f.id)}<p class="f"><time>{horaDe(f.quando, sessao.fuso)}</time><span><b>{f.texto}</b>{f.nota ? `. ${f.nota}` : ''}<small>{f.por}</small></span></p>{/each}</section>{/each}{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .caixa {
    padding: 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .alergia {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--critico-suave);
    color: var(--critico);
  }
  .quebra {
    gap: 6px;
  }
  h3 {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .f {
    display: grid;
    grid-template-columns: 52px minmax(0, 1fr);
    padding: 7px 0;
    border-bottom: 1px solid var(--linha);
  }
  time {
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  small {
    margin-left: 8px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
</style>
