<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Documento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import PopLink from '../pecas/PopLink.svelte';
  import { porQueAMao } from '../certificado/regra';
  import VerPapel from '../papel/VerPapel.svelte';
  import { Papelada } from './estado.svelte';
  import Folha from './Folha.svelte';
  import { chave, pedacos, situacao, sozinho } from './texto';

  const { inicial }: { inicial: Documento } = $props();
  // svelte-ignore state_referenced_locally
  const p = new Papelada(inicial);
  const d = $derived(p.dados);
  const nome = $derived(d.paciente.nome_social ?? d.paciente.nome);
  const clinica = $derived(sessao.clinica!);
  const h = (q: string): string => horaDe(q, sessao.fuso);
  const quando = (q: string): string => `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, ${h(q)}`;
  let pop = $state<{ q: 'emite' | 'papel' | 'link' | 'cancela' | 'descarta'; de: Origem } | null>(null);
  let mexeTexto = $state(false);
  let cid = $state(false);
  let pedeCid = $state(false);
  let motivo = $state('');

  /** Lacuna sem resposta na tela, mesmo antes de o servidor confirmar. */
  const campos = $derived([...new Map(pedacos(p.folha.base).flatMap((x) => ('campo' in x ? [[chave(x.campo), x.campo] as const] : []))).entries()]);
  const falta = $derived(campos.filter(([c]) => !p.folha.campos[c]?.trim() && !p.sozinhos[c]).map(([, n]) => n));
  const citaCid = $derived(pedeCid || /\bcid(-?1[01])?\b/i.test(p.folha.base.replace(/\[[^\]]*\]/g, '') + Object.values(p.folha.campos).join(' ')));
  const paciente = $derived(d.assina === 'paciente' || d.assina === 'os_dois');
  const s = $derived(situacao(d, h));
  const trilha = $derived([
    { t: 'Escrito', s: `${d.por}, ${quando(d.criado_em)}`, ok: true },
    { t: 'Emitido', s: d.emitido_em ? quando(d.emitido_em) : 'Falta', ok: Boolean(d.emitido_em) },
    ...(d.link || d.visto_em || paciente ? [{ t: 'Lido no celular', s: d.visto_em ? quando(d.visto_em) : d.link ? 'O endereço foi criado e ainda não abriu' : 'Ainda não', ok: Boolean(d.visto_em) }] : []),
    ...(paciente ? [{ t: 'Assinado pelo paciente', s: d.paciente_assinou_em ? `${d.paciente_assinatura?.nome ?? nome}, ${quando(d.paciente_assinou_em)}` : 'Espera a assinatura', ok: Boolean(d.paciente_assinou_em) }] : []),
    ...(d.cancelado_em ? [{ t: 'Cancelado', s: `${quando(d.cancelado_em)}. ${d.cancelado_motivo ?? ''}`, ok: false }] : []),
  ]);
  onMount(() => {
    const volta = (): void => p.acorda();
    const some = (): void => void (document.hidden && p.despede());
    const larga = aoVivo.ouve('mudou', (x) => {
      const m = x as Mudou;
      if (m.tipo !== 'documento' || m.id !== d.id || m.versao <= d.versao) return;
      const antes = d.situacao;
      void p.recarrega().then(() => {
        if (antes === 'aguarda_paciente' && d.situacao === 'assinado') {
          if (pop?.q === 'link') pop = null;
          festa.mostra(`${primeiro(nome)} assinou`, d.titulo);
        }
      }, () => {});
    });
    const de_novo = aoVivo.ouve('recarregue', () => void p.recarrega().catch(() => {}));
    addEventListener('online', volta);
    document.addEventListener('visibilitychange', some);
    addEventListener('pagehide', some);
    return () => {
      larga();
      de_novo();
      removeEventListener('online', volta);
      document.removeEventListener('visibilitychange', some);
      removeEventListener('pagehide', some);
      p.larga();
    };
  });
  const vaiAte = (campo: string): void => document.getElementById(`campo-${chave(campo)}`)?.focus();
  const ESTADO = $derived({ salvo: 'Salvo', salvando: 'Salvando', sem_conexao: 'Sem conexão, guardado aqui', conflito: 'Conferindo com o servidor', recusado: p.recusa || 'Não salvou' }[p.estado]);
</script>

<div class="pagina mesa sem-papel">
  <div class="papelada"><Folha {d} {clinica} base={p.folha.base} titulo={p.folha.titulo} campos={p.folha.campos} sozinhos={p.sozinhos} onresponde={p.escreve ? (c, v) => p.responde(c, v) : undefined} /></div>
  <aside class="pilha">
    <div><button class="bt solto volta" onclick={() => rota.vai('/documentos')}><Icone nome="esq" t={18} />Documentos</button></div>
    <div>
      <h1>{p.folha.titulo}</h1>
      <p class="apoio">para <b><Pessoa id={d.paciente.id} {nome} /></b></p>
      <p class="linha quebra"><span class={['etiqueta', s.tom]}><Icone nome={s.icone} t={14} />{s.t}</span>{#if p.escreve}<span class={['miudo', { erro: p.estado === 'recusado' }]} role="status">{ESTADO}</span>{/if}</p>
    </div>

    {#if p.escreve}
      {#if falta.length}
        <section class="cartao falta">
          <h3>Falta preencher</h3>
          {#each falta as c, i (c)}<button class="sobe" style:--i={i} onclick={() => vaiAte(c)}><i></i>{c}<Icone nome="dir" t={16} /></button>{/each}
          {#if falta.some(sozinho)}<p class="miudo">A hora aparece sozinha quando a visita de hoje está na agenda.</p>{/if}
        </section>
      {:else}<p class="ok linha sobe"><Icone nome="certo" />Tudo preenchido</p>{/if}
      <button class="bt tinta todo" disabled={Boolean(falta.length)} onclick={(e) => (pop = { q: 'emite', de: origemDe(e) })}>Emitir</button>
      {#if mexeTexto}
        <label class="campo sobe"><span>Texto só deste documento</span><textarea class="entrada" rows="8" maxlength="20000" value={p.folha.base} oninput={(e) => p.poe({ base: e.currentTarget.value })}></textarea></label>
        <p class="miudo">O que está entre colchetes vira lacuna na folha. O modelo da clínica não muda.</p>
      {/if}
      <div class="linha quebra">
        {#if !mexeTexto}<button class="bt cresce" onclick={() => (mexeTexto = true)}>Mudar o texto</button>{/if}
        <button class="bt solto" onclick={(e) => (pop = { q: 'descarta', de: origemDe(e) })}>Descartar</button>
      </div>
    {:else if d.situacao === 'rascunho'}
      <p class="apoio">Só {d.profissional?.nome ?? d.por} pode terminar este documento.</p>
    {:else}
      {#if d.situacao === 'aguarda_paciente'}
        <section class="cartao vivo pilha">
          <p>{primeiro(nome)} lê e assina com o dedo, no próprio celular.</p>
          <button class="bt tinta todo" onclick={(e) => (pop = { q: 'link', de: origemDe(e) })}><Icone nome="celular" t={18} />Abrir no celular</button>
        </section>
      {/if}
      <h2>Caminho do documento</h2>
      <ol>{#each trilha as t, i (t.t)}<li class={['sobe', { ok: t.ok }]} style:--i={i}><b>{t.t}</b><small>{t.s}</small></li>{/each}</ol>
      {#if d.situacao !== 'cancelado'}
        <button class={['bt todo', { tinta: d.situacao !== 'aguarda_paciente' }]} onclick={(e) => (pop = { q: 'papel', de: origemDe(e) })}><Icone nome="papel" />Ver e imprimir</button>
        <p class="miudo">{d.paciente_assinou_em ? 'A assinatura do paciente é um registro interno da clínica.' : porQueAMao(d.aviso_certificado) || (d.papel?.digital ? 'Assinado com certificado digital. Quem receber confere pelo código do papel.' : 'O papel sai com a linha para assinar à mão.')}</p>
        <div class="linha quebra">
          {#if d.situacao !== 'aguarda_paciente'}<button class="bt cresce" onclick={(e) => (pop = { q: 'link', de: origemDe(e) })}>Abrir no celular</button>{/if}
          {#if p.minha}<button class="bt critico" onclick={(e) => { motivo = ''; pop = { q: 'cancela', de: origemDe(e) }; }}>Cancelar documento</button>{/if}
        </div>
      {/if}
    {/if}
  </aside>
</div>

{#if pop?.q === 'papel'}<VerPapel titulo={d.titulo} sub="Para {nome}" folhas={[{ nome: d.titulo, caminho: `/documentos/${d.id}/papel` }]} de={pop.de} onfecha={() => (pop = null)} />
{:else if pop?.q === 'emite'}
  <Pop titulo="Emitir {p.folha.titulo.toLowerCase()}" sub="Para {nome}. Depois de emitido, o texto não muda mais." de={pop.de} tipo="centro" largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        {#if citaCid}
          <label class="cid"><input type="checkbox" bind:checked={cid} /><span><b>{primeiro(nome)} autorizou o CID</b><small>O texto cita um CID, que revela a doença a quem receber. Pergunte antes de emitir.</small></span></label>
        {/if}
        <Pin acao={paciente ? 'Emitir e pedir a assinatura' : 'Emitir'} pronto={!citaCid || cid} foco onassina={async (pin) => {
          try {
            await p.emite(pin, cid);
          } catch (e) {
            if (ehErro(e, 'falta_autorizacao_cid')) pedeCid = true;
            throw e;
          }
          fecha();
          festa.mostra('Documento emitido', paciente ? `Agora falta ${primeiro(nome)} assinar.` : `${d.titulo} de ${nome}`);
        }} />
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'link'}
  <PopLink assunto="documento" id={d.id} {nome} de={pop.de} onfecha={() => (pop = null)} onpronto={() => void p.recarrega().catch(() => {})} />
{:else if pop?.q === 'cancela'}
  <Pop titulo="Cancelar documento" sub="O texto e a assinatura ficam no histórico, e o endereço do paciente para de abrir." de={pop.de} tipo="centro" largura={420} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <label class="campo"><span>Por quê?</span><input class="entrada" maxlength="300" data-foco bind:value={motivo} /></label>
        <Pin acao="Cancelar documento" pronto={motivo.trim().length > 2} onassina={async (pin) => { await p.cancela(pin, motivo.trim()); fecha(); avisos.mostra('Documento cancelado'); }} />
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'descarta'}
  <Pop titulo="Descartar o rascunho?" sub="Ele ainda não foi emitido e some de vez." de={pop.de} largura={340} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="linha">
        <button class="bt cresce" data-foco onclick={fecha}>Ficar</button>
        <button class="bt critico cresce" onclick={async () => { try { await pede('DELETE', `/documentos/${d.id}`); fecha(); rota.vai('/documentos', true); avisos.mostra('Rascunho descartado'); } catch (e) { avisos.ruim(recado(e)); } }}>Descartar</button>
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .mesa {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 36px;
    align-items: start;
  }
  .papelada {
    container-type: inline-size;
    padding: 28px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  aside {
    position: sticky;
    top: 26px;
  }
  .volta {
    margin-left: -14px;
    padding-inline: 12px;
  }
  h1 {
    margin-bottom: 4px;
    font-size: 20px;
  }
  aside .quebra {
    margin-top: 8px;
  }
  b {
    font-weight: 600;
  }
  .falta {
    padding: 14px 16px 8px;
    border-color: color-mix(in srgb, var(--atencao) 55%, #fff);
  }
  .falta button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: var(--alvo);
    text-transform: lowercase;
    font-weight: 500;
  }
  .falta button::first-letter {
    text-transform: uppercase;
  }
  .falta button :global(svg) {
    margin-left: auto;
    color: var(--tinta-3);
  }
  .falta i {
    width: 10px;
    height: 10px;
    border-radius: 50% 2px 50% 50%;
    background: color-mix(in srgb, var(--atencao) 55%, #fff);
    transform: rotate(-45deg);
  }
  .falta .miudo {
    padding-bottom: 8px;
  }
  p.ok {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--feito-suave);
    color: var(--feito);
    font-weight: 600;
  }
  .vivo {
    padding: 16px;
    border-color: color-mix(in srgb, var(--atencao) 55%, #fff);
  }
  ol {
    display: grid;
  }
  li {
    position: relative;
    padding: 0 0 16px 24px;
  }
  li::before {
    content: '';
    position: absolute;
    left: 2px;
    top: 5px;
    width: 11px;
    height: 11px;
    border: 2px solid #9aa39e;
    border-radius: 50%;
    background: #fff;
    z-index: 1;
  }
  li.ok::before {
    border-color: var(--cor);
    background: var(--cor);
  }
  li:not(:last-child)::after {
    content: '';
    position: absolute;
    left: 7px;
    top: 14px;
    bottom: -6px;
    width: 1px;
    background: var(--linha-forte);
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .cid {
    display: flex;
    gap: 12px;
    padding: 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    cursor: pointer;
  }
  .cid input {
    width: 22px;
    height: 22px;
    flex: none;
    accent-color: var(--tinta);
  }
  @media (max-width: 1100px) {
    .mesa {
      grid-template-columns: minmax(0, 1fr);
      gap: 20px;
    }
    aside {
      position: static;
      order: -1;
    }
  }
  @media (max-width: 760px) {
    .papelada {
      padding: 0;
      background: none;
    }
  }
</style>
