<script lang="ts">
  import { untrack } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista } from '../nucleo/texto';
  import type { Lista } from '../nucleo/tipos';
  import Pin from '../pecas/Pin.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Provas from './Provas.svelte';
  import { quandoFoi, type AvisoFora, type EntregaFora, type Teste } from './tipos';

  /** Um aviso por dentro: o que ele conta, o que já foi, e o que fazer quando não chega. */
  interface Props { a: AvisoFora; todos: { id: string; nome: string }[]; nomeDe: (id: string) => string; onmudou: (a?: AvisoFora) => Promise<void>; onsaiu: () => void }
  const { a, todos, nomeDe, onmudou, onsaiu }: Props = $props();
  let faz = $state<'' | 'segredo' | 'mudar' | 'apagar'>('');
  let teste = $state.raw<Teste | null>(null);
  let indo = $state('');
  let l = $state.raw<EntregaFora[] | null>(null);
  let cursor = $state<string | null>(null);
  let eventos = $state<string[]>([]);
  let erro = $state('');
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  const busca = async (mais = false): Promise<void> => {
    try {
      const r = await le<Lista<EntregaFora>>(`/ligacoes/avisos/${a.id}/entregas${mais && cursor ? `?cursor=${cursor}` : ''}`);
      l = mais ? [...(l ?? []), ...r.itens] : r.itens;
      cursor = r.cursor ?? null;
    } catch (e) {
      erro = recado(e);
    }
  };
  deTempos(() => untrack(() => (l && l.length > 50 ? undefined : busca())), 15_000);
  async function vai(q: string, f: () => Promise<unknown>): Promise<void> {
    indo = q;
    erro = '';
    try {
      await f();
    } catch (e) {
      erro = recado(e);
    }
    indo = '';
  }
  const muda = (x: object, disse: string): Promise<void> => vai('mudar', async () => {
    await pede('PATCH', `/ligacoes/avisos/${a.id}`, { versao: a.versao, ...x }, { repete: false });
    faz = '';
    await onmudou();
    avisos.mostra(disse);
  });
  const de = (e: EntregaFora): string => (e.situacao === 'certa' ? 'Chegou' : e.situacao === 'errada' ? 'Não chegou' : e.situacao === 'retirada' ? 'Foi desfeito aqui' : e.tentativa ? `Tenta de novo ${e.proxima_em ? quando(e.proxima_em) : 'daqui a pouco'}` : 'Saindo agora');
</script>

<div class="dentro surge">
  {#if a.falhando_desde && a.ativo}<p class="parou"><b>Não chega desde {quando(a.falhando_desde)}.</b> Nada se perdeu: a fila tenta sozinha por um dia. Cinco dias seguidos assim e ele desliga.</p>{/if}
  {#if !a.ativo}<p class="parou"><b>{a.desligado_porque ?? 'Desligado por alguém da equipe.'}</b> O que acontecer enquanto isso não é avisado depois.</p>{/if}
  <p>Avisa de {lista(a.eventos.map((e) => nomeDe(e).toLowerCase()))}. {a.leva_contato ? 'Leva nome e telefone.' : 'Leva só o número do registro.'}</p>
  {#if a.antigo_ate}<p class="apoio">O segredo antigo ainda vale até {quando(a.antigo_ate)}.</p>{/if}
  <div class="linha quebra">{#if a.ativo}<button class="bt tinta" disabled={!!indo} onclick={() => vai('teste', async () => { teste = await pede<Teste>('POST', `/ligacoes/avisos/${a.id}/testar`, undefined, { repete: false }); })}>{indo === 'teste' ? 'Testando' : 'Testar agora'}</button>{:else}<button class="bt tinta" disabled={!!indo} onclick={() => muda({ ativo: true }, `${a.nome}: ligado de novo.`)}>Ligar de novo</button>{/if}<button class="bt" onclick={() => { eventos = [...a.eventos]; faz = faz === 'mudar' ? '' : 'mudar'; }}>Mudar o que avisa</button><button class="bt" onclick={() => (faz = faz === 'segredo' ? '' : 'segredo')}>Trocar o segredo</button>{#if a.ativo}<button class="bt solto" disabled={!!indo} onclick={() => muda({ ativo: false }, `${a.nome}: desligado.`)}>Desligar</button>{/if}<button class="bt solto" onclick={() => (faz = faz === 'apagar' ? '' : 'apagar')}>Apagar</button></div>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if teste}{#key teste}<Provas t={teste} />{/key}{/if}
  {#if faz === 'segredo'}<div class="faz surge"><p>O antigo continua valendo por 24 horas, para o outro sistema trocar sem perder nada.</p><Pin acao="Trocar o segredo" foco onassina={async (pin) => { erro = ''; const r = await pede<AvisoFora>('POST', `/ligacoes/avisos/${a.id}/segredo`, { pin }, { repete: false }); faz = ''; await onmudou(r); }} /></div>
  {:else if faz === 'mudar'}<form class="faz surge" onsubmit={(e) => { e.preventDefault(); void muda({ eventos }, `${a.nome}: mudado.`); }}><div class="eventos">{#each todos as e (e.id)}<label><input type="checkbox" value={e.id} bind:group={eventos} /><span>{e.nome}</span></label>{/each}</div><button class="bt tinta" disabled={!!indo || !eventos.length}>Guardar</button></form>
  {:else if faz === 'apagar'}<div class="faz surge"><p>Apagar leva junto o endereço, o segredo e a lista do que já foi. Não volta. Se é só para parar, desligue.</p><button class="bt critico" disabled={!!indo} onclick={() => vai('apagar', async () => { await pede('DELETE', `/ligacoes/avisos/${a.id}`, undefined, { repete: false }); avisos.mostra(`${a.nome}: apagado.`); onsaiu(); })}>Apagar {a.nome}</button></div>{/if}
  <h4>Entregas</h4>
  {#if !l}<Osso n={2} />{:else if !l.length}<p class="apoio">Nenhum aviso saiu ainda. O primeiro vai quando algo da lista acontecer.</p>
  {:else}<ol>{#each l as e (e.id)}<li><span class="cresce"><b>{e.o_que}</b><small>{quando(e.quando)}{e.status && !e.erro?.includes(String(e.status)) ? `, respondeu ${e.status}` : ''}{e.ms && e.situacao === 'certa' ? ` em ${e.ms} ms` : ''}{e.erro && e.situacao !== 'certa' ? `. ${e.erro}` : ''}</small></span><span class={['como', { mal: e.situacao === 'errada' }]}>{de(e)}</span>{#if e.situacao === 'errada' || e.situacao === 'espera'}<button class="bt" disabled={!!indo || !a.ativo} onclick={() => vai('reenvia', async () => { await pede('POST', `/ligacoes/entregas/${e.id}/reenviar`, undefined, { repete: false }); avisos.mostra('Mandando de novo.'); await new Promise((r) => setTimeout(r, 2500)); await busca(); await onmudou(); })}>Mandar já</button>{/if}</li>{/each}</ol>{#if cursor}<button class="bt todo" onclick={() => busca(true)}>Ver as de antes</button>{/if}{/if}
</div>

<style>
  .dentro {
    display: grid;
    gap: 14px;
    padding: 4px 0 20px;
  }
  .parou {
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .parou b {
    display: block;
    color: var(--atencao);
  }
  .faz {
    display: grid;
    gap: 14px;
    padding: 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .eventos {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 16px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    cursor: pointer;
  }
  input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  h4 {
    margin-top: 6px;
    font-size: 14px;
    font-weight: 600;
  }
  ol {
    margin-top: -6px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 50px;
    padding: 7px 0;
    border-top: 1px solid var(--linha);
  }
  li b {
    font-weight: 500;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .como {
    flex: none;
    max-width: 44%;
    color: var(--tinta-2);
    font-size: 13px;
    text-align: right;
  }
  .mal {
    color: var(--atencao);
    font-weight: 600;
  }
  @media (max-width: 480px) {
    .eventos {
      grid-template-columns: 1fr;
    }
    li {
      flex-wrap: wrap;
    }
    li > .cresce {
      flex-basis: 60%;
    }
  }
  @media (pointer: coarse) {
    label {
      min-height: 44px;
    }
  }
</style>
