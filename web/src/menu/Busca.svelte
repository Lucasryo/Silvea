<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { comeca } from '../atendimento/comeca.svelte';
  import { le } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { temVoz } from '../atendimento/voz.svelte';
  import { pedindo } from '../faz/estado.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { PALAVRAS } from '../nucleo/procura';
  import type { Tela } from '../nucleo/telas';
  import { horaDe, idadeDe } from '../nucleo/tempo';
  import type { Id, Lista, Modulo, PacienteCurto } from '../nucleo/tipos';
  import { telefone } from '../pacientes/diz';
  import Icone from '../pecas/Icone.svelte';
  import { andou, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import type { Resposta } from '../pergunta/responde';
  import { pareceP, pedido, telasDe, type Verbo } from './frase';
  import { acha, achaLugar, type DoModulo } from './onde';

  export interface Acao { nome: string; faz: () => void; /** O lugar do menu onde ela também aparece. */ onde?: string; /** Outras palavras com que se pede isto. */ busca?: string }
  interface Props { telas: Tela[]; tela?: string; acoes: Acao[]; de: Origem | undefined; onfecha: () => void }
  const { telas, tela = '', acoes, de, onfecha }: Props = $props();

  let texto = $state('');
  let pessoas = $state.raw<PacienteCurto[]>([]);
  let vez = $state(0);
  let procurando = $state(false);
  let t: ReturnType<typeof setTimeout> | undefined;
  let corta: AbortController | undefined;
  let lista = $state<HTMLElement>();
  const p = $derived(pedido(texto));
  const vazio = $derived(!texto.trim());
  /** Pergunta tem resposta aqui mesmo, sem sair da tela. Nulo enquanto não sabe responder. */
  const pergunta = $derived(pareceP(texto));
  let resposta = $state.raw<Resposta | null>(null);
  let campo = $state<HTMLInputElement>();
  /** O pedido em palavras. O entendedor só baixa quando a frase tem cara de frase, e a lista dá lugar a ele. */
  const faz = $derived(sessao.tem('faz_para_mim'));
  let naMesa = $state(0);
  let mesa = $state<{ enter: () => void }>();
  let falando = $state('');
  let fala = $state<{ aperta: () => void; solta: () => void }>();
  // svelte-ignore state_referenced_locally
  const veio = Boolean(pedindo.volta);
  let baixou = $state(veio);
  $effect(() => {
    if (faz && / \S/.test(texto.trim())) baixou = true;
  });
  function dita(t: string): void {
    texto = [texto.trim(), t.trim()].filter(Boolean).join(' ').replace(/[.]$/, '');
    digita();
  }
  const meu = $derived(sessao.eu?.usuario.profissional_id);
  const atende = $derived(sessao.pode('EditarProntuario') && Boolean(meu));

  type Quem = { id: Id; nome: string };
  const FAZ: Record<Verbo, { pode: () => boolean; curto: string; frase: (n: string) => string; vai: (q: Quem) => void }> = {
    ficha: { pode: () => sessao.pode('VerFichaPaciente'), curto: 'Ficha', frase: (n) => `Abrir a ficha de ${n}`, vai: (q) => rota.vai(`/pacientes/${q.id}`) },
    marcar: { pode: () => sessao.pode('EditarAgenda'), curto: 'Marcar', frase: (n) => `Marcar horário para ${n}`, vai: (q) => { pedidos.marcar = { paciente: q }; rota.vai('/agenda'); } },
    atender: { pode: () => atende, curto: 'Atender', frase: (n) => `Atender ${n}`, vai: (q) => void abreAtendimento(q) },
    receita: { pode: () => sessao.pode('Prescrever') && Boolean(sessao.sistema.receita), curto: 'Receita', frase: (n) => `Receita para ${n}`, vai: (q) => { pedidos.receita = { paciente: q, atendimento_id: null, frases: [] }; rota.vai('/receita'); } },
    receber: { pode: () => sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro'), curto: 'Receber', frase: (n) => `Receber de ${n}`, vai: (q) => void (pedidos.receber = q) },
    recado: { pode: () => sessao.tem('recados') && !pal.sozinho, curto: 'Recado', frase: (n) => `Recado sobre ${n}`, vai: (q) => { pedidos.recado = q; rota.vai('/interno'); } },
  };
  async function abreAtendimento(q: Quem): Promise<void> {
    await comeca.abre({ paciente_id: q.id });
  }

  interface Item { k: string; nome: string; sub: string; quem?: Quem; faz: () => void }
  const nomeDe = (x: PacienteCurto): string => x.nome_social ?? x.nome;
  /** Antes de digitar, quem está na clínica agora e quem vem a seguir: quase sempre é um deles. */
  const deAgora = $derived<Item[]>(
    sessao.pode('VerFichaPaciente')
      ? agenda.doDia(sessao.hoje).filter((c) => ['atendimento', 'chegou', 'confirmado', 'marcado'].includes(c.situacao) && (!meu || c.profissional_id === meu)).slice(0, 5)
          .map((c) => ({ k: c.id, nome: c.paciente.nome, sub: c.situacao === 'atendimento' ? 'em atendimento' : c.situacao === 'chegou' ? pal.espera : `às ${horaDe(c.inicio, sessao.fuso)}`, quem: c.paciente, faz: () => FAZ.ficha.vai(c.paciente) }))
      : [],
  );
  const achadas = $derived(telasDe(telas, PALAVRAS, texto));
  /** Os módulos se acham pelo nome e pelo que fazem. A lista só vem para quem liga e desliga, e só quando se digita. */
  let modulos = $state.raw<DoModulo[]>([]);
  let pediuModulos = false;
  $effect(() => {
    if (vazio || pediuModulos || !telas.some((x) => x.raiz === 'modulos')) return;
    pediuModulos = true;
    void Promise.all([le<{ itens: Modulo[] }>('/modulos'), import('../modulos/regra')]).then(([r, g]) => (modulos = r.itens.map(g.daFala).filter(g.aparece).map((m) => ({ id: m.id, nome: m.nome, texto: m.texto, ligado: g.escolhido(m) && !g.barrado(m) }))), () => {});
  });
  const abertas = $derived(new Set(telas.map((x) => x.raiz)));
  const lugares = $derived(achaLugar(texto, abertas, modulos).map((x): Item => ({ k: `l ${x.t}`, nome: x.t, sub: x.sub, faz: x.faz })));
  const doModulo = (x: Item): boolean => x.sub.startsWith('Módulo ');
  const daTela = (x: Tela): Item => ({ k: x.raiz, nome: x.nome, sub: x.dentro ? 'Configurações' : 'Tela', faz: () => rota.vai(`/${x.raiz}`) });
  const itens = $derived<Item[]>(
    vazio
      ? [...deAgora, ...acoes.map((a) => ({ k: a.nome, nome: a.nome, sub: 'Ação', faz: a.faz }))]
      : [
          ...achadas.exatas.map(daTela),
          ...pessoas.map((x): Item => {
            const q = { id: x.id, nome: nomeDe(x) };
            const f = p.verbo && FAZ[p.verbo].pode() ? FAZ[p.verbo] : null;
            return { k: x.id, nome: f ? f.frase(q.nome) : q.nome, sub: [idadeDe(x, sessao.hoje), x.telefone && telefone(x.telefone)].filter(Boolean).join(', '), quem: q, faz: () => (f ?? FAZ.ficha).vai(q) };
          }),
          ...acha(acoes, (a) => ({ nome: a.nome, busca: a.busca ?? '' }), texto).map((a) => ({ k: a.nome, nome: a.nome, sub: 'Ação', faz: a.faz })),
          ...lugares.filter((x) => !doModulo(x)),
          ...achadas.outras.map(daTela),
          ...lugares.filter(doModulo),
          ...(faz && / \S/.test(texto.trim()) && sessao.tem('assistente') && tela !== 'assistente' ? [{ k: 'assistente', nome: 'Pedir ao Assistente', sub: 'Conversa', faz: () => { pedidos.assistente = texto.trim(); rota.vai('/assistente'); } }] : []),
        ],
  );
  const pilulas = $derived(!pergunta && itens[vez]?.quem && !p.verbo ? (['marcar', 'atender', 'receita', 'receber', 'recado'] as Verbo[]).filter((v) => FAZ[v].pode()) : []);

  function digita(): void {
    vez = 0;
    clearTimeout(t);
    corta?.abort();
    const b = p.verbo ? p.nome : texto.trim();
    procurando = false;
    if (b.length < 2 || pergunta || !sessao.pode('VerFichaPaciente')) return void (pessoas = []);
    procurando = true;
    t = setTimeout(async () => {
      const c = (corta = new AbortController());
      try {
        pessoas = (await le<Lista<PacienteCurto>>(`/pacientes?busca=${encodeURIComponent(b)}`, { sinal: c.signal })).itens.slice(0, 7);
      } catch {
        /* sem rede a busca ainda acha telas e ações */
      }
      if (!c.signal.aborted) procurando = false;
    }, 160);
  }
  function tecla(e: KeyboardEvent, fecha: () => void): void {
    if (naMesa && e.key === 'Enter') {
      e.preventDefault();
      if (!e.repeat) mesa?.enter();
      return;
    }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      vez = (vez + (e.key === 'ArrowDown' ? 1 : -1) + itens.length) % Math.max(1, itens.length);
      lista?.children[vez]?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter' && pergunta) {
      e.preventDefault();
      if (resposta?.abre) escolhe(resposta.abre, fecha);
    } else if (e.key === 'Enter' && itens[vez]) {
      e.preventDefault();
      escolhe(itens[vez]!.faz, fecha);
    }
  }
  function escolhe(faz: () => void, fecha: () => void): void {
    fecha();
    setTimeout(faz, 150);
  }
</script>

<!-- Na captura: a consulta aberta por baixo também ouve Alt V, e o pedido é o da frente. -->
<svelte:window
  onkeydowncapture={(e) => {
    if (!fala || !e.altKey || e.ctrlKey || e.metaKey || e.code !== 'KeyV') return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (!e.repeat) fala.aperta();
  }}
  onkeyup={(e) => (e.code === 'KeyV' || e.key === 'Alt') && fala?.solta()}
/>
<Pop titulo="Buscar" limpo tipo="centro" largura={600} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="topo">
      <Icone nome="busca" />
      <input
        bind:value={texto}
        bind:this={campo}
        oninput={digita}
        onkeydown={(e) => tecla(e, fecha)}
        placeholder={falando || (faz ? 'Peça ou busque' : 'Nome, tela ou ajuste: trocar senha, férias')}
        aria-label="Buscar {pal.um} ou tela, ou perguntar"
        role="combobox"
        aria-expanded={!naMesa}
        aria-controls="achados"
        aria-activedescendant={itens[vez] ? `ach${vez}` : undefined}
        autocomplete="off"
        spellcheck="false"
        data-foco
      />
      {#if faz && temVoz && sessao.tem('ditado')}{#await import('../faz/Fala.svelte') then { default: Fala }}<Fala bind:this={fala} ondito={dita} onvindo={(x) => (falando = x)} />{/await}{:else}<kbd>Esc</kbd>{/if}
    </div>
    {#if baixou}{#await import('../faz/Mesa.svelte') then { default: Mesa }}<Mesa bind:this={mesa} {texto} ontem={(n) => (naMesa = n)} onsai={fecha} onvolta={() => { texto = ''; digita(); campo?.focus(); }} />{/await}{/if}
    <!-- "Mudar horário" pode ser o de alguém ou o da agenda inteira: o pedido fica na frente, e o ajuste ao lado. -->
    {#snippet ouAbra()}{#if lugares.length}<div class="pe" role="group" aria-label="Ou abrir um ajuste"><span class="miudo">Ou abra</span>{#each lugares.slice(0, 2) as l (l.k)}<button class="surge" onclick={() => escolhe(l.faz, fecha)}>{l.nome}</button>{/each}</div>{/if}{/snippet}
    {#if naMesa}{@render ouAbra()}{/if}
    {#if !naMesa}
    {#if vazio && faz && !veio}{#await import('../faz/Peca.svelte') then { default: Peca }}<Peca {tela} onescolhe={(x, falta) => { texto = falta ? `${x} para ` : x; digita(); campo?.focus(); }} />{/await}{/if}
    {#if vazio || pergunta}
      {#await import('../pergunta/Responde.svelte') then { default: Responde }}
        <Responde texto={pergunta ? texto : ''} onpronta={(r) => (resposta = r)} vai={(faz) => escolhe(faz, fecha)} onexemplo={(x) => { texto = x; digita(); campo?.focus(); }} />
      {/await}
      {#if pergunta}{@render ouAbra()}{/if}
    {/if}
    {#if !pergunta}
    {#if vazio && deAgora.length}<p class="miudo rotulo-lista">{meu ? `${pal.bicho ? 'Seus animais' : 'Suas pessoas'} de agora` : 'Na clínica e a seguir'}</p>{/if}
      <ul id="achados" role="listbox" aria-label="Resultados" bind:this={lista}>
        {#each itens as i, n (i.k)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <li class={{ vez: n === vez }} id="ach{n}" role="option" aria-selected={n === vez} onclick={() => escolhe(i.faz, fecha)} onpointermove={(e) => andou(e) && (vez = n)}>
            {#if i.quem}<Rosto nome={i.quem.nome} />{/if}
            <b class="cresce corta">{i.nome}</b><span class="miudo">{i.sub}</span>
          </li>
        {:else}
          <li class="apoio nada" role="option" aria-selected="false">{procurando ? 'Procurando' : p.verbo && !p.nome ? `Agora diga o nome ${pal.bicho ? 'do animal' : 'da pessoa'}.` : 'Nada com esse nome. Tente o telefone ou os quatro últimos números.'}</li>
        {/each}
      </ul>
    {/if}
    <div class="pe" aria-label="Fazer com {pal.bicho ? 'este animal' : 'esta pessoa'}" role="group">
      {#each pilulas as v (v)}<button class="surge" onclick={() => { const q = itens[vez]!.quem!; escolhe(() => FAZ[v].vai(q), fecha); }}>{FAZ[v].curto}</button>{/each}
      {#if pergunta}<span class="miudo">{#if resposta?.abre}<span class="tecla">Enter abre {resposta.fonte}.{' '}</span>{/if}A Silvea responde só com os dados da clínica.</span>{:else if !pilulas.length}<span class="miudo">Setas escolhem, Enter abre.</span>{/if}
    </div>
    {/if}
  {/snippet}
</Pop>

<style>
  .topo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding: 12px 0 14px;
    border-bottom: 1px solid var(--linha);
  }
  .topo:focus-within {
    border-color: var(--cor);
  }
  input {
    flex: 1;
    min-width: 0;
    height: var(--alvo);
    border: 0;
    outline: 0;
    background: none;
    font-size: 16px;
  }
  kbd {
    padding: 3px 7px;
    border-radius: var(--r-p);
    background: var(--nevoa);
    font: 500 12px Inter, sans-serif;
  }
  .rotulo-lista {
    padding: 12px 2px 0;
  }
  ul {
    height: min(380px, 46dvh);
    margin: 0 -10px;
    padding: 8px 0;
    overflow: auto;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 46px;
    padding: 6px 12px;
    border-radius: var(--r);
    cursor: pointer;
  }
  .nada {
    cursor: default;
  }
  .vez {
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  li .miudo {
    white-space: nowrap;
  }
  .pe {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 48px;
    margin: 0 -18px -18px;
    padding: 7px 18px;
    border-top: 1px solid var(--linha);
    overflow-x: auto;
  }
  .pe button {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: var(--alvo);
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: 999px;
    font-size: 13px;
    font-weight: 600;
  }
  .pe button:hover {
    background: var(--nevoa);
  }
  @media (max-width: 760px) {
    kbd,
    .tecla {
      display: none;
    }
    li .miudo {
      max-width: 40%;
      overflow: hidden;
      text-overflow: ellipsis;
    }
  }
</style>
