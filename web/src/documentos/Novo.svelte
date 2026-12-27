<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { untrack } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, horaDe } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso, Documento, ModeloDocumento } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { fichas } from '../pecas/fichas.svelte';
  import Icone from '../pecas/Icone.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Folha from './Folha.svelte';
  import Folhinha from './Folhinha.svelte';
  import Mesa from './Mesa.svelte';
  import Fonte from './Fonte.svelte';
  import { areaDaFolha, clinico, grupos, pedeQuanto } from './texto';

  /**
   * A folha já aparece com o que se sabe da pessoa, e muda conforme o modelo que se olha.
   * Escolhidos os dois, o documento nasce: não há botão de continuar.
   */
  interface Props { modelos: ModeloDocumento[] | null; hoje: Compromisso[]; criando: boolean; erro: string; oncria: (p: { id: string; nome: string }, m: ModeloDocumento) => void }
  const { modelos, hoje, criando, erro, oncria }: Props = $props();
  const l = $derived(modelos && grupos(modelos, sessao.areas, sessao.sistemas!.SISTEMAS));
  const doEndereco = rota.parametros;
  let quem = $state.raw<{ id: string; nome: string } | null>(null);
  let escolhido = $state(doEndereco.get('modelo'));
  let olhado = $state<string | null>(null);
  const m = $derived(modelos?.find((x) => x.id === (olhado ?? escolhido)) ?? l?.[0]?.itens[0]);

  // Veio de outra tela já sabendo para quem é.
  untrack(() => {
    const id = doEndereco.get('paciente');
    if (!id) return;
    const c = hoje.find((x) => x.paciente.id === id);
    if (c) quem = c.paciente;
    else void fichas.traz(id).then((p) => (quem ??= { id, nome: p.nome_social ?? p.nome }), () => {});
  });
  $effect(() => {
    if (quem && sessao.pode('VerFichaPaciente')) fichas.busca(quem.id);
  });
  const ficha = $derived(quem ? fichas.de(quem.id) : undefined);
  const visita = $derived(quem ? hoje.find((c) => c.paciente.id === quem!.id) : undefined);
  const eu = $derived(agenda.profissionais.find((p) => p.id === (sessao.eu?.usuario.profissional_id ?? visita?.profissional_id)));
  /** O mesmo que o servidor vai preencher, com o que a tela já tem. O que faltar aqui aparece quando o documento nascer. */
  const sozinhos = $derived.by((): Record<string, string> => {
    const h = (q: string | null | undefined): string | undefined => (q ? horaDe(q, sessao.fuso) : undefined);
    const v: Record<string, string | null | undefined> = {
      'nome do paciente': ficha?.nome ?? quem?.nome,
      'nome do animal': ficha?.nome ?? quem?.nome,
      'nome social': ficha?.nome_social,
      nascimento: ficha?.nascimento && diaCheio(ficha.nascimento),
      cpf: ficha?.cpf?.replace(/^(\d{3})(\d{3})(\d{3})(\d{2})$/, '$1.$2.$3-$4'),
      data: diaCheio(sessao.hoje),
      'hora de chegada': h(visita?.chegou_em),
      'hora de saida': h(visita?.terminou_em),
      profissional: eu?.nome,
      clinica: sessao.clinica?.nome,
    };
    return Object.fromEntries(Object.entries(v).filter((x): x is [string, string] => Boolean(x[1])));
  });
  const previa = $derived.by((): Documento | null => {
    if (!m) return null;
    const p = clinico(m) ? eu : undefined;
    return {
      id: '', tipo: m.tipo, titulo: m.nome, assina: m.assina, situacao: 'rascunho', por: sessao.eu?.usuario.nome ?? '', visto_em: null, paciente_assinou_em: null,
      paciente: { id: quem?.id ?? '', nome: quem?.nome ?? pal.Um, nome_social: null }, profissional: p ? { id: p.id, nome: p.nome, conselho: null } : null,
      atendimento_id: null, modelo_id: m.id, base: m.texto, campos: {}, faltam: [], texto: '', emitido_em: null, resumo_hash: null, paciente_assinatura: null,
      cancelado_em: null, cancelado_motivo: null, link: null, criado_em: '', versao: 0,
    };
  });
  function pessoa(p: { id: string; nome: string }): void {
    quem = p;
    const x = modelos?.find((y) => y.id === escolhido);
    if (x) oncria(p, x);
  }
  function modelo(x: ModeloDocumento): void {
    escolhido = x.id;
    if (quem) oncria(quem, x);
  }
  function anda(e: KeyboardEvent & { currentTarget: HTMLElement }): void {
    const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!d) return;
    e.preventDefault();
    const l = [...e.currentTarget.querySelectorAll<HTMLElement>('button')];
    l[(l.indexOf(document.activeElement as HTMLElement) + d + l.length) % l.length]?.focus();
  }
  /** Sem pessoa escolhida, o cursor já espera no nome. No dedo, não: o teclado taparia os atalhos. */
  const mira = (no: HTMLElement): void => {
    if (matchMedia('(hover: hover)').matches) no.querySelector<HTMLElement>('[data-foco]')?.focus();
  };
  const falta = $derived(m ? m.perguntas.length : 0);
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && !e.defaultPrevented && !document.querySelector('dialog[open]')) rota.vai('/documentos'); }} />
<Mesa soLado>
  {#snippet folha()}
    {#if previa}{#key previa.modelo_id}<div class="troca"><Folha d={previa} clinica={sessao.clinica!} base={previa.base} titulo={previa.titulo} {sozinhos} area={areaDaFolha(m, sessao.areas)} /></div>{/key}{:else}<Osso n={6} />{/if}
  {/snippet}
  {#snippet lado()}
    <div><button class="bt solto volta" onclick={() => rota.vai('/documentos')}><Icone nome="esq" />Documentos</button><h1>Documento novo</h1></div>
    <section class="bandeja" aria-labelledby="t-quem">
      <header><h2 id="t-quem" class="cresce">Para quem</h2>{#if quem}<button class="bt solto" onclick={() => (quem = null)}>Trocar</button>{/if}</header>
      <div class="miolo" {@attach mira}>
        {#if quem}
          <p class="linha sobe"><Rosto nome={quem.nome} t={36} /><b class="cresce corta">{quem.nome}</b></p>
        {:else}
          <AchaPaciente rotulo={pal.Um} foco escolhido={null} onescolhe={(p) => p && pessoa({ id: p.id, nome: p.nome_social ?? p.nome })} />
          {#if hoje.length}<div class="gente">{#each hoje.slice(0, 4) as c, i (c.id)}<button class="linha sobe" style:--i={i} disabled={criando} onclick={() => pessoa(c.paciente)}><Rosto nome={c.paciente.nome} t={30} /><span class="cresce corta">{c.paciente.nome}</span><small>{c.situacao === 'atendimento' ? 'Agora' : horaDe(c.inicio, sessao.fuso)}</small></button>{/each}</div>{/if}
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      </div>
    </section>
    <section class="bandeja" aria-labelledby="t-modelo">
      <header><h2 id="t-modelo" class="cresce">Modelo</h2><small role="status">{criando ? 'Abrindo a folha' : quem || !escolhido ? 'Os mais usados primeiro' : `Agora escolha ${pal.bicho ? 'o animal' : 'a pessoa'}`}</small></header>
      {#if modelos}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <ul class="miolo" onkeydown={anda} onpointerleave={() => (olhado = null)}>
          {#each l ?? [] as g (g.nome)}
            {#if g.nome}<li class="grupo"><h3>{g.nome}</h3></li>{/if}
            {#each g.itens as x (x.id)}
              <li><button class={['mod', { vez: x.id === m?.id }]} aria-pressed={x.id === escolhido} disabled={criando} onclick={() => modelo(x)} onpointerenter={() => (olhado = x.id)} onfocus={() => (olhado = x.id)}><Folhinha texto={x.texto} /><span class="cresce"><b>{x.nome}</b><small>{pedeQuanto(x)}</small></span></button></li>
            {/each}
          {:else}<li class="apoio">Aqui, quem atende é que faz os documentos.</li>{/each}
        </ul>
        {#if l?.length && !sessao.pode('Prescrever')}<p class="miudo miolo">Termo de consentimento e atestado levam a assinatura de quem atende, e quem faz é a própria pessoa.</p>{/if}
      {:else}<Osso n={3} />{/if}
    </section>
    {#if m}<div class="so-larga"><Fonte de={[m]} /></div>{/if}
    {#if m && quem}<p class="miudo so-larga">{falta ? `Você só responde ${plural(falta, 'lacuna', 'lacunas')}. O resto já está na folha.` : 'Tudo se preenche sozinho.'}</p>{/if}
  {/snippet}
</Mesa>

<style>
  .volta {
    margin-left: -14px;
    padding-inline: 12px;
  }
  h1 {
    font-size: 20px;
  }
  h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .troca {
    animation: troca 260ms var(--curva);
  }
  @keyframes troca {
    from {
      opacity: 0.35;
      transform: translateY(6px);
    }
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .gente {
    display: grid;
    margin: 10px -8px -6px;
  }
  .gente button {
    min-height: max(42px, var(--alvo));
    padding: 4px 8px;
    border-radius: var(--r);
    text-align: left;
  }
  .gente button:hover {
    background: var(--nevoa);
  }
  ul.miolo {
    padding: 5px;
  }
  .grupo {
    padding: 10px 8px 4px;
  }
  h3 {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .mod {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 60px;
    padding: 5px 8px;
    border-radius: var(--r);
    text-align: left;
    transition: background-color 140ms;
  }
  .mod b,
  .mod small {
    display: block;
    line-height: 1.35;
  }
  .vez {
    background: var(--suave);
  }
  @media (max-width: 1000px) {
    .vez {
      background: none;
    }
    .mod:active,
    .mod[aria-pressed='true'] {
      background: var(--suave);
    }
    .so-larga {
      display: none;
    }
  }
</style>
