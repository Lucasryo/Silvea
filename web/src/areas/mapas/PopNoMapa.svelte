<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import Segmento from '../../pecas/Segmento.svelte';
  import { faltaOuFaz } from '../tempo';
  import { GRAUS, grauDe, nomeDo, type Achado, type Mapa, type Opcao } from './regra';

  /** Um achado num lugar do desenho: o que é, o quanto, o que se combinou, e o dia em que resolveu. */
  interface Props {
    mapa: Mapa; paciente: Id; atendimento: Id | null; a: Achado | null; lugar: string; onde: string; tipos: Opcao[]; tipo?: string | null;
    /** Como se diz que passou: "Resolvido", "Melhorou". */
    passou: string; combina: string; edita: boolean; de: Origem; onfecha: () => void; onpronto: (a: Achado) => void;
  }
  const { mapa, paciente, atendimento, a, lugar, onde, tipos, tipo: vindo = null, passou, combina, edita, de, onfecha, onpronto }: Props = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let tipo = $state<string | null>(a?.tipo ?? vindo);
  // svelte-ignore state_referenced_locally
  let grau = $state<string>(a?.grau ? String(a.grau) : '');
  // svelte-ignore state_referenced_locally
  let nota = $state(a?.nota ?? '');
  // svelte-ignore state_referenced_locally
  let faz = $state(a?.combinado ?? tipos.find((t) => t.v === vindo)?.faz ?? '');
  let erro = $state('');
  let indo = $state(false);
  // svelte-ignore state_referenced_locally
  let mexe = $state(!a);
  const quando = (t: string): string => { const d = partes(t, sessao.fuso).dia; return `${diaCheio(d)}, ${faltaOuFaz(d, sessao.hoje)}`; };
  /** A sugestão troca com o tipo, até a pessoa escrever a dela. */
  function escolhe(t: Opcao): void {
    if (!faz.trim() || faz === tipos.find((x) => x.v === tipo)?.faz) faz = t.faz ?? '';
    tipo = t.v;
    erro = '';
  }
  async function manda(corpo: Record<string, unknown>, diz: string, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = a ? await pede<Achado>('PATCH', `/mapas/${mapa}/${a.id}`, { versao: a.versao, ...corpo }) : await pede<Achado>('POST', `/pacientes/${paciente}/mapas/${mapa}`, { id, atendimento_id: atendimento, lugar, ...corpo }, { repete: true });
      avisos.mostra(diz);
      onpronto(r);
      fecha();
    } catch (e) {
      erro = recado(e);
      indo = false;
    }
  }
  function guarda(e: SubmitEvent, fecha: () => void): void {
    e.preventDefault();
    if (!tipo) return void (erro = 'Escolha o que é.');
    if (tipo === 'outro' && !nota.trim()) return void (erro = 'Escreva o que é.');
    const novo = { combinado: faz.trim() || null };
    void manda(a && !a.pode_mudar ? novo : { tipo, grau: grau ? Number(grau) : null, nota: nota.trim() || null, ...novo }, a ? 'Guardado' : `Marcado em ${onde.toLowerCase()}`, fecha);
  }
</script>

<Pop titulo={a ? nomeDo(a, tipos) : 'Marcar aqui'} sub={onde} {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    {#if a && !mexe}
      <div class="pilha">
        {#if a.nota && a.tipo !== 'outro'}<p class="nota">{a.nota}</p>{/if}
        {#if a.combinado}<p class="faz"><small>{combina}</small>{a.combinado}</p>{/if}
        <ol>
          <li><b>{a.grau ? `Marcado como ${grauDe(a.grau)}` : 'Marcado'}</b><small>{quando(a.quando)}{a.por ? `, por ${a.por}` : ''}</small></li>
          {#if a.resolvido_em}<li class="cinza"><b>{passou}</b><small>{quando(a.resolvido_em)}</small></li>{:else}<li class="agora"><b>Aberto</b></li>{/if}
        </ol>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if edita}<div class="linha"><button class="bt cresce" onclick={() => (mexe = true)}>{a.pode_mudar ? 'Mudar' : 'Mudar o combinado'}</button>
            {#if a.situacao === 'aberto'}<button class="bt tinta cresce" disabled={indo} onclick={() => manda({ situacao: 'resolvido' }, passou, fecha)}>{passou}</button>
            {:else}<button class="bt cresce" disabled={indo} onclick={() => manda({ situacao: 'aberto' }, 'Aberto de novo', fecha)}>Abrir de novo</button>{/if}</div>{/if}
      </div>
    {:else}
      <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
        {#if !a || a.pode_mudar}
          <div class="tipos" role="radiogroup" aria-label="O que é">{#each tipos as t (t.v)}<button type="button" class="pilula" role="radio" aria-checked={tipo === t.v} onclick={() => escolhe(t)}>{t.t}</button>{/each}</div>
          <Segmento nome="O quanto" cheio opcoes={GRAUS} valor={grau as '1'} onmuda={(g) => (grau = grau === g ? '' : g)} />
          <label class="campo"><span>{tipo === 'outro' ? 'O que é' : 'O que você viu, se quiser'}</span><textarea class="entrada" rows="2" maxlength="1000" bind:value={nota}></textarea></label>
        {/if}
        <label class="campo"><span>{combina}</span><textarea class="entrada" rows="2" maxlength="300" bind:value={faz}></textarea></label>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={indo || !tipo}>{a ? 'Guardar' : 'Marcar'}</button>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  .tipos {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .nota,
  .faz {
    white-space: pre-line;
  }
  .faz {
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  li {
    position: relative;
    padding: 0 0 14px 22px;
  }
  li::before {
    content: '';
    position: absolute;
    top: 6px;
    left: 2px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--tinta-2);
  }
  li:not(:last-child)::after {
    content: '';
    position: absolute;
    top: 18px;
    bottom: -4px;
    left: 6px;
    width: 1px;
    background: var(--linha-forte);
  }
  li:last-child {
    padding-bottom: 0;
  }
  .cinza::before {
    background: var(--linha-forte);
  }
  .agora::before {
    background: var(--cor);
  }
  li b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
