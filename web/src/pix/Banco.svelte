<script lang="ts">
  import { onMount, tick } from 'svelte';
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
  import Marca from './Marca.svelte';
  import { ONDE_ACHA, ONDE_ACHA_TESTE, PEDIDO, servemOsArquivos, venceEm, type BancoLigado } from './chave';

  /** O banco da própria clínica cria o código e conta quando ele é pago. A gerência escolhe qual é, e a tela só pede o que aquele banco dá. */
  const { onmudou }: { onmudou?: () => void } = $props();
  let b = $state.raw<BancoLigado | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let muda = $state(false);
  let certeza = $state(false);
  let copiou = $state(false);
  const VAZIO = { endereco: '', entrada: '', identificacao: '', segredo: '', senha: '', email: '' };
  let c = $state({ ...VAZIO });
  let banco = $state('');
  let ensaio = $state(false);
  let arquivos = $state.raw<File[]>([]);
  let ruim = $state('');
  let campo = $state<HTMLInputElement>();
  const ligada = $derived(b !== null && b.estado !== 'desligada');
  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  const pfx = $derived(arquivos.some((a) => /\.(pfx|p12)$/i.test(a.name)));
  const qual = $derived(b?.bancos.find((x) => x.id === banco));
  const mp = $derived(banco === 'mercado_pago');
  /** Trocando os dados do mesmo banco: em branco, fica o de antes. */
  const mesmo = $derived(ligada && (b?.mostra?.banco ?? 'outro') === banco);
  const pronto = $derived(Boolean(qual) && (mesmo || Boolean(c.segredo.trim() && (mp ? c.email.trim() : c.identificacao.trim() && (qual!.pronto || (c.endereco.trim() && c.entrada.trim())) && (!qual!.certificado || arquivos.length)))));
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  const vence = $derived(venceEm(b?.certificado_ate ?? null, sessao.agora));
  onMount(() => void le<BancoLigado>('/pix/banco').then((x) => {
    b = x;
    comeca();
  }, (e: unknown) => (erro = recado(e))));
  function comeca(): void {
    c = { ...VAZIO, email: b?.mostra?.email || b?.email || '' };
    arquivos = [];
    ruim = '';
    banco = b?.estado === 'desligada' ? '' : (b?.mostra?.banco ?? 'outro');
    ensaio = b?.mostra?.ensaio ?? false;
  }
  let raiz = $state<HTMLElement>();
  /** Escolheu: a lista se recolhe no banco dela, e o que ele pede aparece. Sem banco, a lista volta. */
  async function escolhe(x: string): Promise<void> {
    const antes = banco;
    banco = x;
    arquivos = [];
    ruim = '';
    c = { ...VAZIO, email: c.email };
    await tick();
    raiz?.querySelector<HTMLElement>(x ? '.trocar' : `[data-banco='${antes}']`)?.focus();
  }
  function pega(v: FileList | null): void {
    const n = [...(v ?? [])];
    if (!n.length) return;
    ruim = servemOsArquivos(n);
    arquivos = ruim ? [] : n;
  }
  async function guarda(pin: string): Promise<void> {
    const nova = !ligada;
    b = await pede<BancoLigado>('PUT', '/pix/banco', { versao: b!.versao, banco, email: mp ? c.email : '', ensaio: ensaio && Boolean(qual?.ensaia), endereco: qual?.pronto ? '' : c.endereco, entrada: qual?.pronto ? '' : c.entrada, identificacao: c.identificacao, segredo: c.segredo, senha: c.senha, arquivos: await Promise.all(arquivos.map(emBase64)), pin }, { repete: false });
    comeca();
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

{#snippet texto(k: 'endereco' | 'entrada' | 'identificacao' | 'segredo' | 'email', nome: string, diz: string, ph = '')}
  <label class="campo"><span>{nome}</span><input class="entrada" type={k === 'segredo' ? 'password' : k === 'email' ? 'email' : 'text'} inputmode={k === 'endereco' || k === 'entrada' ? 'url' : undefined} autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="4000" placeholder={mesmo ? 'Em branco, fica como está' : ph} bind:value={c[k]} /><small>{diz}</small></label>
{/snippet}

{#if !b}{#if !erro}<Osso n={3} />{/if}
{:else if !ligada && !b.tem_chave}<p>Antes, cadastre a chave Pix da clínica, a mesma desta conta no banco. É ela que vale quando o banco não responde.</p><a class="bt tinta" href="/clinica?em=chave-pix" {@attach liga}>Cadastrar a chave</a>
{:else if ligada && !muda}
  <div class={['vivo', { mal: b.estado === 'com_problema' }]}>
    <span class="seu">{#if b.mostra?.banco && b.mostra.banco !== 'outro'}<Marca id={b.mostra.banco} t={36} />{b.mostra.nome}{:else}Seu banco{/if}</span><Fio estado={b.estado === 'certa' ? 'ligada' : 'com_problema'} /><span>Caixa</span>
  </div>
  <div class="conta">
    {#if b.estado === 'com_problema'}<p class="parou"><b>{b.erro ?? 'O banco não respondeu.'}</b> A Silvea continua tentando. Até voltar, confira o Pix no aplicativo do banco e receba com um toque.</p>
    {:else}<p class="diz">{b.baixas ? `${plural(b.baixas, 'conta fechou sozinha', 'contas fecharam sozinhas')} em 30 dias.` : 'Pronto. O próximo Pix fecha a conta sozinho.'}</p>{/if}
    {#if b.mostra?.ensaio}<p class="parou"><b>É uma ligação de teste.</b> O pagamento é de mentira e se aprova sozinho. Use só com pacientes inventados.</p>{/if}
    {#if b.mostra?.sem_codigo && b.mostra.cria}<p class="parou"><b>Ligado, com uma demora.</b> {b.mostra.sem_codigo} Enquanto ele não vem, sai o código da chave da clínica, e a Silvea continua perguntando.</p>
    {:else if b.mostra?.sem_codigo}<p class="parou"><b>O código ainda sai da chave da clínica.</b> O banco deixou ler, mas não criar a cobrança nele: {b.mostra.sem_codigo}</p>{/if}
    {#if b.mostra?.lista === false}<p class="miudo">Vale para o código feito aqui. Pix que alguém faz direto pela chave, este banco não conta: esse se confere no aplicativo dele.</p>{/if}
    <p class="miudo">{b.mostra?.onde}{b.olhou_em ? `, olhado ${quando(b.olhou_em)}` : ''}{b.mostra?.identificacao ? `. Identificação termina em ${b.mostra.identificacao}` : ''}.</p>
  </div>
  {#if vence !== null}<p class="parou"><b>{vence ? `O certificado do banco vence em ${plural(vence, 'dia', 'dias')}.` : 'O certificado do banco venceu.'}</b> Peça outro ao banco e troque aqui.</p>
  {:else if b.certificado_ate}<p class="miudo">Certificado do banco vale até {diaCheio(partes(b.certificado_ate, sessao.fuso).dia)}.</p>{/if}
  {#if b.conferir}<p><a href="/caixa" {@attach liga}>{plural(b.conferir, 'Pix espera você conferir', 'Pix esperam você conferir')}</a>, no Caixa.</p>{/if}
  {#if certeza}<div class="certeza surge" role="alertdialog" aria-label="Desligar o banco?"><p><b>Desligar o banco?</b> O Pix volta a esperar alguém confirmar, os códigos em aberto são cancelados e os dados do banco são apagados daqui. O que já foi recebido continua.</p><div class="linha"><button class="bt critico" disabled={indo} onclick={async () => { if (await faz('/pix/banco/desligar', { versao: b!.versao })) { certeza = false; avisos.mostra('Banco desligado, e os dados dele foram apagados daqui.'); } }}>Desligar</button><button class="bt" onclick={() => (certeza = false)}>Deixar ligado</button></div></div>
  {:else}<div class="linha quebra"><button class="bt tinta" data-foco disabled={indo} onclick={() => faz('/pix/banco/olhar', {})}>{indo ? 'Perguntando' : 'Perguntar agora'}</button>{#if pode}<button class="bt" onclick={() => { comeca(); muda = true; }}>Trocar os dados</button><button class="bt critico" onclick={() => (certeza = true)}>Desligar</button>{/if}</div>{/if}
{:else if pode}
  <section aria-labelledby="t-qual" bind:this={raiz}>
    <h3 id="t-qual">{qual ? 'Onde a clínica recebe' : 'Onde a clínica recebe?'}</h3>
    {#if qual}
      <div class="escolhido surge"><Marca id={qual.id} /><span class="cresce"><b>{qual.nome}</b><small>{qual.pronto ? 'Pronto para ligar' : 'Com os dados do gerente da conta'}</small></span><button type="button" class="bt trocar" onclick={() => escolhe('')}>Trocar</button></div>
    {:else}
      <ul class="bancos">{#each b.bancos as x, i (x.id)}<li class="sobe" style:--i={i}><button type="button" data-banco={x.id} data-foco={i === 0 || undefined} onclick={() => escolhe(x.id)}><Marca id={x.id} />{x.nome}</button></li>{/each}</ul>
    {/if}
  </section>
  {#if qual}
  {#key banco}
  {#if !mesmo}
    <section class="sobe" aria-labelledby="t-pede">
      <h3 id="t-pede">{ONDE_ACHA[banco] ? 'Onde achar' : 'Peça ao seu banco'}</h3>
      {#if ONDE_ACHA[banco]}<p class="apoio">{ensaio && mp ? ONDE_ACHA_TESTE : ONDE_ACHA[banco]}</p>
      {:else}
        <p class="apoio">Serve a conta de empresa com API Pix no padrão do Banco Central. Mande isto ao gerente. A Silvea testa ao ligar: se este banco fizer diferente, ela diz, e nada muda.</p>
        <blockquote>{PEDIDO}</blockquote>
        <button type="button" class="bt" onclick={copia}>{copiou ? 'Copiado' : 'Copiar o pedido'}</button>
      {/if}
    </section>
  {/if}
  <section class="sobe" aria-labelledby="t-cola">
    <h3 id="t-cola">{mesmo ? 'Só o que mudou' : 'Cole aqui'}</h3>
    {#if b.pode_ensaiar && qual.ensaia}<label class="linha ensaio"><input type="checkbox" bind:checked={ensaio} /><span>É uma chave de teste, sem dinheiro de verdade</span></label>{/if}
    {#if mp}
      {@render texto('segredo', 'Access Token', 'Começa com APP_USR. É longo: cole inteiro.')}
      {@render texto('email', 'E-mail da clínica', 'O Mercado Pago exige um em cada cobrança. Vai o da clínica, nunca o do paciente. Não pode ser o mesmo da conta do Mercado Pago.')}
    {:else}
    {#if !qual.pronto}
    {@render texto('endereco', 'Endereço da API Pix', 'Costuma terminar em /pix/v2 ou /v2.', 'https://')}
    {@render texto('entrada', 'Endereço de entrada', 'O que devolve o token. Costuma terminar em /oauth/token.', 'https://')}
    {/if}
    <div class="dois">{@render texto('identificacao', 'Identificação', 'O banco chama de Client ID.')}{@render texto('segredo', 'Segredo', 'O banco chama de Client Secret.')}</div>
    <input class="so-leitor" type="file" multiple accept=".pfx,.p12,.crt,.cer,.pem,.key,.der" tabindex="-1" aria-label="Arquivos do certificado" bind:this={campo} onchange={(e) => { pega(e.currentTarget.files); e.currentTarget.value = ''; }} />
    <button type="button" class={['solta', { tem: arquivos.length }]} onclick={() => campo?.click()} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); pega(e.dataTransfer?.files ?? null); }}><b>{arquivos.length ? arquivos.map((a) => a.name).join(', ') : 'Certificado do banco'}</b><small>{arquivos.length ? 'Tocar para trocar' : mesmo ? 'Sem arquivo novo, fica o de antes' : qual.certificado ? 'O .p12 que você baixou' : 'O .pfx, ou o certificado e a chave juntos. Quase todo banco pede'}</small></button>
    {#if ruim}<p class="erro" role="alert">{ruim}</p>{/if}
    {#if pfx}<label class="campo sobe"><span>Senha do arquivo</span><input class="entrada" type="password" autocomplete="off" bind:value={c.senha} /><small>{qual.pronto ? 'Só se o arquivo tiver uma. Ela não fica guardada.' : 'A que veio com o certificado. Ela não fica guardada.'}</small></label>{/if}
    {/if}
  </section>
  {/key}
  <Pin acao={ligada ? 'Guardar e testar' : 'Ligar e testar'} {pronto} onassina={guarda} />
  <p class="miudo">Ao ligar, a Silvea cria uma cobrança de R$ 1,00 e cancela em seguida, para provar que funciona. Depois, só cria, consulta e cancela cobranças: não manda nem devolve dinheiro. {mp ? 'O Access Token permite mais do que isso na sua conta: não mande por mensagem a ninguém.' : ''} O banco pode ter tarifa por Pix recebido.</p>
  {/if}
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
  .conta {
    display: grid;
    gap: 10px;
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
  .seu {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .bancos {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }
  .bancos li {
    display: grid;
  }
  .bancos button {
    display: grid;
    align-content: start;
    justify-items: center;
    gap: 8px;
    padding: 14px 4px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.25;
    text-align: center;
    transition: transform 200ms var(--curva), border-color 200ms, box-shadow 200ms;
  }
  .bancos button:is(:hover, :focus-visible) {
    border-color: var(--cor);
    box-shadow: 0 6px 18px rgb(0 0 0 / 8%);
    transform: translateY(-2px);
  }
  .escolhido {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border: 1.5px solid var(--cor);
    border-radius: var(--r-g);
  }
  .escolhido span {
    display: grid;
  }
  .escolhido small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .ensaio input {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .ensaio {
    min-height: 34px;
    gap: 10px;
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
  @media (prefers-reduced-motion: reduce) {
    .bancos button {
      transition: none;
      transform: none !important;
    }
  }
  @media (max-width: 460px) {
    .dois {
      grid-template-columns: 1fr;
    }
  }
</style>
