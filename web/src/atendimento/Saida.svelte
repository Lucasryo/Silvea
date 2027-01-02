<script lang="ts">
  import { untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { ErroApi } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import type { Atendimento, Id } from '../nucleo/tipos';
  import { lista } from '../nucleo/texto';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import { DoTexto } from '../receita/doTexto.svelte';
  import { deixaFora, type Ficou } from '../receita/ficou';
  import NaoEntendi from '../receita/NaoEntendi.svelte';
  import AlergiaDita from './AlergiaDita.svelte';
  import { cienciaDe, tituloDe } from '../receita/avisa';
  import { registraAlergia } from './alergia';
  import { assina as assinaTodos, papeisDaConsulta, resolveSolto, soEmVolta, type Papel } from './saida';
  import Solto from '../receita/Solto.svelte';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';

  /**
   * O que sai com a pessoa: receita, exame e atestado prontos entram no mesmo PIN que encerra, cada um com o que vai
   * escrito nele. Desmarcar deixa como rascunho. O que tem alergia, dado faltando ou CID só se assina na folha dele.
   */
  interface Props { a: Atendimento; /** Quantos vão assinar agora. */ quantos: number; /** Ainda não se sabe o que há para assinar. */ lendo: boolean; onabre: (p: Papel) => void; /** Guardou uma alergia daqui: a consulta lê de novo. */ onalergia: () => Promise<void>; /** O que a consulta diz agora, com o que ainda não subiu. */ texto?: string; /** O texto diz uma alergia que a ficha não tem: a receita não sai sem a resposta. */ presa?: boolean; /** Há receita assinada que diz outra coisa, e a pessoa viu e disse que ela vale. */ vistas?: boolean; /** Sobe o texto antes de o servidor reler. */ salva?: () => Promise<unknown>; /** Um trecho do texto que não está em receita nenhuma: abre a receita com ele. */ onabreitem?: (x: Ficou) => void }
  let { a, quantos = $bindable(), lendo = $bindable(), onabre, onalergia, texto = '', presa = $bindable(false), vistas = $bindable(false), salva, onabreitem }: Props = $props();
  let papeis = $state.raw<Papel[]>([]);
  let falhou = $state(false);
  const fora = new SvelteSet<Id>();
  const viu = new SvelteSet<string>();
  let nao = $state.raw<Record<Id, string>>({});
  const visto = (p: Papel): boolean => p.avisos.every((x) => (dito.cobre(x) ? !citado : viu.has(`${p.id}${x.id}`)));
  const vao = $derived(papeis.filter((p) => !p.prende && !fora.has(p.id) && visto(p)));
  $effect(() => void (quantos = vao.length));
  const receita = $derived(papeis.some((p) => p.tipo === 'receita'));
  const nome = $derived(a.paciente.nome_social ?? a.paciente.nome);
  /** A consulta inteira: o que está em qualquer receita dela conta como feito. */
  // svelte-ignore state_referenced_locally
  const dito = new DoTexto(a.paciente.id, a.id, a.id);
  $effect(() => {
    const t = texto;
    untrack(() => void ((!sessao.sistemas || sessao.sistema.receita) && dito.le(() => t, salva)));
  });
  const ficou = $derived(dito.ficou(a.receitas.filter((r) => r.situacao !== 'cancelada').flatMap((r) => r.itens.map((i) => i.nome))));
  /** O remédio do texto que o servidor pergunta: responde-se embaixo, uma vez, e vale para a receita. */
  const citado = $derived(ficou.some((x) => dito.citou(x)));
  const ditas = $derived(registraAlergia() ? dito.alergias(a.alergias.map((x) => x.substancia)) : { tem: [], nega: false });
  const temReceita = $derived(receita || a.receitas.some((r) => r.situacao === 'assinada'));
  /** A receita que não diz mais o que o texto diz segura o encerramento até alguém escolher. */
  const ficam = new SvelteSet<string>();
  const soltos = $derived(dito.estado === 'pronto' ? dito.soltos.filter((s) => !ficam.has(s.receita + s.item)) : []);
  $effect(() => void (vistas = dito.soltos.some((s) => s.situacao === 'assinada') && !soltos.length));
  let resolvendo = false;
  async function resolve(s: (typeof soltos)[number], vale: 'texto' | 'receita'): Promise<void> {
    if (s.situacao === 'assinada') return void (vale === 'receita' ? ficam.add(s.receita + s.item) : onabre({ tipo: 'receita', id: s.receita, versao: 0, titulo: 'Receita', linhas: [], prende: '', avisos: [], fora: [] }));
    if (resolvendo) return;
    resolvendo = true;
    try {
      await resolveSolto(s, dito.agora(s.nome), vale);
      await onalergia();
      await dito.rele();
      await busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    resolvendo = false;
  }
  /** Uma vez só: se o servidor ainda disser que mudou, quem escolhe é a pessoa. */
  const tentou = new SvelteSet<string>();
  const sozinho = (s: (typeof soltos)[number]): boolean => !tentou.has(s.receita + s.item) && soEmVolta(s, dito.agora(s.nome));
  $effect(() => {
    const s = soltos.find(sozinho);
    if (s) untrack(() => { tentou.add(s.receita + s.item); void resolve(s, 'receita'); });
  });
  $effect(() => void (presa = soltos.length > 0 || receita && (ditas.tem.length > 0 || dito.estado === 'lendo')));
  async function busca(): Promise<void> {
    lendo = true;
    falhou = false;
    try {
      papeis = await papeisDaConsulta(a);
    } catch {
      falhou = true;
    }
    lendo = false;
  }
  $effect(() => void untrack(busca));
  /** Assina o que está marcado. Se um não sai, a consulta continua aberta, e a linha dele diz por quê. */
  export async function assina(pin: string): Promise<number> {
    const vez = vao;
    if (!vez.length) return 0;
    nao = await assinaTodos(pin, vez, sessao.tem('assinar_lote'));
    const sobra = vez.filter((p) => nao[p.id]);
    papeis = papeis.filter((p) => !vez.includes(p) || sobra.includes(p));
    if (sobra[0]) {
      for (const p of sobra) fora.add(p.id);
      throw new ErroApi(409, 'papel_nao_saiu', `${sobra[0].titulo} não saiu: ${nao[sobra[0].id]} A consulta continua aberta.`);
    }
    return vez.length;
  }
</script>

{#if falhou}<p class="nada" role="alert"><span class="cresce">Não deu para ver os papéis desta consulta. Encerrar não assina nenhum.</span><button class="bt link" onclick={() => void busca()}>Tentar de novo</button></p>
{:else if lendo}<p class="miudo" role="status">Vendo o que está pronto para assinar.</p>
{:else if papeis.length}
  <section aria-label="Papéis que saem com este PIN">
    <h3>Sai assinado com este PIN</h3>
    <ul>
      {#each papeis as p, i (p.id)}
        {const preso = $derived(p.prende || nao[p.id] || '')}
        <li class={['sobe', { preso }]} style:--i={i}>
          {#if p.prende}<span></span>{:else}<Caixinha nome="Assinar {p.titulo}" sim={!fora.has(p.id) && visto(p)} onmuda={() => { if (fora.has(p.id)) fora.delete(p.id); else if (visto(p)) fora.add(p.id); }} />{/if}
          <div>
            <p class="linha larga"><b>{p.titulo}</b><button class="bt link" onclick={() => onabre(p)}>Abrir</button></p>
            {#each p.linhas as l, n (n)}<p class="vai">{alta(l)}</p>{/each}
            {#if p.fora.length}<p class="ruim">{lista(p.fora)} {p.fora.length > 1 ? 'são nomes que não conheço' : 'é um nome que não conheço'}. Confira a alergia você.</p>{/if}
            {#if preso}<p class="ruim">{alta(preso).replace(/\.$/, '')}.{p.prende ? ' Não entra neste PIN.' : ''}</p>{/if}
            {#if !p.prende && citado && p.avisos.some((x) => dito.cobre(x))}<p class="ruim">Antes, diga embaixo se o que está no texto entra na receita.</p>{/if}
            {#if !p.prende}{#each p.avisos.filter((y) => !dito.cobre(y)) as x (x.id)}
              <div class="aviso"><p><b>{tituloDe(x)}</b><br />{x.texto}</p><label><input type="checkbox" checked={viu.has(`${p.id}${x.id}`)} onchange={(e) => void (e.currentTarget.checked ? viu.add(`${p.id}${x.id}`) : viu.delete(`${p.id}${x.id}`))} />{cienciaDe(x)}</label></div>
            {/each}{/if}
          </div>
        </li>
      {/each}
    </ul>
    {#if receita && !ditas.tem.length && !a.alergias.length && !a.alergia_perguntada && registraAlergia()}{#await import('./AlergiaAqui.svelte') then { default: AlergiaAqui }}<AlergiaAqui paciente={a.paciente.id} {nome} nega={ditas.nega} onmuda={async () => { await onalergia(); await busca(); }} />{/await}{/if}
    {#if receita}{#await import('../cadastro/Falta.svelte') then { default: Falta }}<Falta paciente={a.paciente.id} {nome} papel="a receita" />{/await}{/if}
  </section>
{/if}
{#if temReceita && ditas.tem.length}<AlergiaDita paciente={a.paciente.id} {nome} ditas={ditas.tem} onoutro={(s) => dito.naoEhDele(s)} onmuda={async () => { await onalergia(); await dito.rele(); await busca(); }} />{/if}
{#each soltos.filter((s) => !sozinho(s)) as s (s.receita + s.item)}<Solto nome={s.nome} era={s.era} agora={dito.agora(s.nome)} assinada={s.situacao === 'assinada'} onfica={() => void resolve(s, 'receita')} onagora={() => void resolve(s, 'texto')} />{/each}
{#if onabreitem}<NaoEntendi l={ficou} acao="Pôr na receita" onabre={onabreitem} onfora={(l) => l.forEach((x) => deixaFora(a.id, x))} />{/if}

<style>
  .nada {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  h3 {
    margin-bottom: 4px;
    font-size: 13px;
    font-weight: 600;
  }
  li {
    display: grid;
    grid-template-columns: var(--alvo) minmax(0, 1fr);
    gap: 4px 6px;
    align-items: start;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  li > :global(label) {
    margin: 0;
  }
  li > div {
    padding-top: 6px;
  }
  b {
    font-weight: 600;
  }
  .vai {
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  .ruim {
    color: var(--atencao);
    font-size: 13px;
    font-weight: 600;
  }
  .aviso {
    margin-top: 8px;
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .aviso label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    font-weight: 600;
    cursor: pointer;
  }
  .aviso input {
    width: 20px;
    height: 20px;
    accent-color: var(--tinta);
  }
</style>
