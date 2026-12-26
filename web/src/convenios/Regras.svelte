<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { noCampo, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import { corpoFicha, motivo } from './regra';
  import type { Ficha, ServicoDele } from './tipos';

  /** O contrato desenhado: os prazos são o caminho entre um passo e outro, e cada serviço diz o que pede e quanto paga. */
  interface Props { f: Ficha; onmudou: (f: Ficha) => void; onvelha: () => void; /** Há o que guardar: a tela não relê por cima. */ sujo: boolean }
  let { f, onmudou, onvelha, sujo = $bindable() }: Props = $props();
  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  const CAMINHOS = [
    { nome: 'Quando corre bem', passos: ['Atendimento', 'Envio', 'Pagamento'], prazos: ['enviar_em', 'paga_em'] },
    { nome: 'Quando negam', passos: ['Recusa', 'Contestação', 'Resposta'], prazos: ['contestar_em', 'responde_em'] },
  ] as const;
  type Prazo = (typeof CAMINHOS)[number]['prazos'][number];
  const TODOS: Prazo[] = ['enviar_em', 'paga_em', 'contestar_em', 'responde_em'];
  const texto = (n: number | null): string => (n === null ? '' : String(n));
  const deF = (x: Ficha): { prazos: Record<Prazo, string>; entrega: string; uteis: boolean; passa: boolean } => ({ prazos: Object.fromEntries(TODOS.map((k) => [k, texto(x[k])])) as Record<Prazo, string>, entrega: texto(x.dia_entrega), uteis: x.dias_uteis, passa: x.cai_no_util });
  const doServico = (s: ServicoDele): { senha: boolean; papel: string; codigo: string; preco: number | null } => ({ senha: s.pede_senha, papel: s.papel ?? '', codigo: s.codigo ?? '', preco: s.preco });
  // svelte-ignore state_referenced_locally
  let c = $state(deF(f));
  // svelte-ignore state_referenced_locally
  let s = $state<Record<Id, ReturnType<typeof doServico>>>(Object.fromEntries(f.servicos.map((x) => [x.procedimento_id, doServico(x)])));
  let desde = $state<Dia | ''>(sessao.hoje);
  let erro = $state('');
  let indo = $state(false);
  const numero = (t: string): number | null => (/^\d{1,3}$/.test(t.trim()) ? Number(t) : null);
  const ruim = $derived(TODOS.some((k) => c.prazos[k].trim() && !(numero(c.prazos[k]) && numero(c.prazos[k])! <= 730)) || Boolean(c.entrega.trim() && !(numero(c.entrega) && numero(c.entrega)! <= 31)));
  const mudaPrazo = $derived(JSON.stringify(c) !== JSON.stringify(deF(f)));
  const mudaPede = $derived(f.servicos.filter((x) => { const y = s[x.procedimento_id]; return y && (y.senha !== x.pede_senha || y.papel.trim() !== (x.papel ?? '') || y.codigo.trim() !== (x.codigo ?? '')); }));
  const mudaPreco = $derived(f.servicos.filter((x) => s[x.procedimento_id] && s[x.procedimento_id]!.preco !== x.preco));
  const mudou = $derived(mudaPrazo || mudaPede.length > 0 || mudaPreco.length > 0);
  $effect(() => void (sujo = mudou));
  const diz = $derived([mudaPrazo && 'prazos', mudaPede.length && `o que ${plural(mudaPede.length, 'serviço pede', 'serviços pedem')}`, mudaPreco.length && plural(mudaPreco.length, 'preço', 'preços')].filter(Boolean).join(', '));
  function desfaz(): void {
    c = deF(f);
    s = Object.fromEntries(f.servicos.map((x) => [x.procedimento_id, doServico(x)]));
    erro = '';
  }
  async function guarda(): Promise<void> {
    if (indo || ruim || !mudou || (mudaPreco.length && !desde)) return;
    indo = true;
    erro = '';
    const b = `/convenios/${f.id}`;
    // O que cada passo guarda deixa de ser mudança: se um falhar, os outros já valem e só ele fica na barra.
    const pedem = mudaPede.map((x) => ({ procedimento_id: x.procedimento_id, pede_senha: s[x.procedimento_id]!.senha, papel: s[x.procedimento_id]!.papel.trim() || null, codigo: s[x.procedimento_id]!.codigo.trim() || null }));
    const precos = mudaPreco.map((x) => ({ procedimento_id: x.procedimento_id, preco: s[x.procedimento_id]!.preco }));
    let acertou = 0;
    try {
      if (mudaPrazo) onmudou(await pede<Ficha>('PUT', `${b}/ficha`, corpoFicha(f, { ...Object.fromEntries(TODOS.map((k) => [k, numero(c.prazos[k])])), dia_entrega: numero(c.entrega), dias_uteis: c.uteis, cai_no_util: c.passa })));
      if (pedem.length) onmudou(await pede<Ficha>('PUT', `${b}/servicos`, { itens: pedem }));
      if (precos.length) {
        const x = await pede<Ficha>('POST', `${b}/precos`, { de: desde, itens: precos });
        acertou = x.mudaram ?? 0;
        onmudou(x);
        // Preço que só vale mais adiante não é o de hoje: o campo volta ao que vale agora.
        for (const y of x.servicos) if (s[y.procedimento_id]) s[y.procedimento_id]!.preco = y.preco;
      }
      avisos.mostra(acertou ? `Regras guardadas, e ${plural(acertou, 'atendimento acertado', 'atendimentos acertados')}` : precos.length && desde > sessao.hoje ? `Regras guardadas. O preço vale a partir de ${diaCurto(desde)}` : 'Regras guardadas. Já valem para quem marcar');
      desde = sessao.hoje;
    } catch (e) {
      const velha = ehErro(e, 'versao_antiga');
      erro = velha ? 'Alguém mexeu nesta ficha agora. Confira o que mudou e guarde de novo.' : recado(e);
      if (velha) onvelha();
    }
    indo = false;
  }
  const preco = (x: ServicoDele): string => [x.preco === null ? '' : `Desde ${diaCheio(x.desde!)}. Tabela ${reais(x.tabela)}`, x.depois_em ? `Em ${diaCurto(x.depois_em)} passa a ${x.depois === null ? 'tabela' : reais(x.depois)}` : ''].filter(Boolean).join('. ');
</script>

<form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(); }}>
  <section class="prazos" aria-label="Prazos do contrato">
    {#each CAMINHOS as k, i (k.nome)}
      <fieldset disabled={!pode} class={{ negam: i === 1 }}>
        <legend>{k.nome}</legend>
        <div class="via">
          {#each k.passos as p, j (p)}
            <span class="passo">{p}</span>
            {#if k.prazos[j]}{const q = $derived(k.prazos[j]!)}<label class={['prazo', { tem: c.prazos[q].trim() }]}><span class="so-leitor">De {p.toLowerCase()} até {k.passos[j + 1]!.toLowerCase()}, em dias</span><span class="cx"><input class="entrada" inputmode="numeric" maxlength="3" autocomplete="off" placeholder="sem prazo" bind:value={c.prazos[q]} />{#if c.prazos[q].trim()}<i>{Number(c.prazos[q]) === 1 ? 'dia' : 'dias'}</i>{/if}</span></label>{/if}
          {/each}
        </div>
      </fieldset>
    {/each}
    <fieldset class="conta" disabled={!pode}>
      <legend class="so-leitor">Como os dias contam</legend>
      <label class="sim"><input type="checkbox" bind:checked={c.uteis} /><span>Contam só dias úteis</span></label>
      {#if !c.uteis}<label class="sim"><input type="checkbox" bind:checked={c.passa} /><span>Fim de semana e feriado passam ao dia útil</span></label>{/if}
      <label class="entrega"><span>Entrega no dia</span><input class="entrada" inputmode="numeric" maxlength="2" autocomplete="off" placeholder="qualquer" bind:value={c.entrega} /><span>de cada mês</span></label>
    </fieldset>
    {#if ruim}<p class="erro" role="alert">Os prazos vão de 1 a 730 dias, e o dia da entrega de 1 a 31.</p>{/if}
  </section>

  <section>
    <div class="topo"><h3>O que cada serviço pede e quanto pagam</h3><p class="apoio">{pal.sozinho ? 'Aparece ao marcar e antes de encerrar.' : 'A recepção vê isto ao marcar, e quem atende, antes de encerrar.'}</p></div>
    {#if f.servicos.length}
      <div class="servicos">
        <p class="cab" aria-hidden="true"><span>Serviço</span><span>Senha</span><span>Papel que vai junto</span><span>Código deles</span><span>Pagam</span></p>
        {#each f.servicos as x (x.procedimento_id)}{const y = $derived(s[x.procedimento_id])}
          {#if y}<fieldset class="um" disabled={!pode}>
            <legend class="so-leitor">{x.nome}</legend>
            <span class="nome"><b>{x.nome}</b>{#if preco(x)}<small>{preco(x)}</small>{/if}</span>
            <label class="sim senha"><input type="checkbox" bind:checked={y.senha} /><span>{y.senha ? 'Pede' : 'Não pede'}</span></label>
            <input class="entrada papel" maxlength="200" autocomplete="off" placeholder={pode ? 'Nenhum papel' : ''} aria-label="Papel que vai junto com {x.nome}" bind:value={y.papel} />
            <input class="entrada codigo" maxlength="40" autocomplete="off" placeholder={pode ? 'Sem código' : ''} aria-label="Código de {x.nome} neste convênio" bind:value={y.codigo} />
            <span class="quanto">{#if pode}<CampoReais escondido vazio={noCampo(x.tabela)} rotulo="Quanto {f.nome} paga por {x.nome}" valor={y.preco} onmuda={(v) => (y.preco = v)} />{:else}<b>{reais(x.preco ?? x.tabela)}</b>{/if}</span>
          </fieldset>{/if}
        {/each}
      </div>
      {#if pode}<p class="miudo pe">Preço vazio vale o da tabela da clínica, em cinza.</p>{/if}
    {:else}<p class="apoio">Nenhum serviço cadastrado na clínica ainda.</p>{/if}
  </section>

  {#if f.motivos.length}
    <section><div class="topo"><h3>Por que mais negam</h3><p class="apoio">Nos últimos doze meses. É aqui que uma regra evita a próxima recusa.</p></div>
      <ul class="motivos">{#each f.motivos as m (m.motivo)}<li><b class="cresce">{motivo(m.motivo)}</b><span class="apoio">{plural(m.vezes, 'vez', 'vezes')}{m.voltou ? `, voltaram ${reais(m.voltou)}` : ''}</span><b class="num">{reais(m.valor)}</b></li>{/each}</ul></section>
  {/if}

  {#if mudou && pode}
    <div class="barra sobe" role="region" aria-label="Mudanças por guardar">
      {#if mudaPreco.length}<Quando nome="O preço vale a partir de" opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: `${sessao.hoje.slice(0, 7)}-01`, t: 'Começo do mês' }]} valor={desde} onmuda={(d) => (desde = d)} />{/if}
      <div class="linha"><p class="cresce">Mudou {diz}.</p><button type="button" class="bt solto" disabled={indo} onclick={desfaz}>Voltar atrás</button><button class="bt tinta" disabled={indo || ruim || Boolean(mudaPreco.length && !desde)}>{#if indo}<span class="girando"></span>{/if}Guardar</button></div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {:else if erro}<p class="erro" role="alert">{erro}</p>{/if}
</form>

<style>
  form {
    gap: 26px;
  }
  fieldset {
    min-width: 0;
  }
  .prazos {
    display: grid;
    gap: 20px;
    padding: 20px 22px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  legend {
    margin-bottom: 10px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  /* O prazo é a distância entre dois passos: o campo mora em cima da linha que os liga. */
  .via {
    display: flex;
    align-items: center;
  }
  .passo {
    position: relative;
    flex: none;
    min-width: 112px;
    padding-left: 20px;
    font-weight: 600;
  }
  .passo::before {
    position: absolute;
    top: 50%;
    left: 0;
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: var(--cor);
    translate: 0 -50%;
    content: '';
  }
  .negam .passo::before {
    background: var(--tinta-3);
  }
  .prazo {
    position: relative;
    display: grid;
    flex: 1;
    place-items: center;
    min-width: 130px;
    margin-right: 14px;
  }
  .prazo::before {
    position: absolute;
    top: 50%;
    right: 0;
    left: 0;
    height: 2px;
    background: repeating-linear-gradient(90deg, var(--linha-forte) 0 4px, transparent 4px 9px);
    content: '';
  }
  .prazo::after {
    position: absolute;
    top: 50%;
    right: 0;
    left: 0;
    height: 2px;
    background: var(--cor);
    transform: scaleX(0);
    transform-origin: 0 50%;
    transition: transform 420ms var(--curva);
    content: '';
  }
  .tem::after {
    transform: none;
  }
  .negam .prazo::after {
    background: var(--tinta-3);
  }
  .cx {
    position: relative;
    z-index: 1;
    width: 116px;
    padding-inline: 8px;
    background: var(--papel);
  }
  .cx .entrada {
    height: var(--alvo);
    min-height: 0;
    padding-block: 0;
    text-align: center;
  }
  .tem .cx .entrada {
    padding-right: 44px;
    font-weight: 600;
  }
  .cx i {
    position: absolute;
    top: 50%;
    right: 20px;
    color: var(--tinta-2);
    font-size: 13px;
    font-style: normal;
    translate: 0 -50%;
    pointer-events: none;
  }
  .conta {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 26px;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
  }
  .sim,
  .entrega {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: var(--alvo);
  }
  .sim input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .entrega .entrada {
    width: 84px;
    height: var(--alvo);
    min-height: 0;
    padding-block: 0;
    text-align: center;
  }
  .topo {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 14px;
    margin-bottom: 10px;
  }
  .servicos {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .cab,
  .um {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) 104px minmax(0, 1.2fr) minmax(0, 0.8fr) 136px;
    align-items: center;
    gap: 14px;
    padding: 8px 18px;
  }
  .cab {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .um {
    border-top: 1px solid var(--linha);
  }
  .um .entrada {
    min-width: 0;
    min-height: var(--alvo);
  }
  /* Quieto até alguém chegar perto: vinte linhas de campo com borda cansam a vista. */
  @media (hover: hover) {
    .papel:placeholder-shown:not(:focus),
    .codigo:placeholder-shown:not(:focus) {
      border-color: transparent;
      background: none;
    }
    .um:hover .papel:placeholder-shown,
    .um:hover .codigo:placeholder-shown {
      border-color: var(--linha-forte);
    }
  }
  .um:disabled .entrada {
    border-color: transparent;
    background: none;
  }
  .nome b {
    display: block;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .nome small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .senha span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .senha:has(:checked) span {
    color: var(--tinta);
    font-weight: 550;
  }
  .pe {
    margin-top: 8px;
  }
  .motivos li {
    display: flex;
    align-items: baseline;
    gap: 14px;
    padding: 9px 2px;
    border-top: 1px solid var(--linha);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .barra {
    position: sticky;
    bottom: calc(14px + var(--menu));
    z-index: 3;
    /* O canto de baixo é da gota. */
    margin-right: 72px;
    display: grid;
    gap: 12px;
    padding: 12px 12px 12px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra-alta);
  }
  @media (max-width: 900px) {
    .cab {
      display: none;
    }
    .um {
      grid-template-columns: minmax(0, 1fr) 128px;
      gap: 8px 12px;
      padding: 14px 16px;
    }
    .um:first-of-type {
      border-top: 0;
    }
    .quanto {
      grid-row: 1;
      grid-column: 2;
    }
    .senha {
      grid-column: 1 / -1;
    }
    .senha span::after {
      content: ' senha';
    }
  }
  @media (max-width: 700px) {
    .prazos {
      padding: 16px 16px 10px;
    }
    .via {
      display: grid;
      justify-items: start;
    }
    .prazo {
      min-width: 0;
      margin: 0 0 0 5px;
      padding: 9px 0 9px 15px;
      place-items: center start;
    }
    .prazo::before,
    .prazo::after {
      inset: -3px auto -3px -1px;
      width: 2px;
      height: auto;
      background: linear-gradient(var(--linha-forte), var(--linha-forte));
    }
    .prazo::after {
      background: var(--cor);
      transform: scaleY(0);
      transform-origin: 50% 0;
    }
    .tem::after {
      transform: none;
    }
    .cx {
      padding: 0;
    }
    .cx i {
      right: 12px;
    }
    .tem .cx .entrada {
      padding-right: 40px;
    }
    .barra {
      bottom: calc(78px + var(--menu));
      margin-right: 0;
    }
    .barra .linha {
      flex-wrap: wrap;
    }
    .barra p {
      flex-basis: 100%;
    }
    .barra .bt {
      flex: 1;
    }
  }
</style>
