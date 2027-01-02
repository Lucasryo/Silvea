<script lang="ts">
  import { aoChegar } from './chegada';
  import { recente } from './recente.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { deLugar, type FichaBase, lugarVazio } from '../cadastro/campos';
  import { grava } from '../cadastro/grava';
  import Lugar from '../cadastro/Lugar.svelte';
  import Carteirinha from '../convenios/Carteirinha.svelte';
  import Escolhe from '../convenios/Escolhe.svelte';
  import { opcoes } from '../convenios/opcoes.svelte';
  import { onMount, tick } from 'svelte';
  import { ErroApi, le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id, Lista, Paciente } from '../nucleo/tipos';
  import { comeco as chegada } from '../primeiro/chegada.svelte';
  import { convenioDeSempre } from '../primeiro/enxuto';
  import { cpf, separaFone, telefone as arruma, TELEFONE_PEDE, telefoneCerto } from '../pacientes/diz';
  import { separa } from './acha';
  import type { Parecida } from './parecida';

  /** Ficha nova: só o nome segura. O resto entra se a pessoa estiver com o documento na mão, ou depois. `jaTinha` diz que a pessoa escolheu uma ficha que a clínica já guardava. */
  const { nome: comeco = '', curto = false, botao = 'Criar a ficha', forte = true, onpronto }: { nome?: string; /** Só nome e telefone, dentro da página: o resto fica para a ficha. */ curto?: boolean; botao?: string; forte?: boolean; onpronto: (p: Paciente, jaTinha?: boolean) => void } = $props();
  // svelte-ignore state_referenced_locally
  const dito = separa(comeco);
  let nome = $state(dito.nome);
  let nascimento = $state('');
  let telefone = $state(arruma(dito.telefone));
  /** O segundo telefone e o recado, escritos junto do primeiro: vão para o recado de balcão da ficha. */
  const fones = $derived(separaFone(telefone.trim()));
  const sobra = $derived(fones.resto.replace(/^[\s/,;|]+/, '').trim());
  /** O que a pessoa tocou. Sem toque, vale o convênio de quem só atende por um. */
  let tocou = $state<Id | null | undefined>();
  const convenio = $derived(tocou === undefined ? convenioDeSempre(chegada.recebe, opcoes.itens) : tocou);
  onMount(() => void (chegada.recebe === 'convenio' && !opcoes.itens && opcoes.busca()));
  let numero = $state('');
  let validade = $state('');
  let mais = $state(Boolean(dito.cpf));
  let doc = $state(cpf(dito.cpf));
  const v = $state(lugarVazio());
  type Campo = 'nome' | 'nascimento' | 'telefone' | 'cpf';
  /** Cada erro fica no seu campo, e some quando a pessoa mexe nele. O que não é de campo nenhum vai no pé. */
  let ruins = $state<Partial<Record<Campo, string>>>({});
  let erro = $state('');
  let indo = $state(false);
  let form = $state<HTMLFormElement>();
  let dia = $state<HTMLInputElement>();
  /** Fichas que podem ser desta pessoa. Perguntadas uma vez: dito que é outra, não se pergunta de novo por ela. */
  let parecidas = $state.raw<Parecida[]>([]);
  const outras = new Set<Id>();
  // O mesmo id em toda tentativa: apertar duas vezes não cria duas fichas.
  const id = uuid7();
  /** Criada, mas uma parte ainda não entrou: a próxima tentativa muda esta, em vez de criar outra. */
  let feita: Paciente | null = null;
  const quem = $derived(opcoes.itens?.find((o) => o.id === convenio)?.nome ?? '');

  const DO_SERVIDOR: Record<string, Campo> = { nome_invalido: 'nome', nascimento_invalido: 'nascimento', telefone_invalido: 'telefone', cpf_invalido: 'cpf', cpf_repetido: 'cpf' };
  async function aponta(r: Partial<Record<Campo, string>>): Promise<void> {
    ruins = r;
    if (r.cpf) mais = true;
    await tick();
    form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }
  function confere(): Partial<Record<Campo, string>> {
    const r: Partial<Record<Campo, string>> = {};
    if (nome.trim().length < 3) r.nome = 'Escreva o nome completo.';
    if (dia?.validity.badInput) r.nascimento = 'Complete a data ou apague.';
    else if (nascimento && (nascimento > sessao.hoje || nascimento < '1900-01-01')) r.nascimento = 'Confira a data de nascimento.';
    if (fones.um && !telefoneCerto(fones.um)) r.telefone = TELEFONE_PEDE;
    return r;
  }
  /** Já existe ficha desta pessoa? Só pergunta: sem resposta do servidor, a ficha nasce do mesmo jeito. */
  async function procura(): Promise<Parecida[]> {
    if (feita || !sessao.pode('VerFichaPaciente')) return [];
    const { itens } = await pede<Lista<Parecida>>('POST', '/pacientes/parecidas', { nome: nome.trim(), telefone: fones.um || null, nascimento: nascimento || null, cpf: doc.trim() || null }).catch(() => ({ itens: [] }));
    return itens.filter((x) => !outras.has(x.id));
  }
  async function usa(x: Parecida): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      onpronto(await le<Paciente>(`/pacientes/${x.id}`), true);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  function eOutra(): void {
    for (const x of parecidas) outras.add(x.id);
    parecidas = [];
    void cria();
  }

  async function salva(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo) return;
    erro = '';
    const r = confere();
    if (Object.keys(r).length) return aponta(r);
    ruins = {};
    indo = true;
    parecidas = await procura();
    indo = false;
    if (!parecidas.length) await cria();
  }
  async function cria(): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    const corpo = { nome: nome.trim(), nascimento: nascimento || null, telefone: fones.um || null, cpf: doc.trim() || null, convenio_id: convenio, convenio_validade: (convenio && validade) || null };
    try {
      feita = feita ? ((await grava(`/pacientes/${id}`, feita as unknown as FichaBase, corpo)) as unknown as Paciente) : await pede<Paciente>('POST', '/pacientes', { id, ...corpo }, { repete: true });
      const resto = { ...deLugar(v), ...(convenio && numero.trim() && { carteirinha: numero.trim() }), ...(sobra && { observacao: sobra }) };
      if (Object.keys(resto).length) await grava(`/pacientes/${id}/ficha`, { versao: 0, faltam: {} }, resto);
      recente.poe(feita);
      onpronto(feita);
    } catch (x) {
      const c = x instanceof ErroApi ? DO_SERVIDOR[x.codigo] : undefined;
      if (c) await aponta({ [c]: recado(x) });
      else erro = recado(x);
      // O que está errado pode estar no bloco fechado.
      if (doc || v.rua) mais = true;
    }
    indo = false;
  }
  const eid = $props.id();
</script>

{#snippet ruim(c: Campo)}{#if ruins[c]}<small class="erro" id="{eid}{c}" role="alert">{ruins[c]}</small>{/if}{/snippet}
{#snippet fone()}<label class="campo"><span>{curto ? 'Telefone, se tiver à mão' : 'Telefone'}</span><input class="entrada" type="tel" bind:value={telefone} maxlength="300" autocomplete="off" placeholder="(11) 90000-0000" oninput={() => { telefone = arruma(telefone); delete ruins.telefone; }} aria-invalid={ruins.telefone ? 'true' : undefined} aria-describedby={ruins.telefone ? `${eid}telefone` : undefined} />{@render ruim('telefone')}{#if sobra && !ruins.telefone}<small role="status">Fica no recado da ficha: <b>{sobra}</b></small>{/if}</label>{/snippet}

{#if pal.bicho}{#await import('../areas/animal/NovoAnimal.svelte') then { default: NovoAnimal }}<NovoAnimal nome={comeco} {onpronto} />{/await}
{:else}
{#if parecidas.length}{#await import('./Parecidas.svelte') then { default: Parecidas }}<Parecidas itens={parecidas} {indo} {erro} onusa={usa} onoutra={eOutra} onvolta={() => { parecidas = []; erro = ''; }} />{/await}{/if}
<form class="pilha" novalidate onsubmit={salva} bind:this={form} hidden={parecidas.length > 0}>
  <label class="campo"><span>Nome completo</span><input class="entrada" bind:value={nome} autocomplete="off" data-foco {@attach !curto || matchMedia('(hover: hover)').matches ? aoChegar : undefined} oninput={() => delete ruins.nome} aria-invalid={ruins.nome ? 'true' : undefined} aria-describedby={ruins.nome ? `${eid}nome` : undefined} />{@render ruim('nome')}</label>
  {#if curto}{@render fone()}
  {:else}
  <div class="dois">
    <label class="campo"><span>Nascimento</span><input class="entrada" type="date" min="1900-01-01" max={sessao.hoje} bind:this={dia} bind:value={nascimento} oninput={() => delete ruins.nascimento} aria-invalid={ruins.nascimento ? 'true' : undefined} aria-describedby={ruins.nascimento ? `${eid}nascimento` : undefined} />{@render ruim('nascimento')}</label>
    {@render fone()}
  </div>
  <Escolhe valor={convenio} onmuda={(x) => { if (x !== convenio) numero = validade = ''; tocou = x; }} />
  {#if convenio}{#key convenio}<Carteirinha convenio={quem} pessoa={nome.trim()} bind:numero bind:validade />{/key}{/if}
  {#if mais}
    <section class="mais pilha sobe" aria-label="CPF e endereço">
      <label class="campo"><span>CPF</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" type="tel" autofocus maxlength="14" autocomplete="off" bind:value={doc} oninput={() => { doc = cpf(doc); delete ruins.cpf; }} aria-invalid={ruins.cpf ? 'true' : undefined} aria-describedby={ruins.cpf ? `${eid}cpf` : undefined} />{@render ruim('cpf')}</label>
      <Lugar {v} />
    </section>
  {:else}
    <button type="button" class="abre" aria-expanded="false" onclick={() => (mais = true)}><b>CPF e endereço</b><small>{pal.receita ? 'Receita e documento usam os dois.' : 'Os documentos usam os dois.'} Dá para completar depois.</small></button>
  {/if}
  {/if}
  <p class="erro" role="alert">{erro}</p>
  <div class={{ pe: !curto }}><button class={['bt', 'todo', { tinta: forte }]} disabled={indo}>{#if indo}<span class="girando"></span>{/if}{botao}</button></div>
</form>{/if}

<style>
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    align-items: start;
  }
  .abre {
    display: grid;
    gap: 1px;
    min-height: var(--alvo);
    padding: 10px 14px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r);
    transition: background-color 160ms, border-color 160ms;
  }
  .abre:hover {
    border-color: var(--tinta-3);
    background: var(--nevoa);
  }
  .abre b {
    font-weight: 550;
  }
  .abre small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .mais {
    padding-top: 14px;
    border-top: 1px solid var(--linha);
  }
  /* Com o endereço aberto a ficha fica comprida, e criar continua à mão. */
  .pe {
    position: sticky;
    bottom: -20px;
    z-index: 1;
    margin: 0 -2px -12px;
    padding: 8px 2px 14px;
    background: var(--fundo-pe, var(--papel));
  }
  /* O botão preso não pode cobrir o campo em que se escreve. */
  form :global(.entrada) {
    scroll-margin-bottom: 88px;
  }
  form[hidden] {
    display: none;
  }
  .erro:empty {
    display: none;
  }
  /* Tela baixa: preso, o botão cobriria metade do que se lê. */
  @media (max-height: 640px) {
    .pe {
      position: static;
    }
  }
</style>
