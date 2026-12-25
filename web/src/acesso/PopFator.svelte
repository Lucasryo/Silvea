<script lang="ts">
  import { onDestroy } from 'svelte';
  import { ehErro, ErroApi, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Desenho from './Desenho.svelte';
  import Reservas from './Reservas.svelte';
  import Seis from './Seis.svelte';
  import type { Qr } from './tipos';

  /** Ligar, trocar os códigos de reserva ou desligar a segunda chave. A senha vem antes: a mesa pode estar vazia. */
  const { que, de, onfecha, onmudou }: { que: 'ligar' | 'reservas' | 'desligar'; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  let senha = $state('');
  // svelte-ignore state_referenced_locally
  let passo = $state<'senha' | 'codigo' | 'guarda'>(que === 'reservas' ? 'codigo' : 'senha');
  let desenho = $state.raw<Qr | null>(null);
  let reservas = $state.raw<string[]>([]);
  let erro = $state('');
  let indo = $state(false);
  let ligou = false;
  onDestroy(() => ligou && festa.mostra('Duas chaves na porta', 'A senha sozinha não abre mais.'));
  function falhou(e: unknown): void {
    erro = e instanceof ErroApi && e.codigo === 'muitas_tentativas' ? `Muitas tentativas. Tente de novo em ${Math.ceil(e.segundos / 60)} min.` : recado(e);
    // A senha só se confere junto com o código ao desligar.
    if (ehErro(e, 'senha_errada')) {
      passo = 'senha';
      senha = '';
    }
  }
  async function daSenha(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!senha || indo) return;
    erro = '';
    if (que === 'desligar') return void (passo = 'codigo');
    indo = true;
    try {
      desenho = await pede<Qr>('POST', '/eu/fator', { senha });
      passo = 'codigo';
    } catch (x) {
      falhou(x);
    }
    indo = false;
  }
  async function manda(codigo: string, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      if (que === 'desligar') {
        await pede('POST', '/eu/fator/desligar', { senha, codigo });
        avisos.mostra('Segunda chave desligada. Agora só a senha abre a porta.');
        onmudou();
        fecha();
      } else {
        reservas = (await pede<{ reservas: string[] }>('POST', que === 'ligar' ? '/eu/fator/confirmar' : '/eu/fator/reservas', { codigo })).reservas;
        passo = 'guarda';
        onmudou();
      }
    } catch (x) {
      falhou(x);
    }
    indo = false;
  }
  const TITULO = { ligar: 'Segunda chave', reservas: 'Códigos de reserva novos', desligar: 'Desligar a segunda chave' };
</script>

<Pop capa="aparelho" titulo={passo === 'guarda' ? 'Guarde a chave reserva' : TITULO[que]} sub={passo === 'guarda' ? '' : que === 'ligar' ? 'Quem descobrir a sua senha ainda precisa do seu celular.' : que === 'reservas' ? 'Os antigos param de valer.' : 'A senha sozinha volta a abrir a porta.'} {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    {#if passo === 'senha'}
      <form class="pilha" onsubmit={daSenha}>
        <label class="campo"><span>A sua senha</span><input class="entrada" type="password" autocomplete="current-password" data-foco aria-invalid={erro ? 'true' : undefined} bind:value={senha} /></label>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={!senha || indo}>Continuar</button>
      </form>
    {:else if passo === 'codigo'}
      <div class="pilha">
        {#if desenho}<p>Abra no celular um aplicativo de códigos, como o Google Authenticator, e aponte para o desenho.</p><Desenho {...desenho} />{/if}
        <Seis {indo} {erro} reserva={que !== 'ligar'} acao={que === 'desligar' ? 'Desligar' : 'Continuar'} onmanda={(c) => manda(c, fecha)} />
      </div>
    {:else}<Reservas codigos={reservas} de="{sessao.clinica?.nome}, {sessao.eu?.usuario.email}" onpronto={() => { ligou = que === 'ligar'; fecha(); }} />{/if}
  {/snippet}
</Pop>
