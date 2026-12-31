<script lang="ts">
  import { noAparelho } from '../nucleo/caixa';
  import { onMount } from 'svelte';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id, Instante } from '../nucleo/tipos';
  import VerPapel from '../papel/VerPapel.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { abreLote, anda, type Lote, type Pacote } from './dados';

  /** O lote por inteiro: em que ponto está, o que falta para usar, e em quem cada pacote foi parar. */
  interface Props { id: Id; novo?: boolean | undefined; de: Origem; onmudou: () => void; onpacote: (codigo: string, de: Origem) => void; onfecha: () => void }
  const { id, novo = false, de, onmudou, onpacote, onfecha }: Props = $props();
  let l = $state.raw<Lote | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let reprova = $state(false);
  let motivo = $state('');
  let papel = $state.raw<Origem | null>(null);
  let folha = $state<'rolo' | 'a4'>(((): 'rolo' | 'a4' => (noAparelho.le('silvea.etiqueta') === 'a4' ? 'a4' : 'rolo'))());
  async function busca(): Promise<void> {
    try {
      l = await abreLote(id);
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(async () => {
    await busca();
    if (novo && l) papel = origemDe(null);
  });
  async function faz(rota: string, corpo: object, diz: string): Promise<void> {
    if (!l) return;
    indo = true;
    erro = '';
    try {
      l = await anda<Lote>(`/ciclos/${l.id}/${rota}`, { versao: l.versao, ...corpo });
      reprova = false;
      onmudou();
      avisos.mostra(diz);
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
  const usados = $derived((l?.pacotes ?? []).filter((p) => p.usado));
  const quando = (q: Instante): string => `${diaFalado(partes(q, sessao.fuso).dia, sessao.hoje)}, às ${horaDe(q, sessao.fuso)}`;
  const quem = (p: Pacote): string => (p.usado!.paciente.oculto ? 'Paciente que você não pode ver' : p.usado!.paciente.nome);
  const NOME = { pronto: 'Pronto', esperando: 'Esperando', usado: 'Usado', vencido: 'Vencido', recolhido: 'Recolhido' };
  const TOM = { pronto: '', esperando: '', usado: 'feito', vencido: 'atencao', recolhido: 'critico' };
  const esperaBio = $derived(l?.implante && l.indicador.biologico === 'incubando');
</script>

<Pop titulo={l ? `Lote ${l.numero}` : 'Lote'} sub={l ? `${alta(quando(l.quando))}, por ${l.por.nome}. ${l.metodo}, ${l.aparelho}` : ''} tipo="gaveta" largura={520} {de} {onfecha}>
  {#if l}
    {#if l.situacao === 'reprovado'}
      <section class="aviso">
        <h3>{l.reprovado!.motivo}</h3>
        <p>{usados.length ? `${plural(usados.length, 'pacote já foi usado', 'pacotes já foram usados')}. Avise quem cuida ${usados.length === 1 ? 'desta pessoa' : 'destas pessoas'}.` : 'Nenhum pacote foi usado.'} Os outros foram recolhidos: não use em ninguém.</p>
        {#if usados.length}<ul>{#each usados as p (p.id)}<li><b>{quem(p)}</b><span>{p.o_que}, {p.codigo}. {alta(quando(p.usado!.quando))}, por {p.usado!.por.nome}</span></li>{/each}</ul>{/if}
      </section>
    {:else}
      <ol>
        <li class="foi"><h3>Preparado</h3><p class="apoio">{plural(l.conta.total, 'pacote', 'pacotes')}{l.implante ? ', com implante' : ''}</p></li>
        <li class={{ foi: l.indicador.quimico, agora: !l.indicador.quimico }}><h3>Indicador químico</h3>{#if l.indicador.quimico}<p class="apoio">Passou</p>{:else}<p class="apoio">Olhe o indicador de cada pacote depois do ciclo.</p><div class="dupla"><button class="bt" disabled={indo} onclick={() => faz('resultado', { quimico: 'passou' }, 'Indicador químico passou.')}>Passou</button><button class="bt" disabled={indo} onclick={() => faz('resultado', { quimico: 'falhou' }, 'Lote reprovado e pacotes recolhidos.')}>Falhou, reprovar</button></div>{/if}</li>
        {#if l.indicador.biologico}<li class={{ foi: l.indicador.biologico === 'negativo' }}><h3>Indicador biológico</h3>{#if l.indicador.biologico === 'negativo'}<p class="apoio">Negativo</p>{:else}<p class="apoio">Incubando.</p><div class="dupla"><button class="bt" disabled={indo} onclick={() => faz('resultado', { biologico: 'negativo' }, 'Indicador biológico negativo.')}>Negativo</button><button class="bt" disabled={indo} onclick={() => faz('resultado', { biologico: 'positivo' }, 'Lote reprovado e pacotes recolhidos.')}>Positivo, reprovar</button></div>{/if}</li>{/if}
        <li class={{ foi: l.liberado, agora: l.situacao === 'esperando' && l.indicador.quimico && !esperaBio }}><h3>Liberado</h3><p class="apoio">{l.liberado ? `${alta(quando(l.liberado.quando))}, por ${l.liberado.por.nome}` : esperaBio ? 'Tem implante: só com o biológico negativo.' : 'Só depois disso os pacotes podem ser usados.'}</p></li>
      </ol>
    {/if}
    <h3 class="sep">Pacotes</h3>
    <ul class="pacotes">{#each l.pacotes ?? [] as p (p.id)}<li><button onclick={(e) => onpacote(p.codigo, origemDe(e))}><b>{p.codigo}</b><span class="cresce corta">{p.o_que}{#if p.usado}<small>{quem(p)}</small>{:else}<small>até {diaCheio(p.vence_em)}</small>{/if}</span><span class={['etiqueta', p.recolhido ? 'critico' : TOM[p.situacao]]}>{p.recolhido && p.usado ? 'Usado e recolhido' : NOME[p.situacao]}</span></button></li>{/each}</ul>
    {#if reprova}<label class="campo sobe"><span>Por que está reprovando?</span><input class="entrada" maxlength="300" bind:value={motivo} /></label><p class="apoio">Recolhe os {l.conta.total} pacotes e abre uma ocorrência. Não tem volta.</p>{/if}
  {:else if !erro}<Osso n={4} />{/if}
  {#if erro}<p class="erro" role="alert">{erro} {#if !l}<button class="bt link" onclick={busca}>Tentar de novo</button>{/if}</p>{/if}
  {#snippet pe()}
    {#if l && l.situacao !== 'reprovado'}
      {#if reprova}{#if motivo.trim().length < 3}<span class="apoio cresce" role="status">Escreva o motivo.</span>{/if}<button class="bt solto" onclick={() => (reprova = false)}>Não reprovar</button><button class="bt critico" disabled={motivo.trim().length < 3 || indo} onclick={() => faz('reprovar', { motivo: motivo.trim() }, 'Lote reprovado e pacotes recolhidos.')}>Reprovar o lote</button>
      {:else}<button class="bt solto" onclick={() => (reprova = true)}>Reprovar</button><span class="cresce"></span><button class="bt" onclick={(e) => (papel = origemDe(e))}>Etiquetas</button>{#if l.situacao === 'esperando'}<button class="bt tinta" disabled={!l.indicador.quimico || esperaBio || indo} onclick={() => faz('liberar', {}, 'Lote liberado. Os pacotes já podem ser usados.')}>Liberar</button>{/if}{/if}
    {/if}
  {/snippet}
</Pop>
{#if papel && l}
  <VerPapel titulo="Etiquetas do lote {l.numero}" sub="Cole por fora, antes de entrar na autoclave." folhas={[{ nome: 'Etiquetas', caminho: `/ciclos/${l.id}/etiquetas?papel=${folha}` }]} de={papel} onfecha={() => (papel = null)}>
    {#snippet escolha()}<Segmento nome="Papel" valor={folha} opcoes={[{ v: 'rolo', t: 'Rolo de 60 por 40 mm' }, { v: 'a4', t: 'Folha A4' }]} onmuda={(x) => { folha = x; noAparelho.poe('silvea.etiqueta', x); }} />{/snippet}
  </VerPapel>
{/if}

<style>
  .aviso {
    margin-bottom: 18px;
    padding: 14px 16px;
    border-radius: var(--r-g);
    background: var(--critico-suave);
  }
  .aviso h3 {
    color: var(--critico);
    font-size: 15px;
  }
  .aviso ul {
    margin-top: 10px;
  }
  .aviso li {
    padding: 8px 0;
    border-top: 1px solid color-mix(in srgb, var(--critico) 22%, transparent);
  }
  .aviso b,
  .aviso span {
    display: block;
  }
  .aviso span {
    font-size: 13px;
  }
  ol li {
    position: relative;
    padding: 0 0 18px 22px;
  }
  ol li::before {
    content: '';
    position: absolute;
    left: 4px;
    top: 14px;
    bottom: -4px;
    width: 2px;
    background: var(--linha);
  }
  ol li:last-child::before {
    display: none;
  }
  ol li::after {
    content: '';
    position: absolute;
    left: 0;
    top: 4px;
    width: 10px;
    height: 10px;
    border: 2px solid var(--linha-forte);
    border-radius: 50%;
    background: var(--papel);
  }
  ol .foi::before {
    background: var(--tinta);
  }
  ol .foi::after {
    border-color: var(--tinta);
    background: var(--tinta);
  }
  ol .agora::after {
    border-color: var(--cor);
    background: var(--cor);
  }
  .dupla {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 8px;
  }
  .dupla .bt {
    min-height: 48px;
  }
  .sep {
    margin: 4px 0;
  }
  .pacotes {
    margin-bottom: 14px;
  }
  .pacotes li {
    border-bottom: 1px solid var(--linha);
  }
  .pacotes button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 52px;
    padding: 5px 4px;
    border-radius: var(--r-p);
  }
  .pacotes button:hover {
    background: var(--nevoa);
  }
  .pacotes b {
    min-width: 58px;
    font-weight: 600;
  }
  .pacotes small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
