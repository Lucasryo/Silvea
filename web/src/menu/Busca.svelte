<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Tela } from '../nucleo/telas';
  import { anos, horaDe, idade } from '../nucleo/tempo';
  import type { Atendimento, Id, Lista, PacienteCurto } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import { andou, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import type { Resposta } from '../pergunta/responde';
  import { casa, pareceP, pedido, type Verbo } from './frase';

  export interface Acao { nome: string; icone: NomeIcone; faz: () => void }
  interface Props { telas: Tela[]; acoes: Acao[]; de: Origem | undefined; onfecha: () => void }
  const { telas, acoes, de, onfecha }: Props = $props();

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
  const meu = $derived(sessao.eu?.usuario.profissional_id);
  const atende = $derived(sessao.pode('EditarProntuario') && Boolean(meu));

  type Quem = { id: Id; nome: string };
  const FAZ: Record<Verbo, { pode: () => boolean; curto: string; frase: (n: string) => string; icone: NomeIcone; vai: (q: Quem) => void }> = {
    ficha: { pode: () => sessao.pode('VerFichaPaciente'), curto: 'Ficha', frase: (n) => `Abrir a ficha de ${n}`, icone: 'pessoa', vai: (q) => rota.vai(`/pacientes/${q.id}`) },
    marcar: { pode: () => sessao.pode('EditarAgenda'), curto: 'Marcar', frase: (n) => `Marcar horário para ${n}`, icone: 'agenda', vai: (q) => { pedidos.marcar = { paciente: q }; rota.vai('/agenda'); } },
    atender: { pode: () => atende, curto: 'Atender', frase: (n) => `Atender ${n}`, icone: 'corpo', vai: (q) => void abreAtendimento(q) },
    receita: { pode: () => sessao.pode('Prescrever'), curto: 'Receita', frase: (n) => `Receita para ${n}`, icone: 'receita', vai: (q) => { pedidos.receita = { paciente: q, atendimento_id: null, frases: [] }; rota.vai('/receita'); } },
    recado: { pode: () => sessao.tem('recados'), curto: 'Recado', frase: (n) => `Recado sobre ${n}`, icone: 'conversa', vai: (q) => { pedidos.recado = q; rota.vai('/interno'); } },
  };
  async function abreAtendimento(q: Quem): Promise<void> {
    try {
      const a = await pede<Atendimento>('POST', '/atendimentos', { id: uuid7(), paciente_id: q.id }, { repete: true });
      rota.vai(`/atendimento/${a.id}`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }

  interface Item { k: string; nome: string; sub: string; icone?: NomeIcone; quem?: Quem; faz: () => void }
  const nomeDe = (x: PacienteCurto): string => x.nome_social ?? x.nome;
  /** Antes de digitar, quem está na clínica agora e quem vem a seguir: quase sempre é um deles. */
  const deAgora = $derived<Item[]>(
    sessao.pode('VerFichaPaciente')
      ? agenda.doDia(sessao.hoje).filter((c) => ['atendimento', 'chegou', 'confirmado', 'marcado'].includes(c.situacao) && (!meu || c.profissional_id === meu)).slice(0, 5)
          .map((c) => ({ k: c.id, nome: c.paciente.nome, sub: c.situacao === 'atendimento' ? 'em atendimento' : c.situacao === 'chegou' ? 'na recepção' : `às ${horaDe(c.inicio, sessao.fuso)}`, quem: c.paciente, faz: () => FAZ.ficha.vai(c.paciente) }))
      : [],
  );
  const itens = $derived<Item[]>(
    vazio
      ? [...deAgora, ...acoes.map((a) => ({ k: a.nome, nome: a.nome, sub: 'Ação', icone: a.icone, faz: a.faz }))]
      : [
          ...pessoas.map((x): Item => {
            const q = { id: x.id, nome: nomeDe(x) };
            const f = p.verbo && FAZ[p.verbo].pode() ? FAZ[p.verbo] : null;
            return { k: x.id, nome: f ? f.frase(q.nome) : q.nome, sub: [anos(idade(x.nascimento, sessao.hoje)), x.telefone].filter(Boolean).join(', '), quem: q, faz: () => (f ?? FAZ.ficha).vai(q) };
          }),
          ...acoes.filter((a) => casa(a.nome, texto)).map((a) => ({ k: a.nome, nome: a.nome, sub: 'Ação', icone: a.icone, faz: a.faz })),
          ...telas.filter((x) => casa(`${x.nome} ${x.palavras ?? ''}`, texto)).map((x) => ({ k: x.raiz, nome: x.nome, sub: x.dentro ? 'Configurações' : 'Tela', icone: x.icone, faz: () => rota.vai(`/${x.raiz}`) })),
        ],
  );
  const pilulas = $derived(!pergunta && itens[vez]?.quem && !p.verbo ? (['marcar', 'atender', 'receita', 'recado'] as Verbo[]).filter((v) => FAZ[v].pode()) : []);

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

<Pop titulo="Buscar" limpo tipo="centro" largura={600} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="topo">
      <Icone nome="busca" t={22} />
      <input
        bind:value={texto}
        bind:this={campo}
        oninput={digita}
        onkeydown={(e) => tecla(e, fecha)}
        placeholder="Nome, tela ou pergunta: quanto entrou hoje?"
        aria-label="Buscar paciente ou tela, ou perguntar"
        role="combobox"
        aria-expanded="true"
        aria-controls="achados"
        aria-activedescendant={itens[vez] ? `ach${vez}` : undefined}
        autocomplete="off"
        spellcheck="false"
        data-foco
      />
      <kbd>Esc</kbd>
    </div>
    {#if vazio || pergunta}
      {#await import('../pergunta/Responde.svelte') then { default: Responde }}
        <Responde texto={pergunta ? texto : ''} onpronta={(r) => (resposta = r)} vai={(faz) => escolhe(faz, fecha)} onexemplo={(x) => { texto = x; digita(); campo?.focus(); }} />
      {/await}
    {/if}
    {#if !pergunta}
    {#if vazio && deAgora.length}<p class="miudo rotulo-lista">{meu ? 'Suas pessoas de agora' : 'Na clínica e a seguir'}</p>{/if}
      <ul id="achados" role="listbox" aria-label="Resultados" bind:this={lista}>
        {#each itens as i, n (i.k)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <li class={{ vez: n === vez }} id="ach{n}" role="option" aria-selected={n === vez} onclick={() => escolhe(i.faz, fecha)} onpointermove={(e) => andou(e) && (vez = n)}>
            {#if i.quem}<Rosto nome={i.quem.nome} />{:else}<span class="ico"><Icone nome={i.icone!} /></span>{/if}
            <b class="cresce corta">{i.nome}</b><span class="miudo">{i.sub}</span>
          </li>
        {:else}
          <li class="apoio nada" role="option" aria-selected="false">{procurando ? 'Procurando' : p.verbo && !p.nome ? 'Agora diga o nome da pessoa.' : 'Nada com esse nome. Tente o telefone ou os quatro últimos números.'}</li>
        {/each}
      </ul>
    {/if}
    <div class="pe" aria-label="Fazer com esta pessoa" role="group">
      {#each pilulas as v (v)}<button class="surge" onclick={() => { const q = itens[vez]!.quem!; escolhe(() => FAZ[v].vai(q), fecha); }}><Icone nome={FAZ[v].icone} t={17} />{FAZ[v].curto}</button>{/each}
      {#if pergunta}<span class="miudo">{#if resposta?.abre}<span class="tecla">Enter abre {resposta.fonte}.{' '}</span>{/if}A Silvea responde só com os dados da clínica.</span>{:else if !pilulas.length}<span class="miudo">Setas escolhem, Enter abre.</span>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .topo {
    display: flex;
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
  .ico {
    display: grid;
    place-items: center;
    width: 36px;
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
