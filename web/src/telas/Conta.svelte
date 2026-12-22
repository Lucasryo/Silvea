<script lang="ts">
  import Frases from '../acesso/Frases.svelte';
  import PopSegredo from '../acesso/PopSegredo.svelte';
  import { CARGOS } from '../modulos/regra';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Clinica } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';
  import Logo from '../pecas/Logo.svelte';

  /** O que é da pessoa, não da clínica: como ela entra, como ela assina e o que ela sempre escreve. */
  const eu = $derived(sessao.eu!.usuario);
  const clinica = $derived(sessao.clinica as Clinica);
  const assina = $derived(sessao.pode('Prescrever') && Boolean(eu.profissional_id));
  let pop = $state.raw<{ q: 'pin' | 'senha'; de: Origem } | null>(null);
</script>

<div class="pagina">
  <header><Rosto nome={eu.nome} t={64} /><div class="cresce"><h1>{eu.nome}</h1><p class="apoio">{CARGOS.find((c) => c.v === eu.cargo)?.t} na {clinica.nome}, {eu.email}</p></div><button class="bt" onclick={() => sessao.sai()}><Icone nome="sair" t={18} />Sair</button></header>
  <div class="cartas">
    <button class="cartao carta sobe" onclick={(e) => (pop = { q: 'pin', de: origemDe(e) })}><i><Icone nome="cadeado" /></i><b>PIN</b><span>{assina ? 'Assina receita e documento, e confirma o que não tem volta.' : 'Confirma o que não tem volta, como passar o dia e estornar.'}</span><em>Criar ou trocar</em></button>
    <button class="cartao carta sobe" style:--i={1} onclick={(e) => (pop = { q: 'senha', de: origemDe(e) })}><i><Icone nome="escudo" /></i><b>Senha</b><span>Para entrar. Trocar tira você dos outros aparelhos na hora.</span><em>Trocar</em></button>
    {#if sessao.pode('GerenciarUsuarios')}<button class="cartao carta sobe" style:--i={2} onclick={() => rota.vai('/acessos')}><i><Icone nome="celular" /></i><b>Aparelhos</b><span>Onde você e a equipe estão dentro agora.</span><em>Ver</em></button>{/if}
  </div>
  {#if assina}
    <section class="assina sobe" style:--i={3}>
      <div class="papel" aria-hidden="true"><span class="linha"><Logo t={14} /><b>{clinica.nome}</b></span><i></i><i></i><i class="curta"></i><p>{eu.nome}</p></div>
      <div class="texto"><h2>A sua assinatura</h2>
        <p>Hoje a folha sai com a linha para assinar à mão. O PIN registra aqui dentro quem assinou e quando, e não substitui a assinatura no papel.</p>
        <div class="cert"><Icone nome="escudo" t={22} /><div><b>Certificado digital A1</b><span class="etiqueta atencao">ainda não disponível</span><p>Quando chegar, você envia o arquivo uma vez, aqui. Ele fica trancado com o seu PIN: ninguém assina por você, nem a clínica, nem nós.</p></div></div></div>
    </section>
  {/if}
  {#if sessao.pode('EditarProntuario')}<Frases />{/if}
</div>
{#if pop}<PopSegredo que={pop.q} de={pop.de} onfecha={() => (pop = null)} />{/if}

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px 18px;
    margin-bottom: 26px;
  }
  .cartas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 14px;
  }
  .carta {
    display: grid;
    gap: 5px;
    padding: 20px;
    text-align: left;
    align-content: start;
  }
  .carta i {
    display: grid;
    place-items: center;
    width: 42px;
    height: var(--alvo);
    margin-bottom: 8px;
    border-radius: var(--r);
    background: var(--suave);
    color: var(--link);
  }
  .carta span {
    color: var(--tinta-2);
  }
  em {
    margin-top: 6px;
    color: var(--link);
    font-style: normal;
    font-weight: 600;
  }
  b {
    font-weight: 600;
  }
  .assina {
    display: grid;
    grid-template-columns: 250px minmax(0, 1fr);
    gap: 36px;
    align-items: center;
    margin: 34px 0;
    padding: 28px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .papel {
    display: grid;
    gap: 11px;
    padding: 22px 20px 16px;
    border-radius: 4px;
    background: #fff;
    box-shadow: var(--sombra);
    font-size: 12.5px;
    transform: rotate(-2deg);
  }
  .papel .linha {
    gap: 9px;
    margin-bottom: 8px;
  }
  .papel i {
    height: 6px;
    border-radius: 3px;
    background: var(--linha);
  }
  .papel .curta {
    width: 60%;
  }
  .papel p {
    margin: 46px auto 0;
    padding: 6px 16px 0;
    border-top: 1px solid var(--tinta);
  }
  .texto {
    display: grid;
    gap: 10px;
    max-width: 62ch;
  }
  .cert {
    display: flex;
    gap: 14px;
    margin-top: 8px;
    padding-top: 16px;
    border-top: 1px solid var(--linha-forte);
  }
  .cert .etiqueta {
    white-space: nowrap;
  }
  .cert > :global(svg) {
    flex: none;
    color: var(--tinta-2);
  }
  .cert b {
    margin-right: 10px;
  }
  .cert p {
    margin-top: 6px;
    color: var(--tinta-2);
  }
  @media (max-width: 800px) {
    .assina {
      grid-template-columns: minmax(0, 1fr);
      gap: 26px;
      padding: 24px 20px;
    }
    .papel {
      width: 230px;
      justify-self: center;
    }
  }
</style>
