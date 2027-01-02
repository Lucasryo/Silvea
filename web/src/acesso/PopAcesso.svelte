<script lang="ts">
  import { untrack } from 'svelte';
  import Entrega from './Entrega.svelte';
  import { alertas, aMais, conta, DIZ_CARGO, efetivas, estado, extrasFicam, GRUPOS, igual, noCargo, OFERECE, podeDar, podeDeixar, senhaNova, vira, type Acesso, type QuemDa } from './permissoes';
  import DoProfissional from '../cadastro/DoProfissional.svelte';
  import Item from '../config/Item.svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { AUMENTAR, podeAumentar } from '../ligacoes/cheio';
  import Chave from '../modulos/Chave.svelte';
  import { CARGOS } from '../modulos/regra';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { doSistema, TELAS } from '../nucleo/telas';
  import { primeiro, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Desfazer from '../pecas/Desfazer.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Atende } from '../primeiro/passos';
  import Acha from '../pecas/novas/Acha.svelte';

  /** O acesso de uma pessoa. O cargo é o ponto de partida; o que foge dele fica marcado, e nada muda antes de guardar. */
  interface Props { p: PessoaDaEquipe; de: Origem | undefined; comeca: Acesso | null; onfecha: (sobrou: Acesso | null) => void; ontroca: (n: PessoaDaEquipe) => void; onvelha: () => Promise<void> }
  const { p, de, comeca, onfecha, ontroca, onvelha }: Props = $props();
  let novo = $state.raw<Acesso | null>(untrack(() => comeca));
  let busca = $state('');
  let indo = $state(false);
  let pop = $state.raw<{ q: 'cargo' | 've' | 'nome' | 'sai' | 'fator' | 'papel' | 'agenda' | 'mudou' | 'senha'; de: Origem; atende?: Id } | null>(null);
  let turno = $state.raw<{ a: Atende; de: Origem } | null>(null);
  let nome = $state('');
  /** O que a pessoa tinha a mais no cargo de antes sai junto, a não ser que alguém diga que fica. */
  let tiraExtras = $state(true);
  const noOutro = (cargo: Acesso['cargo']): Acesso => noCargo(tiraExtras && cargo !== a.cargo ? { ...a, mais: [] } : a, cargo);
  /** A senha que acabou de ser dada. Some quando a janela fecha: não há como ver de novo. */
  let dada = $state.raw<{ nome: string; email: string; senha: string } | null>(null);
  const eu = $derived(sessao.eu!.usuario.id);
  const antes = $derived<Acesso>({ cargo: p.cargo, mais: p.mais, menos: p.menos, ...(p.atende && { atende: true }) });
  const a = $derived(novo ?? antes);
  const mudou = $derived(Boolean(novo && !igual(novo, antes)));
  const minha = $derived(p.id === eu);
  const quem = $derived<QuemDa>({ cargo: sessao.eu!.usuario.cargo, tem: sessao.eu!.permissoes });
  /** Quem dá acessos só a gerência muda, e quem dá senha responde por tudo o que ela abre. */
  const daGerencia = $derived(quem.cargo !== 'Gerencia' && (p.cargo === 'Gerencia' || p.permissoes.includes('GerenciarUsuarios')));
  const cuida = $derived(!daGerencia && p.permissoes.every((x) => podeDar(quem, x)));
  const travada = $derived(minha || !p.ativo || daGerencia);
  const nomeCargo = (c: string): string => CARGOS.find((x) => x.v === c)?.t ?? c;
  const difere = $derived([conta(a.mais) && `${conta(a.mais)} a mais`, conta(a.menos) && `${conta(a.menos)} a menos`].filter(Boolean).join(' e '));
  const diferenca = $derived(difere + (difere ? ` que ${nomeCargo(a.cargo)}` : `Igual a ${nomeCargo(a.cargo)}`));
  const muda = (x: string): void => void (novo = vira(a, x));
  async function manda(alvo: PessoaDaEquipe, corpo: object): Promise<PessoaDaEquipe | null> {
    indo = true;
    try {
      const n = await pede<PessoaDaEquipe>('PATCH', `/equipe/${alvo.id}`, { versao: alvo.versao, ...corpo, ...('cargo' in corpo && extrasFicam(corpo as Acesso, alvo) && { extras_ficam: true }) });
      ontroca(n);
      return n;
    } catch (e) {
      avisos.ruim(recado(e), podeAumentar(e) ? () => rota.vai(AUMENTAR) : undefined, 'Aumentar o plano');
      if (ehErro(e, 'versao_antiga')) await onvelha();
      return null;
    } finally {
      indo = false;
    }
  }
  async function guarda(): Promise<void> {
    const de = p, era = antes;
    const n = await manda(de, novo!);
    if (!n) return;
    novo = null;
    avisos.mostra(`Acesso de ${primeiro(de.nome)} mudado. A pessoa entra de novo já com ele.`, podeDeixar(quem, era, { cargo: n.cargo, mais: n.mais, menos: n.menos, ...(n.atende && { atende: true }) }) ? () => void manda(n, era) : undefined);
  }
  /** Quem atende tem uma ficha à parte, com conselho e RQE. É ela que sai no papel. */
  async function papel(quem: Id, de: Origem, q: 'papel' | 'horario' = 'papel'): Promise<void> {
    try {
      const l = (await le<{ itens: Atende[] }>('/profissionais')).itens;
      const x = l.find((y) => y.usuario?.id === quem);
      if (x && q === 'horario') turno = { a: x, de };
      else if (x) pop = { q: 'papel', de, atende: x.id };
      // Tem acesso e ainda não tem agenda: cria ali mesmo, e o carimbo abre em seguida.
      else pop = { q: 'agenda', de };
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  /** O que ela criou e continuaria valendo. Sai tudo junto, menos o que alguém desmarcar. */
  interface Deixado { id: Id; tipo: 'chave' | 'ia' | 'calendario' | 'aviso' | 'aparelho'; nome: string }
  const DO_TIPO: Record<Deixado['tipo'], string> = { chave: 'Chave de outro sistema', ia: 'IA ligada', calendario: 'Calendário com endereço secreto', aviso: 'Aviso para outro sistema', aparelho: 'Aparelho que manda imagem' };
  let deixou = $state.raw<Deixado[] | null>(null);
  let fica = $state.raw<Id[]>([]);
  const abreSaida = (de: Origem): void => {
    deixou = null;
    fica = [];
    pop = { q: 'sai', de };
    void le<{ itens: Deixado[] }>(`/equipe/${p.id}/deixou`).then((r) => void (deixou = r.itens), (e: unknown) => { avisos.ruim(recado(e)); pop = null; });
  };
  async function liga(ativo: boolean, fecha?: () => void): Promise<void> {
    const n = await manda(p, { ativo, ...(!ativo && fica.length && { fica }) });
    fecha?.();
    if (n) avisos.mostra(ativo ? `${primeiro(n.nome)} pode entrar de novo.` : `${primeiro(n.nome)} não entra mais. O que fez continua no histórico.`, () => void manda(n, { ativo: !ativo }));
  }
  const grupos = $derived(GRUPOS.map((g) => ({ ...g, v: OFERECE.filter((x) => x.g === g.v && (podeDar(quem, x.id) || ['cargo', 'mais'].includes(estado(antes, x.id))) && (!x.modulo || sessao.tem(x.modulo)) && semAcento(`${g.t} ${x.nome} ${x.diz}`).includes(semAcento(busca))) })).filter((g) => g.v.length));
  /** As telas que a pessoa abriria com o acesso que está na tela agora. */
  const telas = $derived(sessao.como(efetivas(a), () => doSistema(TELAS.filter((t) => t.dentro !== '' && t.pode()))));
</script>

{#snippet barra()}<p class="muda cresce" role="status"><b>{diferenca}</b><small>{primeiro(p.nome)} sai dos aparelhos e entra de novo com o acesso novo.</small></p><button class="bt" onclick={() => (novo = null)}>Desistir</button><button class="bt tinta" disabled={indo} onclick={guarda}>Guardar</button>{/snippet}

<Pop titulo={p.nome} sub={p.email} {de} tipo="gaveta" largura={620} onfecha={() => onfecha(mudou ? novo : null)} pe={mudou ? barra : undefined}>
  {#snippet children()}
    <div class="quem">
      {#if minha}<p class="nota">Este é o seu acesso. Para mudar, peça a outra pessoa da gerência.</p>
      {:else if !p.ativo}<p class="nota linha larga"><span>{primeiro(p.nome)} não entra mais. Nada do que fez se perdeu.</span>{#if !daGerencia}<button class="bt" disabled={indo} onclick={() => liga(true)}>Deixar entrar de novo</button>{/if}</p>
      {:else if travada}<p class="nota">Só a gerência mexe em quem é da gerência ou dá acessos.</p>{/if}
      <div class="caixa">
        <Item nome="Cargo" diz={a.cargo === 'Gerencia' && a.atende ? 'Cuida da casa e também atende' : DIZ_CARGO[a.cargo]}><button class="bt" disabled={travada} onclick={(e) => { tiraExtras = true; pop = { q: 'cargo', de: origemDe(e) }; }}>{nomeCargo(a.cargo)}<Icone nome="baixo" /></button></Item>
        <Item nome="Menu que aparece" diz={telas.length ? `${telas.length === 1 ? '1 tela' : `${telas.length} telas`} com este acesso` : 'Nenhuma tela com este acesso'}><button class="bt" onclick={(e) => (pop = { q: 've', de: origemDe(e) })}>O que {primeiro(p.nome)} vê</button></Item>
        {#if p.ativo && (p.cargo === 'Profissional' || p.cargo === 'Enfermagem')}{#if p.falta_registro}<Item nome="Registro no conselho" diz="Falta. Sem ele, {primeiro(p.nome)} não assina" tom="atencao"><button class="bt tinta" onclick={(e) => void papel(p.id, origemDe(e))}>Pôr o registro</button></Item>
          {:else}<Item nome="Carimbo" diz="Conselho, número e contato que saem no papel"><button class="bt" onclick={(e) => void papel(p.id, origemDe(e))}>Carimbo</button></Item>{/if}
          <Item nome="Horário" diz="Os dias e as horas em que atende"><button class="bt" onclick={(e) => void papel(p.id, origemDe(e), 'horario')}>Mudar</button></Item>
        {:else if p.ativo && p.cargo === 'Gerencia' && sessao.eu!.usuario.cargo === 'Gerencia'}<Item nome="Também atende" diz={p.atende ? 'Tem agenda, e por isso lê e escreve prontuário' : 'Com registro no conselho, ganha agenda e prontuário'}><button class="bt" onclick={(e) => void papel(p.id, origemDe(e))}>{p.atende ? 'Carimbo' : 'Pôr na agenda'}</button></Item>
          {#if p.atende}<Item nome="Horário" diz="Os dias e as horas em que atende"><button class="bt" onclick={(e) => void papel(p.id, origemDe(e), 'horario')}>Mudar</button></Item>{/if}{/if}
        <Item nome="Entrada" diz="{p.fator ? 'Senha e segunda chave no celular' : 'Só com a senha'}. {p.tem_pin ? 'PIN criado' : 'Ainda sem PIN'}">{#if !travada && cuida && p.fator}<button class="bt" onclick={(e) => (pop = { q: 'fator', de: origemDe(e) })}>Perdeu o celular</button>{/if}</Item>
        {#if !travada && cuida}<Item nome="Senha" diz="Esqueceu? Você entrega uma nova e, ao entrar, {primeiro(p.nome)} escolhe a própria."><button class="bt" onclick={(e) => (pop = { q: 'senha', de: origemDe(e) })}>Dar senha nova</button></Item>{/if}
        {#if !travada}<Item nome="Nome" diz={p.nome}><button class="bt" onclick={(e) => { nome = p.nome; pop = { q: 'nome', de: origemDe(e) }; }}>Mudar o nome</button></Item>{/if}
      </div>
      {#each alertas(a) as w (w.id)}<p class="alerta surge"><span class="cresce"><b>{w.titulo}</b>{w.texto}</span>{#if !travada}<button class="bt link" onclick={() => muda(w.tira)}>Tirar</button>{/if}</p>{/each}
      <div class="linha larga quebra"><h3>O que pode fazer</h3><Acha bind:valor={busca} nome="Achar uma permissão" dica="Achar uma permissão" /></div>
      {#each grupos as g (g.v)}
        <section>
          <h4>{g.t}<span>{g.v.filter((x) => ['cargo', 'mais'].includes(estado(a, x.id))).length} de {g.v.length}</span></h4>
          <ul class="caixa">{#each g.v as x (x.id)}{const e = $derived(estado(a, x.id))}
            <li class={e}><span class="cresce"><b>{x.nome}</b><small>{x.diz}</small></span>{#if e === 'mais'}<em class="etiqueta atencao">a mais</em>{:else if e === 'menos'}<em class="etiqueta">a menos</em>{/if}<Chave nome={x.nome} on={e === 'cargo' || e === 'mais'} onmuda={() => { if (travada) avisos.ruim(minha ? 'Ninguém muda o próprio acesso.' : 'Este acesso não muda por aqui.'); else muda(x.id); }} /></li>{/each}</ul>
        </section>
      {:else}<p class="apoio">Nenhuma permissão com "{busca.trim()}".</p>{/each}
      <button class="bt solto" onclick={(e) => (pop = { q: 'mudou', de: origemDe(e) })}>O que mudou aqui</button>
      {#if !travada}<button class="bt critico sai" onclick={(e) => abreSaida(origemDe(e))}>{primeiro(p.nome)} saiu da clínica</button>{/if}
    </div>
  {/snippet}
</Pop>

{#if pop?.q === 'cargo'}
  <Pop titulo="Cargo de {primeiro(p.nome)}" de={pop.de} largura={380} onfecha={() => (pop = null)}>{#snippet children(fecha)}
    {#if conta(a.mais)}<label class="extras"><input type="checkbox" bind:checked={tiraExtras} /><span><b>Tirar também o que tem a mais</b><small>{aMais(a).join(', ')}. {tiraExtras ? 'Sai junto com o cargo de antes.' : 'Continua no cargo novo.'}</small></span></label>{/if}
    <div class="cargos">{#each CARGOS.filter((c) => c.v === antes.cargo || podeDeixar(quem, noOutro(c.v), antes)) as c (c.v)}<button class={{ vez: a.cargo === c.v }} aria-pressed={a.cargo === c.v} onclick={() => { novo = noOutro(c.v); fecha(); }}><b>{c.t}</b><small>{DIZ_CARGO[c.v]}</small></button>{/each}</div>
  {/snippet}</Pop>
{:else if pop?.q === 've'}
  <Pop titulo="O menu de {primeiro(p.nome)}" sub={mudou ? 'Já com o que você mudou, antes de guardar.' : 'O que aparece quando a pessoa entra.'} de={pop.de} largura={320} onfecha={() => (pop = null)}>
    {#snippet children()}<ul class="menu">{#each telas as t, i (t.raiz)}<li class={['sobe', { filha: t.dentro }]} style:--i={i}>{t.nome}</li>{:else}<li class="apoio">Nenhuma tela. Ligue ao menos Ver a agenda.</li>{/each}</ul>{/snippet}
  </Pop>
{:else if pop?.q === 'nome'}
  <Pop titulo="Nome" de={pop.de} largura={360} onfecha={() => (pop = null)}>{#snippet children(fecha)}<form class="pilha" onsubmit={async (e) => { e.preventDefault(); if (await manda(p, { nome: nome.trim() })) fecha(); }}><input class="entrada" aria-label="Nome" maxlength="120" data-foco bind:value={nome} /><button class="bt tinta todo" disabled={indo || nome.trim().length < 2}>Guardar</button></form>{/snippet}</Pop>
{:else if pop?.atende}
  <Pop titulo="{primeiro(p.nome)} no papel" sub="Toque em qualquer parte do carimbo para mudar." de={pop.de} largura={390} onfecha={() => (pop = null)}>{#snippet children()}<DoProfissional id={pop!.atende!} />{/snippet}</Pop>
{:else if pop?.q === 'agenda'}
  {#await import('../cadastro/PopAtende.svelte') then { default: PopAtende }}<PopAtende livres={[]} comeca={p} de={pop!.de} onfecha={() => pop?.q === 'agenda' && (pop = null)} onpronto={(x) => { pop = { q: 'papel', de: pop!.de, atende: x.id }; void onvelha(); }} />{/await}
{:else if pop?.q === 'mudou'}
  <Pop titulo="O que mudou" sub={p.nome} tipo="gaveta" largura={460} de={pop.de} onfecha={() => (pop = null)}>{#snippet children()}{#await import('../desfazer/Historia.svelte') then { default: Historia }}<Historia filtro="alvo_id={p.id}" vazio="Nada mudou neste acesso ainda." />{/await}{/snippet}</Pop>
{:else if pop?.q === 'fator'}
  <Desfazer rotulo="O que muda" titulo="Tirar a segunda chave de {primeiro(p.nome)}?" sub="Confirme com a pessoa, por voz ou ao vivo. Pedido por mensagem pode ser golpe." volta={['A entrada volta a ser só com a senha.']} junto={['Os aparelhos onde a pessoa está dentro fecham agora.', 'Os códigos de reserva param de valer.']} pede="pin" acao="Tirar a segunda chave" de={pop.de} onfecha={() => (pop = null)} onfaz={async (o) => { const alvo = p; await pede('POST', `/equipe/${alvo.id}/fator/zerar`, o); await onvelha(); avisos.mostra(`${primeiro(alvo.nome)} entra só com a senha e pode ligar outro celular.`); }} />
{:else if pop?.q === 'senha'}
  <Desfazer rotulo="O que muda" titulo="Dar senha nova a {primeiro(p.nome)}?" sub="Confirme com a pessoa, por voz ou ao vivo. Pedido por mensagem pode ser golpe." volta={['A senha de agora para de valer.']} junto={['Todos os aparelhos onde a pessoa está dentro fecham agora.']} fica={[p.fator ? 'O PIN e a segunda chave no celular são os mesmos.' : 'O PIN é o mesmo.', ...(p.atende || p.permissoes.includes('VerProntuario') ? ['Para assinar, a própria pessoa confirma que é ela. A sua senha não basta.'] : [])]} pede="pin" acao="Dar a senha nova" de={pop.de} onfecha={() => pop?.q === 'senha' && (pop = null)} onfaz={async (o) => { const alvo = p, senha = senhaNova(); await pede('POST', `/equipe/${alvo.id}/senha`, { ...o, senha }); dada = { nome: alvo.nome, email: alvo.email, senha }; await onvelha(); }} />
{:else if pop?.q === 'sai'}
  <Pop titulo="{primeiro(p.nome)} saiu da clínica?" de={pop.de} largura={380} onfecha={() => (pop = null)}>{#snippet children(fecha)}<ul class="efeito"><li>Os aparelhos dessa pessoa fecham na hora.</li><li>O que ela escreveu e assinou continua com o nome dela.</li><li>Dá para deixar entrar de novo quando quiser.</li></ul>
    {#if deixou?.length}<fieldset class="deixou surge"><legend>O que {primeiro(p.nome)} criou e para junto</legend>{#each deixou as d (d.id)}<label class="linha"><input type="checkbox" checked={!fica.includes(d.id)} onchange={(e) => (fica = e.currentTarget.checked ? fica.filter((x) => x !== d.id) : [...fica, d.id])} /><span class="cresce"><b>{d.nome}</b><small>{DO_TIPO[d.tipo]}{fica.includes(d.id) ? '. Continua, e passa a ser sua' : ''}</small></span></label>{/each}<p class="apoio">Parou, não volta: é preciso criar outra.</p></fieldset>{/if}
    <button class="bt critico todo" data-foco disabled={indo || !deixou} onclick={() => liga(false, fecha)}>Encerrar o acesso</button>{/snippet}</Pop>{/if}
{#if turno}{#await import('../config/PopTurno.svelte') then { default: PopTurno }}<PopTurno a={turno!.a} de={turno!.de} onfecha={() => (turno = null)} onpronto={() => {}} />{/await}{/if}
{#if dada}<Pop capa="ficha" titulo="Entregue a {primeiro(dada.nome)}" sub="A senha aparece só agora." tipo="centro" largura={440} onfecha={() => (dada = null)}>{#snippet children(fecha)}<Entrega {...dada!} volta onentregue={fecha} />{/snippet}</Pop>{/if}

<style>
  .extras {
    display: flex;
    gap: 10px;
    margin-bottom: 12px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    cursor: pointer;
  }
  .extras input {
    width: 18px;
    height: 18px;
    margin-top: 1px;
    accent-color: var(--cor);
  }
  .quem {
    display: grid;
    gap: 14px;
  }
  .caixa {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .nota,
  .alerta {
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .alerta {
    display: flex;
    align-items: center;
    gap: 12px;
    background: var(--atencao-suave);
  }
  .alerta b {
    display: block;
    color: var(--atencao);
  }
  .alerta > :global(svg) {
    color: var(--atencao);
  }
  h3 {
    font-size: 15px;
  }
  h4 {
    display: flex;
    justify-content: space-between;
    margin: 4px 2px 7px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
  }
  h4 span {
    font-weight: 400;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 50px;
    padding: 6px 8px 6px 14px;
  }
  li b {
    font-weight: 550;
  }
  .caixa li + li {
    border-top: 1px solid var(--linha);
  }
  em {
    font-style: normal;
  }
  .sai {
    justify-self: start;
  }
  .muda {
    line-height: 1.35;
  }
  .cargos {
    display: grid;
    gap: 2px;
    margin: 0 -10px;
  }
  .cargos button {
    min-height: 48px;
    padding: 8px 12px;
    border-radius: var(--r);
  }
  .cargos button:hover {
    background: var(--nevoa);
  }
  .cargos button.vez {
    background: var(--suave);
  }
  .menu li {
    min-height: 34px;
    padding: 0;
    font-weight: 500;
  }
  .menu .filha {
    min-height: 28px;
    padding-left: 34px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .menu .filha :global(svg) {
    display: none;
  }
  .deixou {
    display: grid;
    gap: 2px;
    margin: 0 0 18px;
    padding: 0;
    border: 0;
  }
  .deixou legend {
    margin-bottom: 6px;
    font-weight: 600;
  }
  .deixou label {
    gap: 12px;
    min-height: 44px;
    cursor: pointer;
  }
  .deixou input {
    width: 18px;
    height: 18px;
    accent-color: var(--tinta);
  }
  .deixou .apoio {
    margin-top: 6px;
  }
  .efeito {
    display: grid;
    gap: 8px;
    margin: 0 0 18px;
    padding-left: 18px;
    list-style: disc;
  }
  .efeito li {
    display: list-item;
    min-height: 0;
    padding: 0;
  }
</style>
