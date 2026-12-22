<script lang="ts">
  import { tick } from 'svelte';
  import type { Canal, Recado, Resposta } from '../gestao/tipos';
  import { ErroApi, le, pede, recado as recadoErro } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { avisos } from '../nucleo/avisos.svelte';
  import { conversas } from '../nucleo/conversas.svelte';
  import { copia } from '../nucleo/guarda';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { lista as junta, primeiro } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import PopTarefa from './PopTarefa.svelte';

  interface Props { canal: Canal; onvolta: () => void; oncitados: (v: { id: Id; nome: string }[]) => void; onquem: (id: Id) => void; onequipe?: ((de: Origem) => void) | undefined; deQuem?: string | undefined; onsobre: (de: Origem) => void }
  const { canal, onvolta, oncitados, onquem, onequipe, deQuem, onsobre }: Props = $props();
  // svelte-ignore state_referenced_locally
  const id = canal.id;
  type Meu = Recado & { estado?: 'indo' | 'falhou' };
  let v = $state.raw<Meu[] | null>(null);
  let mais = $state<string | null>(null);
  let erro = $state('');
  let caixa = $state<HTMLElement>();
  let campo = $state<HTMLTextAreaElement>();
  const rascunho = copia<string>(`recado-${id}`, () => 0);
  let texto = $state(rascunho.le() ?? '');
  let sobre = $state<{ id: Id; nome: string } | null>(pedidos.recado);
  pedidos.recado = null;
  let pop = $state.raw<{ q: 'tarefa'; r: Meu; de: Origem } | { q: 'paciente'; de: Origem } | null>(null);
  const eu = $derived(sessao.eu!.usuario);
  /** No toque, os botões aparecem no recado tocado e no último que chegou. */
  let tocado = $state<Id>('');
  const ultimoDeles = $derived((v ?? []).find((r) => r.de.id !== eu.id)?.id);
  const RAPIDAS: { v: Resposta; t: string }[] = [{ v: 'entendi', t: 'Entendi' }, { v: 'ja_vou', t: 'Já vou' }, { v: 'em_10', t: 'Em 10 minutos' }, { v: 'feito', t: 'Feito' }];
  const DISSE: Record<Resposta, string> = { entendi: 'entendeu', ja_vou: 'já vai', em_10: 'vai em 10 minutos', feito: 'fez' };

  const noFim = (): boolean => !caixa || caixa.scrollHeight - caixa.scrollTop - caixa.clientHeight < 120;
  async function desce(): Promise<void> {
    await tick();
    if (caixa) caixa.scrollTop = caixa.scrollHeight;
  }
  async function busca(): Promise<void> {
    const fundo = noFim();
    try {
      const l = await le<Lista<Recado>>(`/recados/${id}`);
      const veio = new Set(l.itens.map((r) => r.id));
      const antigos = (v ?? []).filter((r) => !veio.has(r.id) && !r.estado && l.itens.length && r.enviado_em < l.itens.at(-1)!.enviado_em);
      const pendentes = (v ?? []).filter((r) => r.estado && !veio.has(r.id));
      if (!v || !antigos.length) mais = l.cursor ?? null;
      v = [...pendentes, ...l.itens, ...antigos];
      erro = '';
      if (fundo) void desce();
      void leu();
    } catch (e) {
      erro = recadoErro(e);
    }
  }
  /** Só conta como lido o que está na frente da pessoa. */
  async function leu(): Promise<void> {
    if (document.hidden || !v?.length) return;
    if (!conversas.canais?.find((c) => c.id === id)?.novos) return;
    await pede('POST', `/recados/${id}/lido`, {}).catch(() => {});
    void conversas.busca();
  }
  $effect(() => {
    conversas.aberta = id;
    void busca();
    let t: ReturnType<typeof setTimeout>;
    const a = aoVivo.ouve('mudou', (d) => {
      // Recado que virou tarefa, ou tarefa que terminou, também muda o que se lê aqui.
      if ((d as Mudou).tipo !== 'tarefa' && ((d as Mudou).tipo !== 'recado' || (d as Mudou).id !== id)) return;
      clearTimeout(t);
      t = setTimeout(() => void busca(), 120 + Math.random() * 300);
    });
    const b = aoVivo.ouve('recarregue', () => void busca());
    return () => {
      clearTimeout(t);
      a();
      b();
      if (conversas.aberta === id) conversas.aberta = '';
    };
  });

  async function envia(r: Meu): Promise<void> {
    v = [{ ...r, estado: 'indo' }, ...(v ?? []).filter((x) => x.id !== r.id)];
    void desce();
    try {
      const n = await pede<Recado>('POST', `/recados/${id}`, { id: r.id, texto: r.texto, paciente_id: r.paciente?.id }, { repete: true });
      v = v.map((x) => (x.id === r.id ? n : x));
      void conversas.busca();
    } catch (e) {
      v = v.map((x) => (x.id === r.id ? { ...r, estado: 'falhou' } : x));
      void desce();
      if (e instanceof ErroApi && e.status >= 400 && e.status < 500) avisos.ruim(recadoErro(e));
    }
  }
  /** A internet voltou: o que ficou para trás vai sozinho, na ordem. O número do recado é o mesmo, então não repete. */
  async function retoma(): Promise<void> {
    for (const r of [...(v ?? [])].reverse()) if (r.estado === 'falhou') await envia(r);
  }
  function manda(): void {
    const t = texto.trim();
    if (!t) return;
    void envia({ id: uuid7(), de: { id: eu.id, nome: eu.nome }, texto: t, paciente: sobre, enviado_em: new Date(sessao.agora).toISOString(), respostas: [], tarefa: null });
    texto = '';
    sobre = null;
    rascunho.tira();
    campo?.focus();
  }
  async function responde(r: Meu, q: Resposta): Promise<void> {
    const minha = r.respostas.find((x) => x.id === eu.id)?.resposta;
    const nova = minha === q ? null : q;
    const antes = v;
    v = v!.map((x) => (x.id === r.id ? { ...x, respostas: [...x.respostas.filter((y) => y.id !== eu.id), ...(nova ? [{ id: eu.id, nome: eu.nome, resposta: nova, quando: new Date(sessao.agora).toISOString() }] : [])] } : x));
    try {
      await pede('PUT', `/recados/${r.id}/resposta`, { resposta: nova });
    } catch (e) {
      v = antes;
      avisos.ruim(recadoErro(e));
    }
  }
  /** O próximo recado fala desta pessoa. */
  export function cita(p: { id: Id; nome: string }): void {
    sobre = p;
    setTimeout(() => campo?.focus(), 170);
  }
  $effect(() => {
    const m = new Map<Id, { id: Id; nome: string }>();
    if (sobre) m.set(sobre.id, sobre);
    for (const { paciente: p } of v ?? []) if (p?.id && p.nome && !m.has(p.id)) m.set(p.id, { id: p.id, nome: p.nome });
    oncitados([...m.values()]);
  });
  const emOrdem = $derived([...(v ?? [])].reverse());
  const dia = (q: string): string => partes(q, sessao.fuso).dia;
  function agrupa(r: Meu): string[] {
    const g = new Map<Resposta, string[]>();
    for (const x of r.respostas) g.set(x.resposta, [...(g.get(x.resposta) ?? []), x.id === eu.id ? 'Você' : primeiro(x.nome)]);
    return [...g].map(([q, n]) => `${junta(n)} ${n.length > 1 ? { entendi: 'entenderam', ja_vou: 'já vão', em_10: 'vão em 10 minutos', feito: 'fizeram' }[q] : n[0] === 'Você' ? { entendi: 'entendeu', ja_vou: 'já vai', em_10: 'vai em 10 minutos', feito: 'fez' }[q] : DISSE[q]}`);
  }
</script>

<svelte:window ononline={() => void retoma()} />

<section aria-label="Conversa: {conversas.nome(canal)}">
  <header>
    <button class="bt solto so voltar" aria-label="Ver as conversas" onclick={onvolta}><Icone nome="esq" /></button>
    <div class="cresce"><h2>{conversas.nome(canal)}</h2><p class="miudo corta">{canal.direta ? 'Só vocês dois leem' : junta(canal.pessoas.map((p) => (p.id === eu.id ? 'você' : primeiro(p.nome))))}</p></div>
    {#if onequipe}<button class="bt solto so" aria-label="Quem está em {conversas.nome(canal)}" onclick={(e) => onequipe(origemDe(e))}><Icone nome="gente" t={18} /></button>{/if}
    {#if deQuem}<button class="bt sobrequem" onclick={(e) => onsobre(origemDe(e))}><Icone nome="pessoa" t={16} />{primeiro(deQuem)}</button>{/if}
  </header>
  <div class="mensagens" bind:this={caixa} role="log" aria-label="Recados">
    {#if mais}<button class="bt solto" onclick={async () => { const l = await le<Lista<Recado>>(`/recados/${id}?cursor=${encodeURIComponent(mais!)}`); const alto = caixa!.scrollHeight; v = [...v!, ...l.itens]; mais = l.cursor ?? null; await tick(); caixa!.scrollTop += caixa!.scrollHeight - alto; }}>Ver mais antigos</button>{/if}
    {#if v && !v.length}<p class="apoio nada">Nenhum recado ainda. O primeiro pode ser seu.</p>{/if}
    {#each emOrdem as r, i (r.id)}
      {const antes = $derived(emOrdem[i - 1])}
      {const depois = $derived(emOrdem[i + 1])}
      {const meu = $derived(r.de.id === eu.id)}
      {const hora = $derived(horaDe(r.enviado_em, sessao.fuso))}
      {const junto = $derived(Boolean(antes && antes.de.id === r.de.id && dia(antes.enviado_em) === dia(r.enviado_em) && Date.parse(r.enviado_em) - Date.parse(antes.enviado_em) < 300_000))}
      {#if !antes || dia(antes.enviado_em) !== dia(r.enviado_em)}<p class="dia"><span>{alta(diaFalado(dia(r.enviado_em), sessao.hoje))}</span></p>{/if}
      <article class={{ meu, junto, falhou: r.estado === 'falhou', aceso: (tocado || ultimoDeles) === r.id }}>
        {#if !junto && !meu}<p class="quem">{r.de.nome}</p>{/if}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="balao" onclick={() => { tocado = r.id; if (r.paciente?.id) onquem(r.paciente.id); }}>
          {#if r.paciente}<p class="sobre"><Icone nome="pessoa" t={15} />{#if r.paciente.id && r.paciente.nome}<Pessoa id={r.paciente.id} nome={r.paciente.nome} />{:else}Um paciente{/if}</p>{/if}
          <p class="texto">{r.texto}</p>
          <!-- Vários no mesmo minuto: a hora sai uma vez, no último. -->
          {#if r.estado || !depois || depois.estado || depois.de.id !== r.de.id || horaDe(depois.enviado_em, sessao.fuso) !== hora}<time datetime={r.enviado_em}>{r.estado === 'indo' ? 'enviando' : r.estado === 'falhou' ? 'não foi' : hora}</time>{/if}
        </div>
        {#if r.estado === 'falhou'}<button class="bt link" onclick={() => envia(r)}>Enviar de novo</button>{/if}
        {#if r.respostas.length}<p class="disse">{agrupa(r).join('. ')}.</p>{/if}
        {#if r.tarefa}<p class="tarefa"><Icone nome={r.tarefa.feita_em ? 'certo' : 'lista'} t={16} />{r.tarefa.feita_em ? 'Tarefa feita' : 'Virou tarefa'}{r.tarefa.para ? `, ${r.tarefa.feita_em ? 'por' : 'com'} ${r.tarefa.para}` : ''}</p>{/if}
        {#if !r.estado}
          <div class="faz">
            {#if !meu}{#each RAPIDAS as q (q.v)}<button aria-pressed={r.respostas.some((x) => x.id === eu.id && x.resposta === q.v)} onclick={() => responde(r, q.v)}>{q.t}</button>{/each}{/if}
            {#if !r.tarefa}<button onclick={(e) => (pop = { q: 'tarefa', r, de: origemDe(e) })}><Icone nome="lista" t={16} />Virar tarefa</button>{/if}
          </div>
        {/if}
      </article>
    {/each}
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  </div>
  <form data-fala onsubmit={(e) => { e.preventDefault(); manda(); }}>
    {#if sobre}<p class="sobre anexo surge"><Icone nome="pessoa" t={15} />Sobre {sobre.nome}<button type="button" class="bt solto so" aria-label="Tirar {sobre.nome} do recado" onclick={() => (sobre = null)}><Icone nome="x" t={16} /></button></p>{/if}
    <div class="escreve">
      {#if sessao.pode('VerFichaPaciente')}<button type="button" class="bt solto so" aria-label="Citar um paciente" onclick={(e) => (pop = { q: 'paciente', de: origemDe(e) })}><Icone nome="pessoa" /></button>{/if}
      <textarea bind:this={campo} rows="1" maxlength="2000" placeholder="Recado para {canal.direta ? primeiro(conversas.nome(canal)) : 'todos daqui'}" aria-label="Escrever recado" bind:value={texto} oninput={() => rascunho.poe(texto)}
        onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && matchMedia('(hover: hover)').matches) { e.preventDefault(); manda(); } }}></textarea>
      <button class="bt tinta so" aria-label="Enviar" disabled={!texto.trim()}><Icone nome="mandar" t={18} /></button>
    </div>
  </form>
</section>

{#if pop?.q === 'tarefa'}<PopTarefa texto={pop.r.texto} recado_id={pop.r.id} paciente={pop.r.paciente?.id ? { id: pop.r.paciente.id, nome: pop.r.paciente.nome ?? '' } : null} de={pop.de} onfecha={() => (pop = null)} oncriou={() => void busca()} />
{:else if pop}
  <Pop titulo="Citar um paciente" sub="Quem não pode ver a ficha não vê o nome." de={pop.de} onfecha={() => { pop = null; campo?.focus(); }}>
    {#snippet children(fecha)}<div class="alto"><AchaPaciente foco onescolhe={(p) => { if (p) { sobre = { id: p.id, nome: p.nome_social ?? p.nome }; onquem(p.id); fecha(); } }} /></div>{/snippet}
  </Pop>
{/if}

<style>
  /* O recado com Desfazer sobe: quem conversa manda um atrás do outro, e ele não pode tapar o campo. */
  :global(body:has(form[data-fala]) .recado[popover]) {
    bottom: 84px;
  }
  @media (max-width: 760px) {
    :global(body:has(form[data-fala]) .recado[popover]) {
      bottom: 142px;
    }
  }
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    height: 100%;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 54px;
    padding: 6px 12px 6px 22px;
    border-bottom: 1px solid var(--linha);
  }
  header div {
    min-width: 0;
  }
  h2 {
    font-size: 15px;
    line-height: 1.3;
  }
  .voltar,
  .sobrequem {
    display: none;
  }
  .mensagens {
    flex: 1;
    min-height: 0;
    padding: 12px 24px 20px;
    overflow: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
  }
  .dia {
    margin: 14px 0 8px;
    text-align: center;
  }
  .dia span {
    padding: 4px 12px;
    border-radius: 6px;
    background: var(--nevoa);
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  article {
    display: grid;
    justify-items: start;
    gap: 4px;
    margin-top: 16px;
    animation: sobe 320ms var(--curva);
  }
  article.junto {
    margin-top: 4px;
  }
  .meu {
    justify-items: end;
  }
  .quem {
    font-size: 13px;
    font-weight: 600;
  }
  .balao {
    max-width: min(560px, 86%);
    padding: 10px 14px;
    border-radius: var(--r-g) var(--r-g) var(--r-g) 5px;
    background: var(--nevoa);
  }
  .meu .balao {
    border-radius: var(--r-g) var(--r-g) 5px var(--r-g);
    background: var(--suave);
  }
  .falhou .balao {
    background: var(--critico-suave);
  }
  .texto {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  time {
    display: block;
    margin-top: 2px;
    font-size: 11.5px;
    color: var(--tinta-2);
    text-align: right;
  }
  .sobre {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--link);
  }
  .disse {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .tarefa {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--feito);
  }
  .faz {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    margin: 0 -10px;
  }
  .faz button {
    display: flex;
    align-items: center;
    gap: 5px;
    min-height: var(--alvo);
    padding: 0 10px;
    border-radius: var(--r);
    font-size: 12.5px;
    font-weight: 500;
    color: var(--tinta-2);
  }
  .faz button:hover {
    background: var(--nevoa);
    color: var(--tinta);
  }
  .faz [aria-pressed='true'] {
    color: var(--link);
    font-weight: 600;
  }
  article:not(.aceso) .faz {
    height: 0;
    opacity: 0;
    overflow: hidden;
    transition: opacity 180ms;
  }
  article:hover .faz,
  article:focus-within .faz {
    height: auto;
    opacity: 1;
  }
  form {
    padding: 8px 18px 16px;
  }
  .anexo {
    margin-bottom: 4px;
    padding-left: 8px;
  }
  .escreve {
    display: flex;
    align-items: flex-end;
    gap: 4px;
    padding: 4px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
  }
  .escreve:focus-within {
    border-color: var(--cor);
    box-shadow: 0 0 0 1px var(--cor);
  }
  textarea {
    flex: 1;
    min-width: 0;
    min-height: var(--alvo);
    max-height: 160px;
    padding: 6px;
    border: 0;
    outline: 0;
    background: none;
    font: inherit;
    font-size: 14px;
    line-height: 22px;
    resize: none;
    field-sizing: content;
  }
  .escreve .tinta {
    border-radius: var(--r);
  }
  .nada {
    padding: 40px 0;
    text-align: center;
  }
  .alto {
    min-height: 260px;
  }
  @media (max-width: 1240px) {
    .sobrequem {
      display: inline-flex;
    }
  }
  @media (max-width: 900px) {
    .voltar {
      display: inline-grid;
    }
    header {
      padding: 6px 12px;
    }
    .mensagens {
      padding: 8px 16px 14px;
    }
    form {
      padding: 6px 10px 10px;
    }
  }
</style>
