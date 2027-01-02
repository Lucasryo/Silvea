<script lang="ts">
  import { naAba } from './nucleo/caixa';
  import { onMount } from 'svelte';
  import { ehErro, le, pede, recado } from './nucleo/api';
  import { pausa } from './nucleo/espera';
  import { avisos, festa } from './nucleo/avisos.svelte';
  import { parado } from './nucleo/parado.svelte';
  import { rota } from './nucleo/rota.svelte';
  import { aoVivo, sessao } from './nucleo/sessao.svelte';
  import { doSistema, TELAS } from './nucleo/telas';
  import type { Clinica } from './nucleo/tipos';
  import type Moldura from './Moldura.svelte';
  import Gota from './pecas/Gota.svelte';
  import Recados from './pecas/Recados.svelte';
  import Trava from './pecas/Trava.svelte';
  import Vazio from './pecas/Vazio.svelte';
  import Entrar from './telas/Entrar.svelte';
  import { daProva, doLink } from './acesso/caixa';
  import { DIRETO } from './nucleo/direto';
  import type { Falta } from './acesso/tipos';

  let erro = $state('');
  /** O endereço não é de nenhuma clínica: quase sempre foi uma letra errada. */
  let semClinica = $state(false);
  const [qual, ...resto] = location.host.split('.');
  let pronto = $state(false);

  /** O menu e o que mora nele. Quem está na porta não espera por isto: vem logo depois dela, e já chegou quando a senha confere. */
  let Casa = $state.raw<typeof Moldura>();
  async function traz(): Promise<void> {
    Casa ??= (await import('./Moldura.svelte')).default;
  }

  /** Quem acabou de abrir a clínica chega com um bilhete de uma vez só. Ele sai do endereço antes de ser usado. */
  async function chega(passe: string): Promise<void> {
    rota.vai('/comecar', true);
    // O endereço acabou de nascer: outro servidor pode levar um instante para saber dele.
    for (let i = 0; ; i++) {
      try {
        await pede('POST', '/entrar/chegada', { passe }, { publica: true });
        // Acabou de escolher o plano e de aceitar os termos: se falta pagar, vai direto para o pagamento.
        parado.entrou();
        return naAba.poe(DIRETO, '1');
      } catch (e) {
        if (i > 3 || !ehErro(e, 'nao_encontrado')) return;
        await pausa(600);
      }
    }
  }
  /** O link de quem esqueceu a senha. Sai do endereço na hora: quem olhar a tela, ou o histórico, não leva a chave. */
  const doEmail = location.pathname === '/entrar' ? doLink(location.hash) : null;
  let nova = $state(doEmail);
  if (doEmail) history.replaceState(null, '', '/entrar');
  // O do e-mail de quem abriu a clínica espera a pessoa entrar: sem a sessão dela, ele não serve para nada.
  const PROVA = 'silvea.prova', prova = daProva(location.hash);
  if (prova) {
    history.replaceState(null, '', location.pathname);
    naAba.poe(PROVA, prova);
  }
  // O pé da carta dos primeiros dias: para as próximas sem entrar, e diz que parou.
  const cartas = /^#cartas=([0-9a-f]{64})$/.exec(location.hash)?.[1];
  if (cartas) {
    history.replaceState(null, '', location.pathname);
    pede('POST', '/cartas/parar', { token: cartas }, { publica: true, repete: true }).then(() => avisos.mostra('Pronto. Você não recebe mais estas dicas.'), () => avisos.ruim('Este link venceu. As dicas param sozinhas depois do primeiro mês.'));
  }
  let daSenha = $state.raw<{ email: string; falta?: Falta; recado?: string } | null>(null);
  function falhou(e: unknown): void {
    semClinica = ehErro(e, 'nao_encontrado');
    erro = recado(e);
  }
  async function comeca(): Promise<void> {
    erro = '';
    // Junto com a sessão, não depois dela. Se falhar aqui, a espera lá embaixo tenta de novo e diz.
    if (rota.caminho !== '/entrar') traz().catch(() => {});
    const passe = /^#chegada=([0-9a-f]{64})$/.exec(location.hash)?.[1];
    if (passe) await chega(passe);
    try {
      if (rota.caminho === '/entrar') sessao.veste(await le<Clinica>('/clinica'));
      else {
        await sessao.abre();
        // Antes de desenhar: a aba que volta travada não mostra nada da clínica.
        if (!sessao.eu!.senha_provisoria) await parado.liga(sessao.eu!.usuario.id);
        await traz();
      }
    } catch (e) {
      // Sem sessão, a rota já virou /entrar. Falta só a marca da clínica.
      if (!ehErro(e, 'sem_sessao')) return falhou(e);
      try {
        sessao.veste(await le<Clinica>('/clinica'));
      } catch (x) {
        return falhou(x);
      }
    }
    pronto = true;
    traz().catch(() => {});
  }
  onMount(comeca);
  $effect(() => {
    if (sessao.eu && !Casa) traz().catch((e: unknown) => void (erro = recado(e)));
  });

  /** Com a senha que outra pessoa deu, o servidor só aceita a troca: nada mais liga antes dela. */
  const eu = $derived(sessao.eu?.senha_provisoria ? undefined : sessao.eu?.usuario.id);
  $effect(() => {
    if (eu) aoVivo.liga();
  });
  $effect(() => {
    const token = eu && naAba.le(PROVA);
    if (!token) return;
    naAba.tira(PROVA);
    // Link velho ou já usado não atrapalha quem só queria entrar: o e-mail continua para confirmar em Minha conta.
    pede('POST', '/eu/email/link', { token }).then(() => {
      if (sessao.eu) sessao.eu = { ...sessao.eu, usuario: { ...sessao.eu.usuario, email_confirmado: true } };
      avisos.mostra('E-mail confirmado. É por ele que você volta se esquecer a senha.');
    }, () => {});
  });
  $effect(() => aoVivo.ouve('modulos', () => void sessao.abre().catch(() => {})));

  $effect(() => {
    if (!eu) return;
    void parado.liga(eu);
    return parado.vigia();
  });
  /** Depois de montada, a tela fica embaixo da trava como estava. */
  let montou = $state(false);
  $effect(() => {
    if (!eu) montou = false;
    else if (pronto && !parado.travada) montou = true;
  });

  /** Quem pagou para entrar chega ao primeiro dia, mesmo que a notícia do pagamento tenha chegado antes da volta do Stripe. */
  const ENTRANDO = 'silvea.entrando';
  $effect(() => {
    if (!sessao.eu) return;
    if (!sessao.eu.a_pagar) naAba.tira(DIRETO);
    if (sessao.eu.a_pagar) {
      if (sessao.pode('ConfigurarModulos')) naAba.poe(ENTRANDO, '1');
    } else if (naAba.le(ENTRANDO)) {
      naAba.tira(ENTRANDO);
      rota.vai('/comecar', true);
      festa.mostra('A clínica está aberta', 'Agora é deixar do seu jeito.');
    }
  });

  const minhas = $derived(sessao.eu ? TELAS.filter((t) => t.pode()) : []);
  const menu = $derived(doSistema(minhas));
  const daRota = (t: { raiz: string }): boolean => t.raiz === rota.pedacos[0];
  const tela = $derived(menu.find(daRota) ?? minhas.find(daRota));
  /** A tela existe e esta pessoa não alcança: em vez de trocar de tela calada, diz por quê. */
  const barrada = $derived(sessao.eu && !tela ? TELAS.find(daRota) : undefined);
  $effect(() => {
    // Quem está entrando sai da porta por ela mesma, no fim do movimento: ir antes daqui levaria a pessoa duas vezes.
    if (sessao.eu && rota.caminho !== '/entrar' && !tela && !barrada && menu[0]) rota.vai(`/${menu[0].raiz}`, true);
  });
</script>

{#if pronto && rota.caminho === '/entrar' && sessao.clinica && nova}
  {#await import('./acesso/SenhaNova.svelte') then { default: SenhaNova }}<SenhaNova clinica={sessao.clinica} token={nova} onentrou={() => rota.vai('/', true)} onporta={(v) => { daSenha = v; nova = null; }} />{/await}
{:else if pronto && rota.caminho === '/entrar' && sessao.clinica}
  <Entrar clinica={sessao.clinica} veio={daSenha} />
{:else if pronto && sessao.eu?.senha_provisoria}
  {#await import('./acesso/SenhaPropria.svelte') then { default: SenhaPropria }}<SenhaPropria eu={sessao.eu} />{/await}
{:else if pronto && sessao.eu && sessao.clinica && (Casa || sessao.eu.a_pagar)}
  {#if montou || !parado.travada}{#if sessao.eu.a_pagar}{#await import('./ligacoes/PagaParaEntrar.svelte') then { default: PagaParaEntrar }}<PagaParaEntrar eu={sessao.eu} />{/await}{:else if Casa}<Casa telas={menu} atual={tela} {barrada} eu={sessao.eu} clinica={sessao.clinica} />{/if}{/if}
  {#if parado.travada || sessao.venceu}<Trava aberta={montou} />{/if}
{:else if semClinica}
  <Vazio titulo="Não achamos esta clínica" texto={`Não há clínica em ${qual}.${resto.join('.')}. Confira o endereço no link que ela mandou para você entrar.`}>
    <a class="bt tinta" href={`${location.protocol}//${resto.join('.')}/#entrar`}>Escrever de novo</a>
  </Vazio>
{:else if erro}
  <Vazio titulo="Não deu para abrir" texto={erro}><button class="bt tinta" onclick={comeca}>Tentar de novo</button></Vazio>
{:else}
  <div class="espera" role="status"><Gota t={40} /><span class="so-leitor">Abrindo</span></div>
{/if}
<Recados />

<style>
  .espera {
    display: grid;
    place-items: center;
    height: 100dvh;
    /* Só aparece se demorar: piscar um carregando cansa mais do que esperar. */
    animation: surge 300ms 500ms backwards;
  }
</style>
