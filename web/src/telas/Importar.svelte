<script lang="ts">
  import { onMount } from 'svelte';
  import Topo from '../config/Topo.svelte';
  import Uma from '../importar/Uma.svelte';
  import { dizPasso, quantos, type Importacao, type Resumo, type TipoPlanilha } from '../importar/regra';
  import { busca as q, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { envia, guardaNoAparelho, pega, tamanho } from '../nucleo/envio';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, partes } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** A porta de entrada e a de saída dos dados. O que entra se confere antes e se desfaz depois; o que sai é tudo. */
  let l = $state.raw<Resumo[]>([]);
  let erro = $state('');
  let sobre = $state<TipoPlanilha | ''>('');
  let indo = $state.raw<{ tipo: TipoPlanilha; andou: number } | null>(null);
  let leva = $state.raw<Origem | null>(null);
  let campo = $state<HTMLInputElement>();
  let qual: TipoPlanilha = 'pacientes';
  const id = $derived(rota.pedacos[1] ?? null);
  const vista = $derived(l.find((x) => x.id === id));
  const busca = (): Promise<void> => le<{ itens: Resumo[] }>('/importacoes').then((r) => void (l = r.itens), (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const CAIXAS: { v: TipoPlanilha; t: string; d: string }[] = [
    { v: 'pacientes', t: 'Pacientes', d: 'Nome, telefone, CPF, convênio, endereço. Comece por aqui.' },
    { v: 'agenda', t: 'Agenda', d: 'Dia, hora, paciente e quem atende. Precisa dos pacientes já aqui.' },
    { v: 'procedimentos', t: 'Procedimentos', d: 'O nome e o preço de cada um, para os orçamentos.' },
  ];
  async function manda(tipo: TipoPlanilha, f: File | undefined): Promise<void> {
    sobre = '';
    if (!f || indo) return;
    erro = '';
    if (f.size > 10 * 1024 * 1024) return void (erro = 'A planilha passa de 10 MB. Divida em duas.');
    if (/\.(xls|ods|numbers)$/i.test(f.name)) return void (erro = 'Salve como .xlsx ou .csv e solte de novo.');
    indo = { tipo, andou: 0 };
    try {
      const n = await envia<Importacao>(`/importacoes/enviar${q({ tipo, nome: f.name, id: uuid7() })}`, f, (andou) => (indo = { tipo, andou }));
      await busca();
      rota.vai(`/importar/${n.id}`);
    } catch (e) {
      erro = recado(e);
    }
    indo = null;
  }
  async function baixa(pin: string, fecha: () => void): Promise<void> {
    const { blob, nome } = await pega('/levar', { pin });
    guardaNoAparelho(blob, nome || 'dados-da-clinica.zip');
    avisos.mostra(`Pronto: ${tamanho(blob.size)} baixados. Guarde em lugar seguro.`);
    fecha();
  }
</script>

<div class="pagina">
  {#if id}
    <button class="bt link volta" onclick={() => rota.vai('/importar')}><Icone nome="esq" t={16} />Trazer e levar</button>
    <header class="cab"><h1>{vista ? CAIXAS.find((c) => c.v === vista.tipo)!.t : 'Planilha'}</h1><p class="apoio">{vista?.arquivo ?? ''}</p></header>
    {#key id}<Uma {id} onmudou={busca} />{/key}
  {:else}
    <Topo titulo="Trazer e levar" sub="Traga o que já existe em planilha. Nada entra antes de você conferir, e tudo que entra se desfaz." />
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="caixas">{#each CAIXAS as c, i (c.v)}
      <button class={['sobe', { sobre: sobre === c.v }]} style:--i={i} disabled={Boolean(indo)} ondragover={(e) => { e.preventDefault(); sobre = c.v; }} ondragleave={() => (sobre = '')} ondrop={(e) => { e.preventDefault(); void manda(c.v, e.dataTransfer?.files[0]); }} onclick={() => { qual = c.v; campo?.click(); }}>
        {#if indo?.tipo === c.v}<span class="nivel" style:transform="scaleY({indo.andou})"></span>{/if}
        <span class="grade" aria-hidden="true">{#each { length: 12 } as _, k (k)}<i></i>{/each}</span>
        <h2>{c.t}</h2><span class="d">{c.d}</span>
        <span class="fim">{indo?.tipo === c.v ? 'Lendo a planilha' : matchMedia('(hover: hover)').matches ? 'Solte aqui ou escolha' : 'Escolher a planilha'}<small>.xlsx ou .csv, até 10 MB</small></span>
      </button>{/each}</div>
    <input bind:this={campo} type="file" hidden accept=".csv,.xlsx,.txt,.tsv" onchange={() => { const f = campo!.files?.[0]; campo!.value = ''; void manda(qual, f); }} />
    <div class="baixo">
      {#if l.length}<section><h2>O que já veio</h2><ul>{#each l as r, i (r.id)}<li class="sobe" style:--i={Math.min(i, 8)}><button onclick={() => rota.vai(`/importar/${r.id}`)}><span class="cresce"><b class="corta">{r.arquivo}</b><small>{quantos(r.total, r.tipo)} na planilha, {diaFalado(partes(r.criada_em, sessao.fuso).dia, sessao.hoje)}, por {r.criada_por}</small></span><span class={['etiqueta', { feito: r.situacao === 'pronta', atencao: r.situacao === 'lida' || r.situacao === 'conferida' }]}>{dizPasso(r)}</span><Icone nome="dir" t={18} /></button></li>{/each}</ul></section>{/if}
      {#if sessao.tem('levar_dados')}<section class="leva"><h2>Levar tudo</h2><p>Um arquivo com todos os dados da clínica, em planilhas que abrem em qualquer lugar. São seus, e você leva quando quiser.</p><button class="bt" onclick={(e) => (leva = origemDe(e))}><Icone nome="baixa" t={18} />Baixar tudo</button></section>{/if}
    </div>
  {/if}
</div>
{#if leva}<Pop titulo="Baixar todos os dados?" sub="O arquivo tem nome, telefone e saúde de todo mundo. Quem tiver o arquivo lê tudo." de={leva} largura={380} onfecha={() => (leva = null)}>{#snippet children(fecha)}<div class="pilha"><p class="apoio">Vai o que o seu acesso permite ver. O download fica no histórico com o seu nome.{#if !sessao.pode('VerProntuario')} Sem acesso ao prontuário, ele não vai junto.{/if}</p><Pin acao="Baixar agora" foco onassina={(pin) => baixa(pin, fecha)} /></div>{/snippet}</Pop>{/if}

<style>
  .volta {
    margin: 0 0 6px -10px;
  }
  .cab {
    margin-bottom: 26px;
  }
  .caixas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(260px, 100%), 1fr));
    gap: 16px;
  }
  .caixas button {
    position: relative;
    display: grid;
    gap: 8px;
    align-content: start;
    min-height: 262px;
    padding: 24px;
    border: 1.5px dashed var(--linha-forte);
    border-radius: var(--r-g);
    overflow: hidden;
    transition: transform 220ms var(--curva), border-color 220ms, background-color 180ms;
  }
  .caixas button > :global(*) {
    position: relative;
  }
  .caixas button:hover:not(:disabled) {
    transform: translateY(-3px);
    border-color: var(--tinta-3);
  }
  .caixas .sobre {
    transform: scale(1.02);
    border: 1.5px solid var(--cor);
    background: var(--suave);
  }
  .nivel {
    position: absolute !important;
    inset: 0;
    background: var(--suave);
    transform-origin: 0 100%;
    transition: transform 260ms var(--curva);
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(4, 22px);
    gap: 3px;
    margin-bottom: 14px;
  }
  .grade i {
    height: 11px;
    border-radius: 2px;
    background: var(--linha);
  }
  .grade i:nth-child(-n + 4) {
    background: var(--cor);
  }
  .d,
  .leva p {
    color: var(--tinta-2);
  }
  .fim {
    align-self: end;
    margin-top: 14px;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .baixo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 40px;
    margin-top: 40px;
  }
  .baixo section:only-child {
    grid-column: 1 / -1;
    max-width: 520px;
  }
  .baixo h2 {
    margin-bottom: 10px;
  }
  .leva {
    display: grid;
    gap: 12px;
    justify-items: start;
    align-content: start;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 52px;
    border-top: 1px solid var(--linha);
  }
  li .cresce {
    min-width: 0;
  }
  b {
    display: block;
    font-weight: 600;
  }
  @media (max-width: 860px) {
    .baixo {
      grid-template-columns: minmax(0, 1fr);
    }
    .caixas button {
      min-height: 0;
    }
  }
</style>
