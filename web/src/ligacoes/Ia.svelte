<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { uuid7 } from '../nucleo/id';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import Pin from '../pecas/Pin.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import Escolhe from './Escolhe.svelte';
  import { PROGRAMAS, type Ia, type Ias, type Modo } from './ia';
  import { podeEmPalavras, quandoFoi, venceDe, type Passou } from './tipos';
  import UmaVez from './UmaVez.svelte';

  /** Ligar uma IA: onde ela está, o que alcança e como age, e o que colar lá. Embaixo, as ligadas e o que cada uma fez. */
  const { onmudou }: { onmudou: () => void } = $props();
  const f = new Fonte<Ias>(() => '/ligacoes/ia');
  onMount(() => {
    if (!sessao.tem('ia_ligada')) return;
    void f.olha();
    return vigia(['pedido_ia'], () => void f.olha());
  });
  let vez = $state<'lista' | 'programa' | 'escolhe' | 'leva'>('lista');
  let qual = $state('claude');
  const prog = $derived(PROGRAMAS.find((p) => p.id === qual)!);
  let nome = $state('');
  let alcance = $state<string[]>([]);
  let modo = $state<Modo>('pede');
  let dias = $state<'30' | '90' | '365'>('90');
  let novo = uuid7();
  let feita = $state.raw<Ia | null>(null);
  let corta = $state<Id | null>(null);
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  let fez = $state.raw<{ id: Id; l: Passou[] | null } | null>(null);
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  const vivas = $derived((f.v?.itens ?? []).filter((k) => !k.cortada_em && !venceDe(k.expira_em, sessao.agora).foi));
  const esperam = $derived(vivas.reduce((t, k) => t + k.esperando, 0));
  const MODO: Record<Modo, string> = { le: 'Só lê', pede: 'Pede e espera o sim', faz: 'Faz sozinha o que tem volta' };
  const PASSOS = $derived(prog.entra ? ['Onde ela está', 'O endereço'] : ['Onde ela está', 'O que pode', 'A chave']);
  const passo = $derived(vez === 'programa' ? 0 : vez === 'escolhe' ? 1 : PASSOS.length - 1);
  function comeca(): void {
    nome = '';
    alcance = ['agenda.ler', 'agenda.marcar'];
    modo = 'pede';
    dias = '90';
    novo = uuid7();
    feita = null;
    vez = 'programa';
  }
  function segue(): void {
    if (!nome.trim()) nome = qual === 'outro' ? '' : prog.nome;
    vez = prog.entra ? 'leva' : 'escolhe';
  }
  async function cria(pin: string): Promise<void> {
    feita = await pede<Ia>('POST', '/ligacoes/ia', { id: novo, nome: nome.trim(), alcance, modo, dias: Number(dias), pin }, { repete: true });
    vez = 'leva';
    onmudou();
    void f.olha();
  }
  async function desliga(k: Ia): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('DELETE', `/ligacoes/chaves/${k.id}`, { motivo: motivo.trim() }, { repete: false });
      corta = null;
      avisos.mostra(`${k.nome}: desligada. Ela já não entra, e o que pedia saiu da fila.`);
      onmudou();
      await f.olha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  async function ve(k: Ia): Promise<void> {
    if (fez?.id === k.id) return void (fez = null);
    fez = { id: k.id, l: null };
    try {
      const r = await le<Lista<Passou>>(`/ligacoes/registro?chave=${k.id}`);
      if (fez?.id === k.id) fez = { id: k.id, l: r.itens.slice(0, 12) };
    } catch (e) {
      fez = null;
      avisos.ruim(recado(e));
    }
  }
</script>

{#if vez === 'lista'}
  {#if !sessao.tem('ia_ligada')}<p>O recurso Ligar uma IA está desligado. Enquanto estiver, nenhuma IA entra.</p><a class="bt tinta" href="/modulos" {@attach liga}>Abrir os módulos</a>
  {:else}<Espera {f} n={2} />{/if}
  {#if f.v}
    {#if !vivas.length}<p>Pergunte à IA que você já usa quem falta confirmar, ou peça que ela marque alguém. Ela lê só o que você deixar, e o que quer mudar espera uma pessoa da equipe.</p>{/if}
    {#if esperam}<a class="fila" href="/interno/ia" {@attach liga}><b class="cresce">{plural(esperam, 'pedido espera', 'pedidos esperam')} o seu sim</b><span>Ver</span></a>{/if}
    {#if vivas.length}<ul>{#each vivas as k (k.id)}{const p = $derived(venceDe(k.expira_em, sessao.agora))}<li>
      <div class="linha"><b class="cresce">{k.nome}</b><span class="modo">{MODO[k.modo]}</span></div>
      <p>{podeEmPalavras(k.alcance)}.{#if k.de}{' '}<span>Entrou por {k.de}.</span>{/if}</p>
      <div class="linha quebra pe"><span class="cresce">{#if k.quem_ativo === false}<em>Parada: {k.quem} saiu da equipe.</em> {/if}{#if k.entre_de_novo}<em>Precisa entrar de novo, no programa dela.</em>{:else}{k.usada_em ? `Usada ${quando(k.usada_em)}${k.usos_hoje ? `, ${plural(k.usos_hoje, 'vez', 'vezes')} hoje` : ''}` : 'Ainda não entrou'}.{/if} <em class={{ calmo: !p.perto }}>{p.t}.</em></span>
        <button class="bt solto" aria-expanded={fez?.id === k.id} onclick={() => ve(k)}>O que ela fez</button>{#if corta !== k.id}<button class="bt solto" onclick={() => { corta = k.id; motivo = erro = ''; }}>Desligar</button>{/if}</div>
      {#if fez?.id === k.id}<div class="fez surge">{#if !fez.l}<p>Buscando</p>{:else if !fez.l.length}<p>Nada nos últimos 30 dias.</p>{:else}<ol>{#each fez.l as x (x.id)}<li><time>{quando(x.quando)}</time><span class="cresce">{x.o_que}{#if x.erro}<small>{x.erro}</small>{/if}</span><span class={{ mal: x.situacao === 'errada' }}>{x.situacao === 'errada' ? 'Recusada' : 'Certa'}{#if x.ms !== null}, {x.ms} ms{/if}</span></li>{/each}</ol>{/if}</div>{/if}
      {#if corta === k.id}<form class="corte surge" onsubmit={(e) => { e.preventDefault(); void desliga(k); }}><label class="campo"><span>Por que desligar</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" autofocus maxlength="300" placeholder="Não usamos mais" bind:value={motivo} /><small>Vale na hora. O que ela mudou continua, e se desfaz pelo histórico.</small></label>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<div class="linha"><button class="bt critico" disabled={indo || motivo.trim().length < 3}>Desligar {k.nome}</button><button type="button" class="bt" onclick={() => (corta = null)}>Deixar</button></div></form>{/if}
    </li>{/each}</ul>{/if}
    <button class="bt tinta todo" data-foco onclick={comeca}>{vivas.length ? 'Ligar outra IA' : 'Ligar uma IA'}</button>
  {/if}
{:else}
  <ol class="passos" aria-label="Passos">{#each PASSOS as t, i (t)}<li class={{ foi: i < passo, vez: i === passo }} aria-current={i === passo ? 'step' : undefined}><i></i>{t}</li>{/each}</ol>
  {#if vez === 'programa'}
    <div class="pilha surge">
      <div class="programas" role="radiogroup" aria-label="Onde ela está">{#each PROGRAMAS as p (p.id)}<label class={{ vez: qual === p.id }}><input type="radio" name="programa" value={p.id} bind:group={qual} /><b>{p.nome}</b><small>{p.entra ? 'Entra com o seu PIN' : 'Entra com uma chave'}</small></label>{/each}</div>
      <button class="bt tinta todo" data-foco onclick={segue}>Continuar com {prog.nome === 'Outro programa' ? 'outro programa' : prog.nome}</button>
      <button class="bt todo" onclick={() => (vez = 'lista')}>Voltar</button>
    </div>
  {:else if vez === 'escolhe' && f.v}
    <div class="pilha surge">
      <label class="campo"><span>Nome desta IA</span><input class="entrada" maxlength="60" placeholder="Cursor da gerência" bind:value={nome} /><small>É como ela aparece na fila de pedidos e no histórico.</small></label>
      <Escolhe alcances={f.v.alcances} modos={f.v.modos} bind:alcance bind:modo bind:dias />
      <Pin acao="Ligar e ver a chave" pronto={nome.trim().length > 1 && alcance.length > 0} onassina={cria} />
      <button class="bt todo" onclick={() => (vez = 'programa')}>Voltar</button>
    </div>
  {:else if f.v}
    {const cola = $derived(prog.cola?.(f.v.endereco, feita?.chave ?? ''))}
    <div class="pilha surge">
      {#if feita?.chave}<UmaVez nome={cola?.nome ?? `A chave de ${feita.nome}`} valor={cola?.valor ?? feita.chave} foco nota="Leva a chave, que aparece só agora. Se perder, desligue esta e ligue outra." />
      {:else if feita}<p class="erro">Esta chave já foi mostrada. Desligue esta IA e ligue outra.</p>
      {:else if cola}<UmaVez nome={cola.nome} valor={cola.valor} foco fica />{/if}
      {#if !cola}<UmaVez nome="O endereço" valor={f.v.endereco} fica foco={prog.entra} />{/if}
      <ol class="faz">{#each prog.passos as t, i (t)}<li class="sobe" style:--i={i}><i>{i + 1}</i><span>{t}</span></li>{/each}</ol>
      <p class="apoio">O programa pode mudar o nome dos botões dele. {prog.entra ? 'O que ela alcança e como age, você escolhe na tela que vai abrir aqui, com o seu PIN.' : 'Trate a chave como uma senha: quem tem a chave entra.'}</p>
      <button class="bt todo" onclick={() => { vez = 'lista'; feita = null; void f.olha(); }}>Pronto</button>
    </div>
  {/if}
{/if}

<style>
  .pilha {
    gap: 16px;
  }
  ul > li {
    padding: 13px 0;
    border-top: 1px solid var(--linha);
  }
  ul > li:last-child {
    border-bottom: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
  ul p {
    margin-top: 3px;
  }
  ul p span,
  .modo,
  .pe {
    color: var(--tinta-2);
  }
  .modo {
    flex: none;
    font-size: 13px;
  }
  .pe {
    min-height: 34px;
    font-size: 13px;
  }
  .pe .bt:last-child {
    margin-right: -10px;
  }
  em {
    color: var(--atencao);
    font-style: normal;
    font-weight: 600;
  }
  .calmo {
    color: inherit;
    font-weight: 400;
  }
  .fila {
    display: flex;
    align-items: center;
    min-height: 48px;
    padding: 8px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .corte,
  .fez {
    margin-top: 8px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .corte {
    display: grid;
    gap: 12px;
  }
  .fez li {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 12px;
    padding: 6px 0;
    font-size: 13px;
  }
  .fez li + li {
    border-top: 1px solid var(--linha);
  }
  .fez time,
  .fez li > :last-child {
    color: var(--tinta-2);
  }
  .fez .mal {
    color: var(--atencao);
    font-weight: 600;
  }
  .fez small {
    display: block;
    color: var(--tinta-2);
  }
  /* Os três passos num fio só: a gota anda por ele. */
  .passos {
    display: flex;
    gap: 6px;
  }
  .passos li {
    flex: 1;
    color: var(--tinta-3);
    font-size: 13px;
  }
  .passos i {
    display: block;
    height: 3px;
    margin-bottom: 7px;
    border-radius: 2px;
    background: linear-gradient(var(--cor) 0 0) no-repeat var(--linha-forte);
    background-size: 0 100%;
    transition: background-size 320ms var(--curva);
  }
  .passos :is(.foi, .vez) i {
    background-size: 100% 100%;
  }
  .passos .vez {
    color: var(--tinta);
    font-weight: 600;
  }
  .programas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 8px;
  }
  .programas label {
    display: grid;
    align-content: center;
    min-height: 64px;
    padding: 10px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    cursor: pointer;
    transition: border-color 180ms, background-color 180ms;
  }
  .programas label:hover {
    background: var(--nevoa);
  }
  .programas .vez {
    border-color: var(--cor);
    background: var(--suave);
  }
  .programas label:has(:focus-visible) {
    outline: 2px solid var(--tinta);
    outline-offset: 2px;
  }
  .programas input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .programas small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .faz li {
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding: 9px 0;
  }
  .faz i {
    flex: none;
    width: 22px;
    color: var(--tinta-2);
    font-style: normal;
    font-weight: 600;
  }
</style>
