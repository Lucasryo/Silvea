<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { zap } from './abertura';
  import { mensagemDe, paradaDe, respostasDe } from './recado';
  import { MARCOS, ORDEM_MARCOS, paradaEm, type Implantacao } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { posso } from './posso.svelte';
  import { telefone } from './sistema';

  /**
   * Quem está chegando, cada uma no ponto do caminho onde parou. Lida de lado, a linha conta uma clínica;
   * lida de cima para baixo, a coluna mostra em que passo a chegada costuma travar.
   */
  type Item = Implantacao['itens'][number];
  const { onclinica }: { onclinica: (id: Id) => void } = $props();
  const f = new Fonte<Implantacao>(() => '/plataforma/implantacao');
  const gente = new Fonte<{ itens: { id: Id; nome: string; ativo: boolean }[] }>(() => '/plataforma/equipe');
  const eu = new Fonte<{ nome: string }>(() => '/plataforma/eu');
  onMount(() => void Promise.all([f.olha(), gente.olha(), eu.olha()]));
  let so = $state('');
  let pop = $state.raw<{ id: Id; de: Origem } | null>(null);
  /** A mensagem nasce pronta, e quem lê, ajusta e manda é gente. */
  let recadoA = $state.raw<{ id: Id; de: Origem } | null>(null);
  let texto = $state('');
  let indo = $state(false);
  const manda = $derived(posso('clientes'));
  const ha = (x: Item): number => x.dentro?.parada_dias ?? x.dias;
  /** Quem está parada há mais tempo vem primeiro. */
  const todas = $derived([...(f.v?.itens ?? [])].sort((a, b) => ha(b) - ha(a)));
  const paraQuem = $derived(todas.find((x) => x.clinica.id === recadoA?.id));
  const vistas = $derived(todas.filter((x) => !so || x.etapa === so));
  const param = (m: string): number => todas.filter((x) => paradaEm(x.feito, x.dentro?.recebe) === m).length;
  const pior = $derived(Math.max(0, ...ORDEM_MARCOS.map(param)));
  const aberta = $derived(todas.find((x) => x.clinica.id === pop?.id));
  const etapa = (id: string): string => f.v?.etapas.find((e) => e.id === id)?.nome ?? '';
  async function muda(x: Item, m: { etapa?: string; quem?: Id | null }, disse: string, volta?: typeof m): Promise<void> {
    indo = true;
    try {
      const n = await pede<Partial<Item> | undefined>('PATCH', `/plataforma/implantacao/${x.clinica.id}`, { versao: x.versao, ...m }, { repete: false });
      await f.olha();
      const agora = todas.find((y) => y.clinica.id === x.clinica.id) ?? { ...x, ...n };
      avisos.mostra(disse, volta ? () => void muda(agora as Item, volta, 'Voltou como estava.') : undefined);
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await f.olha();
    }
    indo = false;
  }
</script>

<Faixa><div class="linha etapas" role="group" aria-label="Etapa"><button class="pilula" aria-pressed={!so} onclick={() => (so = '')}>Todas, {todas.length}</button>{#each f.v?.etapas ?? [] as e (e.id)}{const n = $derived(todas.filter((x) => x.etapa === e.id).length)}<button class="pilula" aria-pressed={so === e.id} disabled={!n} onclick={() => (so = so === e.id ? '' : e.id)}>{e.nome}{n ? `, ${n}` : ''}</button>{/each}</div></Faixa>
<div class="pagina-p">
  <Espera {f} n={5} />
  {#if f.v && !todas.length}<Vazio titulo="Ninguém chegando agora" texto="A clínica criada aparece aqui, com o que já fez e o que falta, até receber o primeiro pagamento.">{#if manda}<a class="bt tinta" href="#clinicas/nova">Criar clínica</a>{/if}</Vazio>
  {:else if f.v}
    <div class="trilha">
      <div class="linha-t alto" aria-hidden="true"><span>Clínica</span><div class="marcos">{#each ORDEM_MARCOS as m (m)}{const n = $derived(param(m))}<span class={{ pior: n && n === pior && pior > 1 }}>{MARCOS[m]}<small>{n ? plural(n, 'parada', 'paradas') : ''}</small></span>{/each}</div><span class="trava">O que trava</span></div>
      <ul>{#each vistas as x, i (x.clinica.id)}{const p = $derived(paradaEm(x.feito, x.dentro?.recebe))}
        <li class="linha-t sobe" style:--i={i}>
          <span class="quem"><button class="nome dedo" onclick={() => onclinica(x.clinica.id)}>{x.clinica.nome}</button><small>{respostasDe(x) || `${x.dias ? plural(x.dias, 'dia', 'dias') : 'Chegou hoje'}, ${etapa(x.etapa).toLowerCase()}`}</small></span>
          <div class="marcos" role="img" aria-label={ORDEM_MARCOS.map((m) => `${MARCOS[m]}: ${x.feito[m] ? 'feito' : m === p ? 'parou aqui' : 'falta'}`).join(', ')}>{#each ORDEM_MARCOS as m, k (m)}<span class={['ponto', { feito: x.feito[m], aqui: m === p, liga: k > 0, veio: k > 0 && x.feito[ORDEM_MARCOS[k - 1]!] && (x.feito[m] || m === p) }]}><i></i><em>{MARCOS[m]}</em></span>{/each}</div>
          <span class={['trava', { parou: (x.dentro?.parada_dias ?? 0) >= 2 }]}><b>{paradaDe(x) || (x.trava ?? (p ? 'Andando' : 'Tudo feito'))}</b><small>{x.quem ? `Com ${x.quem.nome}` : 'Sem ninguém cuidando'}{x.telefone ? `. ${telefone(x.telefone)}` : ''}</small></span>
          {#if manda}<span class="gestos"><button class="bt" onclick={(e) => { texto = mensagemDe(x, eu.v?.nome ?? ''); recadoA = { id: x.clinica.id, de: origemDe(e) }; }}>Mensagem</button><button class="bt solto" onclick={(e) => (pop = { id: x.clinica.id, de: origemDe(e) })}>Mudar</button></span>{/if}
        </li>{/each}</ul>
    </div>
  {/if}
</div>
{#if recadoA && paraQuem}{const x = $derived(paraQuem!)}<Pop capa="celular" titulo="Mensagem para {x.responsavel}" sub={[x.clinica.nome, x.telefone ? telefone(x.telefone) : 'sem telefone no contrato: escolha o contato no WhatsApp'].join(', ')} de={recadoA.de} tipo="centro" largura={460} onfecha={() => (recadoA = null)}>{#snippet children(fecha)}
  <div class="pilha"><label class="campo"><span>Leia e ajuste antes de mandar</span><textarea class="entrada" rows="6" maxlength="1000" data-foco bind:value={texto}></textarea></label>
  <a class="bt tinta todo" href={zap(texto, x.telefone ?? undefined)} target="_blank" rel="noopener" onclick={fecha}>Abrir no WhatsApp</a></div>{/snippet}</Pop>{/if}
{#if pop && aberta}{const x = $derived(aberta!)}<Pop titulo={x.clinica.nome} sub={x.trava ?? ''} de={pop.de} largura={360} onfecha={() => (pop = null)}>{#snippet children(fecha)}
  <div class="pilha">
    <div class="campo"><span>Em que etapa está</span><div class="lista">{#each f.v!.etapas as e, i (e.id)}<button aria-pressed={e.id === x.etapa} data-foco={e.id === x.etapa || undefined} disabled={indo} onclick={() => { fecha(); if (e.id !== x.etapa) void muda(x, { etapa: e.id }, `${x.clinica.nome} está em ${e.nome.toLowerCase()}.`, { etapa: x.etapa }); }}><span class="n">{i + 1}</span>{e.nome}</button>{/each}</div></div>
    <div class="campo"><span>Quem cuida</span><div class="lista">{#each (gente.v?.itens ?? []).filter((g) => g.ativo) as g (g.id)}<button aria-pressed={g.id === x.quem?.id} disabled={indo} onclick={() => { fecha(); void muda(x, { quem: g.id === x.quem?.id ? null : g.id }, g.id === x.quem?.id ? 'Ficou sem ninguém cuidando.' : `${g.nome} cuida da ${x.clinica.nome}.`, { quem: x.quem?.id ?? null }); }}>{g.nome}</button>{/each}</div></div>
  </div>{/snippet}</Pop>{/if}

<style>
  .etapas {
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .etapas .pilula {
    flex: none;
    white-space: nowrap;
  }
  .trilha {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .linha-t {
    display: grid;
    grid-template-columns: minmax(150px, 1fr) minmax(420px, 2.4fr) minmax(190px, 1.3fr) 118px;
    align-items: center;
    gap: 18px;
    min-height: 74px;
    padding: 10px 16px;
  }
  .alto {
    min-height: 48px;
    padding-block: 6px;
    background: var(--nevoa);
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 550;
  }
  li {
    border-top: 1px solid var(--linha);
  }
  .marcos {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    text-align: center;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .alto small {
    min-height: 18px;
    font-size: 12px;
  }
  .pior small {
    color: var(--atencao);
    font-weight: 600;
  }
  .nome {
    font-weight: 600;
  }
  .nome:hover {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  .ponto {
    position: relative;
    display: grid;
    place-items: center;
    height: 24px;
  }
  .ponto i {
    z-index: 1;
    width: 11px;
    height: 11px;
    border: 2px solid var(--linha-forte);
    border-radius: 50%;
    background: #fff;
  }
  .ponto em {
    display: none;
  }
  .liga::before {
    content: '';
    position: absolute;
    right: 50%;
    top: 11px;
    width: 100%;
    height: 2px;
    background: var(--linha-forte);
  }
  .veio::before {
    background: var(--cor);
  }
  .feito i {
    border-color: var(--cor);
    background: var(--cor);
  }
  .aqui i {
    width: 17px;
    height: 17px;
    border: 3px solid var(--tinta);
  }
  .trava b {
    font-weight: 500;
  }
  .parou b {
    color: var(--atencao);
    font-weight: 600;
  }
  .gestos {
    display: grid;
    gap: 4px;
  }
  textarea {
    height: auto;
    padding-block: 10px;
    line-height: 1.5;
    resize: vertical;
  }
  .lista {
    display: grid;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    overflow: hidden;
  }
  .lista button {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    padding: 6px 12px;
  }
  .lista button + button {
    border-top: 1px solid var(--linha);
  }
  .lista button:hover {
    background: var(--nevoa);
  }
  .lista [aria-pressed='true'] {
    background: var(--suave);
    font-weight: 600;
  }
  .n {
    width: 14px;
    color: var(--tinta-3);
  }
  @media (max-width: 1100px) {
    .alto {
      display: none;
    }
    li:first-child {
      border-top: 0;
    }
    .linha-t {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 12px;
      padding-block: 14px;
    }
    .marcos {
      grid-area: 2 / 1 / 3 / 3;
    }
    .linha-t .trava {
      grid-area: 3 / 1 / 4 / 3;
    }
    .ponto {
      height: auto;
      align-content: start;
      gap: 5px;
    }
    .ponto i {
      margin: 4px 0;
    }
    .aqui i {
      margin: 1px 0;
    }
    .ponto em {
      display: block;
      color: var(--tinta-2);
      font-size: 11px;
      font-style: normal;
    }
    .aqui em {
      color: var(--tinta);
      font-weight: 600;
    }
  }
  /* Seis palavras não cabem lado a lado: fica a da etapa de agora. */
  @media (max-width: 360px) {
    .ponto:not(.aqui) em {
      display: none;
    }
  }
</style>
