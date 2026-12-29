<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { quanto } from '../agenda/quanto.svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { tudo } from '../dinheiro/fonte.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import type { Orcamento } from '../dinheiro/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { divide, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { somaDias } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Centavos, Dia, Procedimento } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import NovoPaciente from '../pecas/NovoPaciente.svelte';
  import Passo from '../pecas/Passo.svelte';
  import Passos from '../pecas/novas/Passos.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { batiza, soma, type Desconto, type ItemMontado } from './conta';

  /** Montar ou continuar um rascunho. A soma daqui é prévia; ao guardar, vale a do servidor. */
  interface Props { o?: Orcamento | null; de: Origem; onfecha: () => void; onpronto: (o: Orcamento, segue: boolean, de: Origem) => void }
  const { o = null, de, onfecha, onpronto }: Props = $props();
  // svelte-ignore state_referenced_locally
  const base = o;
  const id = base?.id ?? uuid7();
  let versao = base?.versao ?? 0;
  let tentou = false;
  let paciente = $state<{ id: string; nome: string } | null>(base?.paciente ?? null);
  let nova = $state<string | null>(null);
  let itens = $state<ItemMontado[]>(base?.itens.map((x) => ({ chave: `${x.ordem}`, procedimento_id: x.procedimento_id, descricao: x.descricao, detalhe: x.detalhe, preco: x.preco, quantidade: x.quantidade })) ?? []);
  let titulo = $state(base?.titulo ?? '');
  let mexeu = $state(Boolean(base && base.titulo !== batiza(base.itens)));
  let desc = $state<Desconto>(base?.desconto ? { tipo: 'valor', v: base.desconto } : { tipo: 'cento', v: 0 });
  let parcelas = $state(base?.parcelas ?? 1);
  let vale = $state<Dia>(base?.valido_ate && base.valido_ate >= sessao.hoje ? base.valido_ate : somaDias(sessao.hoje, 30));
  /** Quem vai fazer só aparece onde isso muda o preço. A soma do servidor usa a mesma regra. */
  let quem = $state<string>(base?.profissional_id ?? '');
  const proprios = $derived((quanto.de(null)?.itens ?? []).filter((x) => x.procedimento_id && Object.keys(x.pessoas).length));
  const cobram = $derived(agenda.profissionais.filter((p) => proprios.some((x) => x.pessoas[p.id] !== undefined)));
  function precoDe(p: Procedimento): Centavos {
    const v = proprios.filter((x) => x.procedimento_id === p.id).flatMap((x) => x.pessoas[quem] ?? []);
    return v.length ? Math.min(...v) : p.preco;
  }
  function trocaQuem(id: string): void {
    quem = id;
    for (const x of itens) {
      const p = tabela.find((y) => y.id === x.procedimento_id);
      if (p) x.preco = precoDe(p);
    }
  }
  let busca = $state('');
  let avulso = $state(false);
  let avulsoNome = $state('');
  let avulsoPreco = $state<Centavos | null>(null);
  let tabela = $state.raw<Procedimento[]>([]);
  /** Primeiro o que entra, depois quanto e até quando. */
  let passo = $state(0);
  const segue1 = $derived(Boolean(paciente) && itens.length > 0);
  let erro = $state('');
  let indo = $state(false);
  onMount(() => void quanto.busca(null));
  onMount(() => void tudo<Procedimento>('/procedimentos').then((r) => (tabela = r.itens.filter((p) => p.ativo !== false)), (e) => (erro = recado(e))));

  const conta = $derived(soma(itens, desc));
  const cada = $derived(divide(conta.pagar, parcelas));
  const nome = $derived(mexeu ? titulo : batiza(itens));
  const achados = $derived.by(() => {
    const b = semAcento(busca.trim());
    const v = tabela.filter((p) => !itens.some((x) => x.procedimento_id === p.id) && (!b || semAcento(p.nome).includes(b)));
    return b ? v.slice(0, 8) : v.slice(0, 5);
  });
  const pronto = $derived(paciente && itens.length > 0 && nome.trim().length > 1 && conta.total > 0 && !conta.passou && !indo);
  const falta = $derived(!paciente ? `Escolha para quem é.` : !itens.length ? 'Inclua o que entra.' : !conta.total ? 'O total está em zero.' : conta.passou ? `O desconto passa do total em ${reais(conta.passou)}. Diminua para seguir.` : nome.trim().length < 2 ? 'Dê um nome ao orçamento.' : '');

  function inclui(p: Procedimento): void {
    itens.push({ chave: p.id, procedimento_id: p.id, descricao: p.nome, detalhe: null, preco: precoDe(p), quantidade: 1 });
    busca = '';
  }
  function incluiAvulso(): void {
    if (avulsoNome.trim().length < 2 || avulsoPreco === null) return;
    itens.push({ chave: uuid7(), procedimento_id: null, descricao: avulsoNome.trim(), detalhe: null, preco: avulsoPreco, quantidade: 1 });
    avulsoNome = '';
    avulsoPreco = null;
    avulso = false;
  }
  async function guarda(segue: boolean, e: Event): Promise<void> {
    if (!pronto || !paciente) return;
    const d = origemDe(e);
    indo = true;
    erro = '';
    const corpo = {
      titulo: nome.trim(), desconto: conta.desconto, parcelas, valido_ate: vale,
      itens: itens.map((x) => ({ ...(x.procedimento_id ? { procedimento_id: x.procedimento_id } : { descricao: x.descricao, preco: x.preco }), quantidade: x.quantidade, ...(x.detalhe && { detalhe: x.detalhe }) })),
    };
    try {
      const muda = (v: number): Promise<Orcamento> => pede('PUT', `/orcamentos/${id}`, { ...corpo, versao: v, profissional_id: quem || null });
      let r: Orcamento;
      if (versao) r = await muda(versao);
      else {
        // A primeira ida pode ter chegado e só a resposta se perdido: o que mudou depois vai por cima.
        const outra = tentou;
        tentou = true;
        r = await pede<Orcamento>('POST', '/orcamentos', { ...corpo, id, paciente_id: paciente.id, ...(quem && { profissional_id: quem }) }, { repete: true });
        if (outra) r = await muda(r.versao);
      }
      versao = r.versao;
      onpronto(r, segue, d);
    } catch (x) {
      erro = ehErro(x, 'versao_antiga', 'passo_invalido') ? 'Este orçamento mudou em outro computador. Feche e abra de novo.' : recado(x);
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="preco" titulo={base ? 'Continuar o orçamento' : 'Montar orçamento'} tipo="gaveta" largura={520} {de} {onfecha}>
  {#snippet children()}
    {#if nova !== null}
      <NovoPaciente nome={nova} onpronto={(p) => { paciente = { id: p.id, nome: p.nome_social ?? p.nome }; nova = null; }} /><button class="bt solto todo" onclick={() => (nova = null)}>Voltar</button>
    {:else}
      <div class="pilha">
        <Passos passos={['O que entra', 'Preço e prazo']} vez={passo} onvai={(i) => (passo = i)} />
        {#if passo === 0}
        {#if base}<div><span class="rotulo">Para quem</span><p>{base.paciente.nome}</p></div>
        {:else}{#key paciente?.id}<AchaPaciente rotulo="Para quem" escolhido={paciente} foco={!paciente} onescolhe={(p) => (paciente = p && { id: p.id, nome: p.nome_social ?? p.nome })} onnovo={sessao.pode('EditarPaciente') ? (n) => (nova = n) : undefined} />{/key}{/if}

        {#if cobram.length}<Chips nome="Quem vai fazer" opcoes={[{ v: '', t: 'Ainda não sei' }, ...agenda.profissionais.map((p) => ({ v: p.id, t: p.curto }))]} valor={quem} onmuda={trocaQuem} />{/if}
        <section aria-label="O que entra">
          <span class="rotulo">O que entra</span>
          <ul class="dentro">
            {#each itens as x, i (x.chave)}
              <li class="sobe"><span class="cresce"><b>{x.descricao}</b><small>{x.quantidade > 1 ? `${x.quantidade} de ${reais(x.preco)}, dá ${reais(x.preco * x.quantidade)}` : reais(x.preco)}{x.procedimento_id ? '' : ', fora da tabela'}</small></span>
                <div class="qtd"><Passo nome={x.descricao} texto={String(x.quantidade)} menos={x.quantidade > 1} mais={x.quantidade < 999} onmenos={() => x.quantidade--} onmais={() => x.quantidade++} /></div>
                <button class="bt solto so" aria-label="Tirar {x.descricao}" onclick={() => itens.splice(i, 1)}><Icone nome="x" /></button></li>
            {/each}
          </ul>
          <label class="busca"><Icone nome="busca" /><input class="entrada" type="search" autocomplete="off" placeholder={itens.length ? 'Incluir mais um' : 'Procure na tabela pelo nome'} aria-label="Procurar na tabela de preços" bind:value={busca} onkeydown={(e) => { if (e.key === 'Enter' && achados[0]) { e.preventDefault(); inclui(achados[0]); } }} /></label>
          {#if busca || !itens.length}
            <ul class="achados">
              {#each achados as p, i (p.id)}<li class="sobe" style:--i={i}><button onclick={() => inclui(p)}><span class="cresce corta">{p.nome}</span><span>{reais(precoDe(p))}</span></button></li>
              {:else}<li class="apoio nada">Nada com esse nome na tabela.</li>{/each}
            </ul>
          {/if}
          {#if avulso}
            <div class="avulso sobe"><label class="campo"><span>O que é</span><input class="entrada" maxlength="160" bind:value={avulsoNome} /></label><CampoReais rotulo="Preço" valor={avulsoPreco} onmuda={(v) => (avulsoPreco = v)} /><button class="bt" disabled={avulsoNome.trim().length < 2 || avulsoPreco === null} onclick={incluiAvulso}>Incluir</button></div>
          {:else}<button class="bt link" onclick={() => { avulso = true; avulsoNome = busca; }}>Incluir algo fora da tabela</button>{/if}
        </section>
        {:else}
          <ul class="resumo">{#each itens as x (x.chave)}<li><span class="cresce corta">{x.quantidade > 1 ? `${x.quantidade}x ` : ''}{x.descricao}</span><b>{reais(x.preco * x.quantidade)}</b></li>{/each}</ul>
          <label class="campo"><span>Nome do orçamento</span><input class="entrada" maxlength="160" value={nome} oninput={(e) => { mexeu = true; titulo = e.currentTarget.value; }} /></label>
          <Chips nome="Desconto" opcoes={[{ v: '0', t: 'Sem' }, { v: '500', t: '5%' }, { v: '1000', t: '10%' }, { v: '1500', t: '15%' }, { v: 'valor', t: 'Em reais' }]} valor={desc.tipo === 'valor' ? 'valor' : String(desc.v)} onmuda={(v) => (desc = v === 'valor' ? { tipo: 'valor', v: conta.desconto } : { tipo: 'cento', v: Number(v) })} />
          {#if desc.tipo === 'valor'}<CampoReais rotulo="Desconto em reais" valor={desc.v} onmuda={(v) => (desc = { tipo: 'valor', v: v ?? 0 })} />{/if}
          {#if conta.passou}<p class="erro" role="alert">O desconto de {reais(conta.desconto + conta.passou)} passa do total, que é {reais(conta.total)}.</p>{/if}
          <div class="campo"><span>Parcelas</span><Passo nome="Parcelas" texto={parcelas === 1 ? 'Em uma vez' : `${parcelas}x de ${reais(cada[0]!)}`} menos={parcelas > 1} mais={parcelas < 24} onmenos={() => parcelas--} onmais={() => parcelas++} /></div>
          <Quando nome="Vale até" opcoes={[15, 30, 60].map((n) => ({ v: somaDias(sessao.hoje, n), t: `${n} dias` }))} valor={vale} min={sessao.hoje} onmuda={(d) => d && (vale = d)} />
        {/if}
      </div>
    {/if}
  {/snippet}
  {#snippet pe()}
    <div class="pe">
      <div class="linha larga conta" aria-live="polite"><span>Prévia{#if conta.desconto && !conta.passou}<small>{reais(conta.total)} menos {reais(conta.desconto)}</small>{/if}</span><strong>{conta.passou ? 'Confira o desconto' : reais(conta.pagar)}</strong></div>
      {#if falta}<p class="miudo" role="status">{falta}</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <div class="linha"><button class="bt cresce" disabled={!pronto} onclick={(e) => guarda(false, e)}>Guardar rascunho</button>{#if passo === 0}<button class="bt tinta cresce" disabled={!segue1} onclick={() => (passo = 1)}>Continuar</button>{:else}<button class="bt tinta cresce" disabled={!pronto} onclick={(e) => guarda(true, e)}>Conferir e enviar</button>{/if}</div>
    </div>
  {/snippet}
</Pop>

<style>
  section {
    display: grid;
    gap: 8px;
  }
  .dentro:empty {
    display: none;
  }
  .dentro li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 9px 0;
    border-bottom: 1px solid var(--linha);
  }
  .resumo {
    padding: 4px 13px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .resumo li {
    display: flex;
    gap: 12px;
    padding: 6px 0;
  }
  .qtd {
    width: 128px;
    flex: none;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  .busca {
    position: relative;
  }
  .busca > :global(svg) {
    position: absolute;
    left: 12px;
    top: 50%;
    translate: 0 -50%;
    color: var(--tinta-3);
  }
  .busca input {
    padding-left: 38px;
  }
  .achados button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: var(--alvo);
    padding: 0 12px;
    border-radius: var(--r);
    color: var(--tinta);
    font-variant-numeric: tabular-nums;
  }
  .achados button:hover {
    background: var(--suave);
  }
  .achados button > :global(svg) {
    color: var(--link);
  }
  .nada {
    padding: 8px 12px;
  }
  section > .link {
    justify-self: start;
  }
  .avulso {
    display: grid;
    grid-template-columns: 1fr 140px auto;
    align-items: end;
    gap: 8px;
  }
  .pe {
    display: grid;
    gap: 12px;
    width: 100%;
  }
  .conta span {
    font-weight: 600;
  }
  strong {
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  @media (max-width: 480px) {
    .avulso {
      grid-template-columns: 1fr;
    }
    .dentro li {
      flex-wrap: wrap;
    }
    .dentro .cresce {
      flex-basis: 100%;
    }
  }
</style>
