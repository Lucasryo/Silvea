<script lang="ts">
  import { untrack } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import Frases from '../acesso/Frases.svelte';
  import Chaves from '../acesso/Chaves.svelte';
  import Dentro from '../acesso/Dentro.svelte';
  import DaTela from '../acesso/DaTela.svelte';
  import PopEmail from '../acesso/PopEmail.svelte';
  import PopSegredo from '../acesso/PopSegredo.svelte';
  import Certificado from '../certificado/Certificado.svelte';
  import DoProfissional from '../cadastro/DoProfissional.svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import Senhas from '../importar/Senhas.svelte';
  import { CARGOS } from '../modulos/regra';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Clinica } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';

  /** O que é da pessoa, não da clínica: como ela entra, como ela assina e o que ela sempre escreve. */
  const eu = $derived(sessao.eu!.usuario);
  const clinica = $derived(sessao.clinica as Clinica);
  const assina = $derived(sessao.pode('Prescrever') && Boolean(eu.profissional_id));
  const temPin = $derived(sessao.eu?.usuario.tem_pin !== false);
  let pop = $state.raw<{ q: 'pin' | 'senha' | 'email'; de: Origem } | null>(null);
  // A busca pede a janela direto: trocar a senha não passa por achar o botão.
  $effect(() => {
    if (!rota.parametros.has('faz')) return;
    const q = untrack(() => rota.colhe('faz'));
    if (q === 'pin' || q === 'senha') pop = { q, de: origemDe(null) };
  });
</script>

<div class="pagina pilha">
  <header class="linha"><Rosto nome={eu.nome} t={44} /><div class="cresce"><b>{eu.nome}</b><p class="apoio corta">{CARGOS.find((c) => c.v === eu.cargo)?.t} na {clinica.nome}, {eu.email}</p></div><button class="bt" onclick={() => sessao.sai()}>Sair</button></header>
  <Grupo titulo="Como você entra e confirma">
    <Item id="senha" nome="Senha" diz="Trocar tira você dos outros aparelhos na hora."><button class="bt" aria-label="Trocar a senha" onclick={(e) => (pop = { q: 'senha', de: origemDe(e) })}>Trocar</button></Item>
    {#if typeof eu.email_confirmado === 'boolean'}<Item id="email" nome="E-mail" tom={eu.email_confirmado ? '' : 'atencao'} diz={eu.email_confirmado ? 'Confirmado. É por ele que você volta se esquecer a senha.' : 'Falta confirmar. Sem isso, esquecer a senha deixa você do lado de fora.'}>{#if !eu.email_confirmado}<button class="bt" aria-label="Confirmar o e-mail" onclick={(e) => (pop = { q: 'email', de: origemDe(e) })}>Confirmar</button>{/if}</Item>{/if}
    <Item id="pin" nome="PIN" diz={assina ? `Assina ${pal.receita ? 'receita e documento' : 'documento'}, e confirma o que não tem volta.` : 'Confirma o que não tem volta, como passar o dia e estornar.'}><button class="bt" aria-label={temPin ? 'Trocar o PIN' : 'Criar o PIN'} onclick={(e) => (pop = { q: 'pin', de: origemDe(e) })}>{temPin ? 'Trocar' : 'Criar'}</button></Item>
    <Chaves />
    {#if sessao.pode('GerenciarUsuarios')}<Item nome="Aparelhos da equipe" diz="Quem está dentro agora, e onde." onabre={() => rota.vai('/acessos')} />{/if}
  </Grupo>
  <DaTela />
  <Dentro />
  {#if assina}
    <Grupo id="carimbo" titulo="O seu nome no papel" sub="Toque no carimbo para mudar">
      <div class="assina">
        <div class="folha"><DoProfissional id={eu.profissional_id!} /></div>
        <div class="texto">
          <p>Com o certificado, o papel sai em PDF assinado por você, e {pal.receita ? 'a farmácia' : 'quem recebe'} confere pelo código. Sem ele, sai com a linha para assinar à mão.</p>
          <Certificado />
        </div>
      </div>
    </Grupo>
  {/if}
  {#if sessao.pode('VerProntuario')}<Senhas />{/if}
  {#if sessao.pode('EditarProntuario')}<Frases />{/if}
</div>
{#if pop?.q === 'email'}<PopEmail de={pop.de} onfecha={() => (pop = null)} />{:else if pop}<PopSegredo que={pop.q} de={pop.de} onfecha={() => (pop = null)} />{/if}

<style>
  .pilha {
    max-width: 900px;
  }
  b {
    font-weight: 600;
  }
  .assina {
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr);
    gap: 24px;
    align-items: center;
    padding: 16px;
  }
  .folha {
    padding: 14px;
    border-radius: var(--r);
    background: var(--bandeja);
  }
  .texto {
    display: grid;
    gap: 12px;
  }
  @media (max-width: 800px) {
    .assina {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
