<script lang="ts">
  import { agenda } from '../../agenda/estado.svelte';
  import { pede, recado } from '../../nucleo/api';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { hora, instante, partes } from '../../nucleo/tempo';
  import type { Id, Instante } from '../../nucleo/tipos';
  import Icone from '../../pecas/Icone.svelte';
  import { PAPEIS, type Cirurgia, type DaEquipe, type PapelNaSala } from './regra';

  /** O que se sabe antes: o procedimento, a hora, o jejum, o risco dito por quem anestesia e quem vai estar na sala. */
  interface Props { paciente: { id: Id; nome: string }; atendimento?: Id | null; c?: Cirurgia; onpronto: (c: Cirurgia) => void }
  const { paciente, atendimento = null, c, onpronto }: Props = $props();
  const id = uuid7();
  const eu = $props.id();
  const manda = sessao.pode('EditarProntuario');
  const paraCampo = (q: Instante | null | undefined): string => { if (!q) return ''; const p = partes(q, sessao.fuso); return `${p.dia}T${hora(p.min)}`; };
  const doCampo = (t: string): Instante | null => (t ? instante(t.slice(0, 10), Number(t.slice(11, 13)) * 60 + Number(t.slice(14, 16)), sessao.fuso) : null);
  const minha = sessao.eu?.usuario.profissional_id ? agenda.prof(sessao.eu.usuario.profissional_id)?.nome ?? sessao.eu.usuario.nome : '';
  // svelte-ignore state_referenced_locally
  let v = $state({ procedimento: c?.procedimento ?? '', marcada: paraCampo(c?.marcada_para), jejum: paraCampo(c?.jejum_desde), risco: c?.risco ?? null as number | null });
  // svelte-ignore state_referenced_locally
  let equipe = $state<(DaEquipe & { k: string })[]>((c?.equipe.length ? c.equipe : [{ papel: 'cirurgia' as PapelNaSala, nome: c ? '' : minha }, { papel: 'anestesia' as PapelNaSala, nome: '' }]).map((p) => ({ ...p, k: uuid7() })));
  let erro = $state('');
  let indo = $state(false);
  const horasAtras = (h: number): string => paraCampo(new Date(Math.floor(sessao.agora / 60_000) * 60_000 - h * 3_600_000).toISOString());
  const gente = $derived([...new Set(agenda.profissionais.map((p) => p.nome))]);
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (v.procedimento.trim().length < 2) return void (erro = 'Escreva o procedimento.');
    indo = true;
    erro = '';
    const daSala = { jejum_desde: doCampo(v.jejum), equipe: equipe.filter((p) => p.nome.trim()).map((p) => ({ papel: p.papel, nome: p.nome.trim() })) };
    const deQuemOpera = { procedimento: v.procedimento.trim(), marcada_para: doCampo(v.marcada), risco: v.risco };
    try {
      onpronto(c
        ? await pede<Cirurgia>('PATCH', `/cirurgias/${c.id}`, { versao: c.versao, ...daSala, ...(manda && deQuemOpera) })
        : await pede<Cirurgia>('POST', `/pacientes/${paciente.id}/cirurgias`, { id, atendimento_id: atendimento, ...daSala, ...deQuemOpera }, { repete: true }));
    } catch (x) {
      erro = recado(x);
      indo = false;
    }
  }
</script>

<form class="pilha" onsubmit={guarda}>
  {#if manda}
    <label class="campo"><span>Procedimento</span><input class="entrada" data-foco bind:value={v.procedimento} maxlength="200" autocomplete="off" /></label>
    <label class="campo"><span>Marcada para</span><input class="entrada hora" type="datetime-local" bind:value={v.marcada} /></label>
  {/if}
  <div class="campo"><label for="{eu}-j">Jejum desde</label>
    <div class="linha quebra"><input id="{eu}-j" class="entrada hora" type="datetime-local" max={paraCampo(new Date(sessao.agora).toISOString())} bind:value={v.jejum} />{#each [6, 8, 12] as h (h)}<button type="button" class="pilula" onclick={() => (v.jejum = horasAtras(h))}>há {h} h</button>{/each}</div></div>
  {#if manda}
    <div class="campo"><span id="{eu}-r">Risco, ASA</span><div class="linha" role="radiogroup" aria-labelledby="{eu}-r">{#each [1, 2, 3, 4, 5] as n (n)}<button type="button" class="pilula cresce" role="radio" aria-checked={v.risco === n} onclick={() => (v.risco = v.risco === n ? null : n)}>{n}</button>{/each}</div><small class="apoio">Quem diz é quem anestesia.</small></div>
  {/if}
  <fieldset class="campo"><legend>Na sala</legend>
    {#each equipe as p, i (p.k)}<div class="linha gente"><select class="entrada papel" bind:value={p.papel} aria-label="O que faz">{#each PAPEIS as x (x.v)}<option value={x.v}>{x.t}</option>{/each}</select><input class="entrada cresce" list="{eu}-g" bind:value={p.nome} maxlength="120" autocomplete="off" aria-label="Nome" placeholder="Nome" /><button type="button" class="bt so solto" aria-label="Tirar da equipe" onclick={() => equipe.splice(i, 1)}><Icone nome="x" /></button></div>{/each}
    <datalist id="{eu}-g">{#each gente as g (g)}<option value={g}></option>{/each}</datalist>
    {#if equipe.length < 20}<button type="button" class="bt solto mais" onclick={() => equipe.push({ papel: 'auxiliar', nome: '', k: uuid7() })}>Mais alguém</button>{/if}
  </fieldset>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class="bt tinta todo" disabled={indo}>{c ? 'Guardar' : 'Preparar'}</button>
</form>

<style>
  .hora {
    width: 220px;
  }
  .papel {
    width: 148px;
  }
  @media (max-width: 480px) {
    .papel {
      width: 112px;
    }
  }
  .gente {
    gap: 6px;
  }
  .gente .cresce {
    min-width: 0;
  }
  legend,
  .campo > label {
    margin-bottom: 6px;
    padding: 0;
    font-size: 13px;
    font-weight: 550;
  }
  .campo > label {
    margin: 0;
  }
  .mais {
    justify-self: start;
    margin-left: -12px;
  }
</style>
