<script lang="ts">
  import { onMount } from 'svelte';
  import { emBase64 } from '../certificado/regra';
  import Fio from '../ligacoes/Fio.svelte';
  import { quandoFoi } from '../ligacoes/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Pin from '../pecas/Pin.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import { PEDIDO, servemOsArquivos, venceEm, type BancoLigado } from './chave';

  /** O banco da própria clínica conta o que caiu. Quem liga é a gerência, com o que o banco dela deu, e só para ler. */
  const { onmudou }: { onmudou?: () => void } = $props();
  let b = $state.raw<BancoLigado | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let muda = $state(false);
  let certeza = $state(false);
  let copiou = $state(false);
  let c = $state({ endereco: '', entrada: '', identificacao: '', segredo: '', senha: '' });
  let arquivos = $state.raw<File[]>([]);
  let ruim = $state('');
  let campo = $state<HTMLInputElement>();
  const ligada = $derived(b !== null && b.estado !== 'desligada');
  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  const pfx = $derived(arquivos.some((a) => /\.(pfx|p12)$/i.test(a.name)));
  const pronto = $derived(ligada || Boolean(c.endereco.trim() && c.entrada.trim() && c.identificacao.trim() && c.segredo.trim()));
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  const vence = $derived(venceEm(b?.certificado_ate ?? null, sessao.agora));
  onMount(() => void le<BancoLigado>('/pix/banco').then((x) => (b = x), (e: unknown) => (erro = recado(e))));
  function pega(v: FileList | null): void {
    const n = [...(v ?? [])];
    if (!n.length) return;
    ruim = servemOsArquivos(n);
    arquivos = ruim ? [] : n;
  }
  async function guarda(pin: string): Promise<void> {
    const nova = !ligada;
    b = await pede<BancoLigado>('PUT', '/pix/banco', { versao: b!.versao, endereco: c.endereco, entrada: c.entrada, identificacao: c.identificacao, segredo: c.segredo, senha: c.senha, arquivos: await Promise.all(arquivos.map(emBase64)), pin }, { repete: false });
    c = { endereco: '', entrada: '', identificacao: '', segredo: '', senha: '' };
    arquivos = [];
    muda = false;
    onmudou?.();
    if (nova) festa.mostra('O banco respondeu', 'O próximo Pix fecha a conta sozinho.');
    else avisos.mostra('Guardado. O banco respondeu com os dados novos.');
  }
  async function faz(rota: string, corpo: object): Promise<boolean> {
    indo = true;
    erro = '';
    try {
      b = await pede<BancoLigado>('POST', rota, corpo, { repete: false });
      onmudou?.();
      return true;
    } catch (e) {
      erro = recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  const copia = (): void => void navigator.clipboard.writeText(PEDIDO).then(() => (copiou = true), () => (erro = 'O navegador não deixou copiar.'));
</script>

{#snippet texto(k: 'endereco' | 'entrada' | 'identificacao' | 'segredo', nome: string, diz: string, ph = '')}
  <label class="campo"><span>{nome}</span><input class="entrada" type={k === 'segredo' ? 'password' : 'text'} inputmode={k === 'endereco' || k === 'entrada' ? 'url' : undefined} autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="4000" placeholder={ligada ? 'Em branco, fica como está' : ph} bind:value={c[k]} /><small>{diz}</small></label>
{/snippet}

{#if !b}{#if !erro}<Osso n={3} />{/if}
{:else if !ligada && !b.tem_chave}<p>Antes, cadastre a chave Pix da clínica, a mesma desta conta no banco. É por ela que o QR sai.</p><a class="bt tinta" href="/clinica?em=chave-pix" {@attach liga}>Cadastrar a chave</a>
{:else if ligada && !muda}
  <div class={['vivo', { mal: b.estado === 'com_problema' }]}>
    <span>Seu banco</span><Fio estado={b.estado === 'certa' ? 'ligada' : 'com_problema'} /><span>Caixa</span>
  </div>
  <div>
    {#if b.estado === 'com_problema'}<p class="parou"><b>{b.erro ?? 'O banco não respondeu.'}</b> A Silvea continua tentando. Até voltar, confira o Pix no aplicativo do banco e receba com um toque.</p>
    {:else}<p class="diz">{b.baixas ? `${plural(b.baixas, 'conta fechou sozinha', 'contas fecharam sozinhas')} em 30 dias.` : 'Pronto. O próximo Pix fecha a conta sozinho.'}</p>{/if}
    <p class="miudo">{b.mostra?.onde}{b.olhou_em ? `, olhado ${quando(b.olhou_em)}` : ''}{b.mostra?.identificacao ? `. Identificação termina em ${b.mostra.identificacao}` : ''}.</p>
  </div>
  {#if vence !== null}<p class="parou"><b>{vence ? `O certificado do banco vence em ${plural(vence, 'dia', 'dias')}.` : 'O certificado do banco venceu.'}</b> Peça outro ao banco e troque aqui.</p>
  {:else if b.certificado_ate}<p class="miudo">Certificado do banco vale até {diaCheio(partes(b.certificado_ate, sessao.fuso).dia)}.</p>{/if}
  {#if b.conferir}<p><a href="/caixa" {@attach liga}>{plural(b.conferir, 'Pix espera você conferir', 'Pix esperam você conferir')}</a>, no Caixa.</p>{/if}
  {#if certeza}<div class="certeza surge" role="alertdialog" aria-label="Desligar o banco?"><p><b>Desligar o banco?</b> O Pix volta a esperar alguém confirmar, e os dados do banco são apagados daqui. O que já foi recebido continua.</p><div class="linha"><button class="bt critico" disabled={indo} onclick={async () => { if (await faz('/pix/banco/desligar', { versao: b!.versao })) { certeza = false; avisos.mostra('Banco desligado, e os dados dele foram apagados daqui.'); } }}>Desligar</button><button class="bt" onclick={() => (certeza = false)}>Deixar ligado</button></div></div>
  {:else}<div class="linha quebra"><button class="bt tinta" data-foco disabled={indo} onclick={() => faz('/pix/banco/olhar', {})}>{indo ? 'Perguntando' : 'Perguntar agora'}</button>{#if pode}<button class="bt" onclick={() => (muda = true)}>Trocar os dados</button><button class="bt critico" onclick={() => (certeza = true)}>Desligar</button>{/if}</div>{/if}
{:else if pode}
  {#if !ligada}
    <section aria-labelledby="t-pede">
      <h3 id="t-pede">1. Peça ao seu banco</h3>
      <p class="apoio">Toda conta de empresa com API Pix serve: o padrão é do Banco Central. Mande isto ao gerente da conta.</p>
      <blockquote>{PEDIDO}</blockquote>
      <button type="button" class="bt" onclick={copia}>{copiou ? 'Copiado' : 'Copiar o pedido'}</button>
    </section>
  {/if}
  <section aria-labelledby="t-cola">
    <h3 id="t-cola">{ligada ? 'Só o que mudou' : '2. Cole o que ele mandou'}</h3>
    {@render texto('endereco', 'Endereço da API Pix', 'Costuma terminar em /pix/v2 ou /v2.', 'https://')}
    {@render texto('entrada', 'Endereço de entrada', 'O que devolve o token. Costuma terminar em /oauth/token.', 'https://')}
    <div class="dois">{@render texto('identificacao', 'Identificação', 'O banco chama de Client ID.')}{@render texto('segredo', 'Segredo', 'O banco chama de Client Secret.')}</div>
    <input class="so-leitor" type="file" multiple accept=".pfx,.p12,.crt,.cer,.pem,.key,.der" tabindex="-1" aria-label="Arquivos do certificado" bind:this={campo} onchange={(e) => { pega(e.currentTarget.files); e.currentTarget.value = ''; }} />
    <button type="button" class={['solta', { tem: arquivos.length }]} onclick={() => campo?.click()} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); pega(e.dataTransfer?.files ?? null); }}><b>{arquivos.length ? arquivos.map((a) => a.name).join(', ') : 'Certificado do banco'}</b><small>{arquivos.length ? 'Tocar para trocar' : ligada ? 'Sem arquivo novo, fica o de antes' : 'O .pfx, ou o certificado e a chave juntos. Quase todo banco pede'}</small></button>
    {#if ruim}<p class="erro" role="alert">{ruim}</p>{/if}
    {#if pfx}<label class="campo sobe"><span>Senha do arquivo</span><input class="entrada" type="password" autocomplete="off" bind:value={c.senha} /><small>A que veio com o certificado. Ela não fica guardada.</small></label>{/if}
  </section>
  <Pin acao={ligada ? 'Guardar e testar' : 'Ligar e testar'} {pronto} onassina={guarda} />
  <p class="miudo">A Silvea só lê o que entrou. Não manda, não devolve e não vê o saldo. Pix que não é de cobrança daqui nem fica guardado.</p>
  {#if ligada}<button class="bt todo" onclick={() => (muda = false)}>Deixar como está</button>{/if}
{:else}<p>A gerência liga o banco da clínica aqui, e o Pix passa a fechar a conta sozinho.</p>{/if}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

<style>
  .vivo {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--bandeja);
    font-weight: 600;
  }
  .diz {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  section {
    display: grid;
    gap: 12px;
  }
  h3 {
    font-size: 15px;
    font-weight: 600;
  }
  section > .bt {
    justify-self: start;
  }
  blockquote {
    margin: 0;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 13.5px;
    line-height: 1.5;
  }
  p a {
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  .campo small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .solta {
    display: grid;
    justify-items: center;
    gap: 3px;
    padding: 18px 14px;
    border: 1.5px dashed var(--linha-forte);
    border-radius: var(--r-g);
    text-align: center;
  }
  .solta:hover,
  .tem {
    border-color: var(--cor);
    background: var(--suave);
  }
  .solta b {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .solta small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .parou,
  .certeza {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .parou b {
    color: var(--atencao);
  }
  .certeza {
    display: grid;
    gap: 12px;
    background: var(--critico-suave);
  }
  @media (max-width: 460px) {
    .dois {
      grid-template-columns: 1fr;
    }
  }
</style>
