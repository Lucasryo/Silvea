<script lang="ts">
  import { onMount, type Component, type ComponentProps } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import type { AvisoMural, Painel } from '../gestao/tipos';
  import Anota from '../interno/Anota.svelte';
  import { decideIa } from '../ligacoes/decide.svelte';
  import { le, pede } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, saudacao } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Compromisso, Id } from '../nucleo/tipos';
  import Balanco from '../painel/Balanco.svelte';
  import { comeco } from '../primeiro/chegada.svelte';
  import Consultas from '../painel/Consultas.svelte';
  import Clinica from '../painel/Clinica.svelte';
  import Decisoes from '../painel/Decisoes.svelte';
  import Dinheiro from '../painel/Dinheiro.svelte';
  import Fechar from '../painel/Fechar.svelte';
  import type PopFecha from '../painel/PopFecha.svelte';
  import MeuDia from '../painel/MeuDia.svelte';
  import Saiu from '../painel/Saiu.svelte';
  import { saida } from '../pix/saida.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Vazio from '../pecas/Vazio.svelte';
  import Retornos from '../agenda/Retornos.svelte';

  /** A primeira tela de todo cargo: o que espera por esta pessoa, quem está na clínica e o dia correndo. */
  const f = new Fonte(() => le<Painel>('/painel'));
  let mural = $state.raw<AvisoMural[]>([]);
  const buscaMural = (): void => void (sessao.tem('recados') && le<{ itens: AvisoMural[] }>('/mural').then((r) => (mural = r.itens.filter((a) => !a.lido_em)), () => {}));
  onMount(() => {
    void f.busca();
    void comeco.olha(sessao.clinica!.id);
    buscaMural();
    const relogio = setInterval(() => document.hidden || void f.busca(), 60_000);
    const a = vigia(['tarefa', 'estoque', 'orcamento', 'mensagem', 'aviso', 'meta'], f.busca);
    const b = vigia(['mural'], buscaMural);
    let t: ReturnType<typeof setTimeout>;
    const logo = (): void => {
      clearTimeout(t);
      t = setTimeout(() => void f.busca(), 400 + Math.random() * 600);
    };
    const c = aoVivo.ouve('compromisso', logo), d = aoVivo.ouve('atendimento', logo);
    // O caixa muda o dia inteiro: só interessa a quem está com uma cobrança esperando na tela.
    const e = vigia(['caixa'], () => f.dado?.decisoes.some((x) => x.tipo === 'cobrar' || x.tipo === 'pagar') && logo());
    return () => {
      clearInterval(relogio);
      clearTimeout(t);
      a();
      b();
      c();
      d();
      e();
    };
  });
  /** Quem atende lê "você", não o próprio nome na terceira pessoa. */
  const paraMim = (t: string, eu: string | undefined): string => (eu && t.startsWith(`${eu} passou`) ? t.replace(eu, 'Você') : t);
  const curto = $derived(agenda.prof(sessao.eu?.usuario.profissional_id ?? null)?.curto);
  const p = $derived(f.dado && { ...f.dado, frase: paraMim(f.dado.frase, curto), decisoes: f.dado.decisoes.map((d) => ({ ...d, titulo: paraMim(d.titulo, curto) })) });
  const veio = $derived(p ? Date.parse(p.agora) : 0);
  const meu = $derived(sessao.eu?.usuario.profissional_id ?? null);
  const atende = $derived(Boolean(meu) && sessao.pode('EditarProntuario'));

  const comClinica = $derived(!pal.sozinho && (!atende || sessao.pode('VerIndicadores')));
  /** Cada coisa num lugar só: quem espera, quem atrasou e a consulta que ficou aberta já estão no cartão do dia, e o que falta assinar tem o cartão dele. */
  const JA_NO_DIA = ['espera', 'atraso'];
  /** Quem recebe já tem o cartão Falta receber, com o valor e o botão: a mesma pessoa não aparece duas vezes. */
  const decisoes = $derived((p?.decisoes ?? []).filter((d) => !(d.tipo === 'pagar' && saida.leu) && !JA_NO_DIA.includes(d.tipo) && !(d.tipo === 'aberta' && atende && d.acao.tela === 'atendimento') && !(d.tipo === 'receita' && atende && sessao.pode('Prescrever'))));

  /** Quem marca ou recebe é quem confere o fim do dia. */
  const fechaDia = sessao.pode('EditarAgenda') || sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro');

  type Aberto = { q: 'horario'; id: Id; de: Origem; volta?: boolean } | { q: 'fecha'; de: Origem | undefined } | { q: 'receber'; id: Id; de: Origem } | { q: 'mensagens' | 'pin'; de: Origem } | { q: 'celular'; c: Compromisso; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  let registra = $state(false);
  const some = (x: Aberto): void => void (pop === x && (pop = null));
  const horario = (c: Compromisso, de: Origem): void => void (pop = { q: 'horario', id: c.id, de });

  // O fim do dia é uma vez por dia: só carrega quando alguém pede.
  let Fecha = $state.raw<Component<ComponentProps<typeof PopFecha>> | null>(null);
  function fechar(de?: Origem): void {
    import('../painel/PopFecha.svelte').then((m) => {
      Fecha = m.default;
      pop = { q: 'fecha', de };
    }, () => avisos.ruim('Não deu para abrir agora. Confira a internet.'));
  }
  $effect(() => {
    if (!pedidos.fecha) return;
    pedidos.fecha = false;
    fechar();
  });

  async function leu(a: AvisoMural): Promise<void> {
    mural = mural.filter((x) => x.id !== a.id);
    try {
      await pede('POST', `/mural/${a.id}/lido`);
    } catch {
      avisos.ruim('Não deu para marcar como lido.');
      buscaMural();
    }
  }
</script>

<div class="pagina">
  <header>
    <h1>{p?.frase ?? 'Vendo como está o dia'}</h1>
    <p class="apoio">{alta(saudacao(sessao.minuto))}, {primeiro(sessao.eu?.usuario.nome ?? '')}. {alta(diaLongo(sessao.hoje))}.</p>
  </header>

  <!-- Nos primeiros dias, um cartão só. Depois deles, e em quem é de antes, o PIN e o registro continuam pedindo aqui. -->
  {#if comeco.v}{#await import('../primeiro/Vez.svelte') then { default: Vez }}<Vez onabre={(q, de) => (q === 'fecha' ? fechar(de) : (pop = { q, de }))} />{:catch}{''}{/await}
  {:else if comeco.veio}
    {#if !sessao.clinica?.suspensa && sessao.pode('ConfigurarModulos') && sessao.pode('GerenciarUsuarios')}{#await import('../painel/Chegada.svelte') then { default: Chegada }}<Chegada />{:catch}{''}{/await}{/if}
    {#if sessao.eu?.usuario.tem_pin === false}<article class="mural sobe"><div class="cresce"><b>Crie o seu PIN</b><p>É o número que assina, encerra e confirma por você.</p></div><button class="bt" onclick={(e) => (pop = { q: 'pin', de: origemDe(e) })}>Criar o PIN</button></article>{/if}
    {#if sessao.eu?.usuario.tem_conselho === false}<article class="mural sobe"><div class="cresce"><b>Falta o seu registro no conselho</b><p>Sem ele você não assina {pal.receita ? 'receita nem documento' : 'documento'}.{sessao.pode('GerenciarUsuarios') ? '' : ' Quem cuida da equipe cadastra para você.'}</p>{#if registra}{#await import('../cadastro/MeuRegistro.svelte') then { default: MeuRegistro }}<div class="registra"><MeuRegistro foco /></div>{/await}{/if}</div>{#if sessao.pode('GerenciarUsuarios') && !registra}<button class="bt" onclick={() => (registra = true)}>Pôr o registro</button>{/if}</article>{/if}
  {/if}
  {#if p}
    {#each mural as a (a.id)}
      <article class="mural sobe"><div class="cresce"><b>{a.titulo}</b><p>{a.texto}</p><small>{a.de.nome}</small></div><button class="bt" onclick={() => leu(a)}>Li</button></article>
    {/each}
    {#snippet decide()}{#if decideIa()}{#await import('../ligacoes/PedidosDaIa.svelte') then { default: PedidosDaIa }}<PedidosDaIa />{:catch}{''}{/await}{/if}{#if decisoes.length || !atende}<Decisoes v={decisoes} outras={p.decisoes.length > decisoes.length} vivo={!atende} onhorario={horario} onreceber={(d, de) => (pop = { q: 'receber', id: d.acao.id!, de })} onmensagens={(de) => (pop = { q: 'mensagens', de })} onmudou={f.busca} />{/if}{/snippet}
    {#snippet daArea()}{#if sessao.areas.some((a) => a !== 'medica')}{#await import('../areas/hoje/DaArea.svelte') then { default: DaArea }}{#each sessao.areas as area (area)}<DaArea {area} />{/each}{:catch}{''}{/await}{/if}{/snippet}
    {#snippet retornos()}{#if sessao.pode('EditarAgenda') && sessao.tem('retorno_no_prazo')}<Retornos so={atende ? meu : null} />{/if}{/snippet}
    {#snippet anota()}{#if sessao.tem('recados')}<Anota oncriou={() => void f.busca()} />{/if}{/snippet}
    {#if !atende}<div class={['numeros', { um: !sessao.pode('VerFinanceiro') }]}><Consultas so={null} onabre={horario} />{#if sessao.pode('VerFinanceiro')}<Dinheiro />{/if}</div>{/if}
    <div class="colunas">
      {#if atende && meu}
        <div class="pilha"><MeuDia onabre={horario} />{#if sessao.pode('VerProntuario')}{#await import('../painel/Antes.svelte') then { default: Antes }}<Antes {meu} />{:catch}{''}{/await}{/if}</div>
        <div class="pilha"><Saiu onabre={horario} />{#if sessao.pode('Prescrever')}{#await import('../painel/Assinar.svelte') then { default: Assinar }}<Assinar />{:catch}{''}{/await}{/if}{@render daArea()}{@render decide()}{@render retornos()}
          <!-- A dona que também atende: o consultório de um lado, a casa do outro. -->
          {#if sessao.pode('VerFinanceiro')}<Dinheiro />{/if}{#if sessao.pode('VerIndicadores')}{#if comClinica}<Clinica v={p.na_clinica} {veio} onabre={horario} />{/if}{#if fechaDia}<Fechar onabre={fechar} />{/if}<Balanco />{/if}{@render anota()}</div>
      {:else}
        <!-- A enfermagem com agenda própria: o dia dela vem antes do resto da casa. -->
        <div class="pilha">{#if meu}<MeuDia onabre={horario} />{/if}{@render decide()}{@render retornos()}</div>
        <div class="pilha"><Saiu onabre={horario} />{@render daArea()}{#if comClinica}<Clinica v={p.na_clinica} {veio} onabre={horario} />{/if}{#if fechaDia}<Fechar onabre={fechar} />{/if}{#if sessao.pode('VerIndicadores')}<Balanco />{/if}{@render anota()}</div>
      {/if}
    </div>
    {#if p.rotinas}<p class="rotinas"><span>As rotinas, de ontem para cá: {p.rotinas.texto}</span> <a class="bt link ver" href="/regras?feitos=1" {@attach liga}>Ver o que foi feito</a></p>{/if}
  {:else if f.erro}<Vazio titulo="Não deu para ver o dia" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>{/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'horario'}{#await import('../agenda/PopCompromisso.svelte') then { default: PopCompromisso }}<PopCompromisso id={x.id} de={x.de} onfecha={() => { some(x); void f.busca(); if (x.volta && !pop) fechar(x.de); }} onmuda={(id) => { pedidos.muda = id; rota.vai('/agenda'); }} oncelular={(c) => (pop = { q: 'celular', c, de: x.de })} />{/await}
    {:else if x.q === 'celular'}{#await import('../pecas/PopLink.svelte') then { default: PopLink }}<PopLink assunto="preconsulta" id={x.c.id} paciente={x.c.paciente.id} nome={x.c.paciente.nome} de={x.de} onfecha={() => some(x)} />{/await}
    {:else if x.q === 'fecha'}{#if Fecha}<Fecha de={x.de} onfecha={() => some(x)} onabre={(c, de) => (pop = { q: 'horario', id: c.id, de, volta: true })} onmensagens={(de) => (pop = { q: 'mensagens', de })} />{/if}
    {:else if x.q === 'receber'}{#await import('../interno/PopReceber.svelte') then { default: PopReceber }}<PopReceber id={x.id} de={x.de} onfecha={() => some(x)} onpronto={f.busca} />{/await}
    {:else if x.q === 'pin'}{#await import('../acesso/PopSegredo.svelte') then { default: PopSegredo }}<PopSegredo que="pin" de={x.de} onfecha={() => some(x)} />{/await}
    {:else}{#await import('../interno/PopMensagens.svelte') then { default: PopMensagens }}<PopMensagens de={x.de} onfecha={() => { some(x); void f.busca(); }} />{/await}{/if}
  {/key}
{/if}

<style>
  .registra {
    max-width: 420px;
    margin-top: 10px;
  }
  .ver {
    padding-inline: 0;
  }
  .rotinas {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .pagina {
    display: grid;
    gap: 16px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  header h1 {
    text-wrap: balance;
  }
  header .apoio {
    font-size: 14px;
  }
  .numeros {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
    gap: 16px;
  }
  .um {
    grid-template-columns: minmax(0, 1fr);
  }
  .colunas {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .colunas > .pilha {
    gap: 16px;
    min-width: 0;
  }
  .mural {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 14px 14px 14px 18px;
    border-radius: var(--r-g);
    background: var(--suave);
    color: var(--link);
  }
  .mural div {
    color: var(--tinta);
  }
  .mural small {
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  @media (max-width: 1100px) {
    .colunas,
    .numeros {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
