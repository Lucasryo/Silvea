<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Nuvem from './Nuvem.svelte';
  import { AVISO, emBase64, serveOArquivo, validade, type Cert, type Previa } from './regra';

  /** O certificado A1 de quem assina. O arquivo é lido, conferido e trancado com o PIN; a senha dele não fica aqui. */
  const { base = '/eu/certificado' }: { base?: string } = $props();
  const empresa = $derived(base !== '/eu/certificado');
  let ligada = $state(true);
  let cert = $state.raw<Cert | null>(null);
  let erro = $state('');
  let veio = $state(false);
  let pop = $state.raw<{ q: 'por' | 'tirar'; de: Origem } | null>(null);
  let arquivo = $state.raw<File | null>(null);
  let texto = '';
  let senha = $state('');
  let previa = $state.raw<Previa | null>(null);
  let indo = $state(false);
  let sobre = $state(false);
  let campo = $state<HTMLInputElement>();
  async function busca(): Promise<void> {
    try {
      const r = await le<{ ligada: boolean; certificado: Cert | null }>(base);
      ligada = r.ligada;
      cert = r.certificado;
      veio = true;
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
  function comeca(de: Origem, a?: File): void {
    erro = senha = '';
    previa = null;
    arquivo = null;
    pop = { q: 'por', de };
    if (a) pegaArquivo(a);
  }
  function pegaArquivo(a: File | undefined): void {
    if (!a) return;
    erro = serveOArquivo(a.name, a.size);
    arquivo = erro ? null : a;
    previa = null;
  }
  async function confere(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!arquivo || !senha || indo) return;
    indo = true;
    erro = '';
    try {
      texto = await emBase64(arquivo);
      previa = await pede<Previa>('POST', base, { arquivo: texto, senha });
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
  async function poe(pin: string, fecha: () => void): Promise<void> {
    const r = await pede<{ ligada: boolean; certificado: Cert }>('POST', `${base}/confirmar`, { arquivo: texto, senha, pin });
    cert = r.certificado;
    texto = senha = '';
    fecha();
    festa.mostra('Certificado pronto', empresa ? 'As notas da clínica já saem assinadas.' : 'O próximo papel já sai assinado por você.');
  }
  async function tira(pin: string, fecha: () => void): Promise<void> {
    await pede('DELETE', base, { pin });
    cert = null;
    fecha();
    avisos.mostra('Certificado tirado. O que já foi assinado continua valendo.');
  }
  const dia = (i: string): string => diaCheio(partes(i, sessao.fuso).dia);
  const v = $derived(cert ? validade(cert, sessao.agora) : null);
</script>

{#if !empresa && ligada && sessao.tem('certificado_nuvem')}<Nuvem temArquivo={cert !== null} />{/if}
{#if veio || erro}
  <section class={['cert', { cheio: cert, sobre }]} aria-label="Certificado digital" ondragover={(e) => { if (ligada && e.dataTransfer?.types.includes('Files')) { e.preventDefault(); sobre = true; } }} ondragleave={() => (sobre = false)} ondrop={(e) => { if (!ligada) return; e.preventDefault(); sobre = false; comeca({ x: e.clientX, y: e.clientY, w: 0, h: 0 }, e.dataTransfer?.files[0]); }} role="group">
    {#if cert && v}
      <div class="linha larga"><b>{cert.titular}</b><span class={['etiqueta', cert.situacao === 'pronto' ? 'feito' : 'critico']}>{cert.situacao === 'pronto' ? 'assinando' : cert.situacao === 'vencido' ? 'venceu' : 'trancado'}</span></div>
      <small>{cert.documento}, por {cert.emissor}</small>
      <div class="vida" role="img" aria-label="Vale de {dia(cert.vale_de)} até {dia(cert.vale_ate)}"><i style:width="{v.passou * 100}%"></i></div>
      <p class="linha larga"><small>{dia(cert.vale_de)}</small><b class="resta">{cert.situacao === 'vencido' ? 'Venceu' : plural(v.dias, 'dia', 'dias')}</b><small>{dia(cert.vale_ate)}</small></p>
      {#if cert.situacao === 'travado'}<p class="nota">O PIN foi trocado sem o antigo, e a chave ficou trancada. Ponha o arquivo de novo para voltar a assinar.</p>{/if}
      <div class="linha"><button class="bt cresce" onclick={(e) => comeca(origemDe(e))}>Trocar o arquivo</button><button class="bt critico" onclick={(e) => (pop = { q: 'tirar', de: origemDe(e) })}>Tirar</button></div>
    {:else if veio}
      <b>Certificado digital A1</b>
      {#if ligada}
        <p>{empresa ? 'Ponha o arquivo do CNPJ para as notas saírem assinadas.' : `Ponha o arquivo uma vez. Depois, ${pal.receita ? 'receita, atestado' : 'atestado, relatório'} e laudo saem em PDF com a sua assinatura digital, só com o PIN.`}</p>
        <button class="bt tinta" onclick={(e) => comeca(origemDe(e))}>Pôr o certificado</button>
      {:else}<p>Este servidor ainda não tem o cofre que guarda certificados. Quem cuida da instalação liga. Até lá, o papel sai com a linha para assinar à mão.</p>{/if}
    {:else}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  </section>
{/if}

{#if pop?.q === 'por'}
  <Pop capa="assina" titulo={previa ? 'É este?' : 'Pôr o certificado'} largura={400} de={pop.de} onfecha={() => { pop = null; erro = senha = texto = ''; previa = null; }}>
    {#snippet children(fecha)}
      {#if previa}
        <div class="pilha sobe">
          <div class="selo"><div><b>{previa.titular}</b><small>{previa.documento}</small><small>Emitido por {previa.emissor}</small><small>Vale até {dia(previa.vale_ate)}</small></div></div>
          {#each previa.avisos as a (a)}{#if AVISO[a]}<p class="nota">{AVISO[a]}</p>{/if}{/each}
          <Pin acao={empresa ? 'Guardar com o meu PIN' : 'Trancar com o meu PIN'} foco onassina={(p) => poe(p, fecha)} />
          <p class="apoio">{empresa ? 'O PIN confirma que é você. Depois as notas saem assinadas sozinhas, sem pedir PIN outra vez.' : 'Só o seu PIN abre. Se você trocar o PIN, informe o antigo para o certificado ir junto.'}</p>
        </div>
      {:else}
        <form class="pilha" onsubmit={confere}>
          <input class="so-leitor" type="file" accept=".pfx,.p12" tabindex="-1" bind:this={campo} onchange={(e) => { pegaArquivo(e.currentTarget.files?.[0]); e.currentTarget.value = ''; }} />
          <button type="button" class={['solta', { tem: arquivo }]} data-foco={!arquivo || undefined} onclick={() => campo?.click()}><b>{arquivo?.name ?? 'Escolher o arquivo'}</b><small>{arquivo ? 'Tocar para trocar' : 'Termina em .pfx ou .p12'}</small></button>
          {#if arquivo}<label class="campo sobe"><span>Senha do arquivo</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" type="password" autocomplete="off" autofocus bind:value={senha} /><small class="apoio">A que veio com o certificado. Ela não fica guardada.</small></label>{/if}
          {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
          <button class="bt tinta todo" disabled={!arquivo || !senha || indo}>{indo ? 'Conferindo' : 'Conferir'}</button>
        </form>
      {/if}
    {/snippet}
  </Pop>
{:else if pop?.q === 'tirar'}
  <Pop titulo="Tirar o certificado" sub="A chave é apagada daqui. O que já foi assinado continua valendo." largura={360} de={pop.de} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<Pin acao="Tirar" foco onassina={(p) => tira(p, fecha)} />{/snippet}
  </Pop>
{/if}

<style>
  .cert {
    display: grid;
    gap: 8px;
    justify-items: start;
    padding: 16px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    transition: border-color 180ms, background-color 180ms;
  }
  .cheio {
    justify-items: stretch;
  }
  .sobre {
    border-color: var(--cor);
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .vida {
    height: 8px;
    border-radius: 4px;
    background: var(--suave);
    overflow: hidden;
  }
  .vida i {
    display: block;
    height: 100%;
    background: var(--cor);
    animation: enche 700ms var(--curva);
  }
  .resta {
    font-variant-numeric: tabular-nums;
  }
  .nota {
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13.5px;
  }
  .selo {
    display: flex;
    gap: 14px;
    padding: 16px;
    border-radius: var(--r-g);
    background: var(--suave);
    color: var(--link);
  }
  .selo b {
    color: var(--tinta);
  }
  .solta {
    display: grid;
    justify-items: center;
    gap: 4px;
    padding: 26px 16px;
    border: 1.5px dashed var(--linha-forte);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
  .solta:hover,
  .tem {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .solta b {
    color: var(--tinta);
    overflow-wrap: anywhere;
  }
  @keyframes enche {
    from {
      width: 0;
    }
  }
</style>
