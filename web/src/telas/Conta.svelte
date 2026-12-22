<script lang="ts">
  import Frases from '../acesso/Frases.svelte';
  import Chaves from '../acesso/Chaves.svelte';
  import PopSegredo from '../acesso/PopSegredo.svelte';
  import DoProfissional from '../cadastro/DoProfissional.svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import { CARGOS } from '../modulos/regra';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Clinica } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';

  /** O que é da pessoa, não da clínica: como ela entra, como ela assina e o que ela sempre escreve. */
  const eu = $derived(sessao.eu!.usuario);
  const clinica = $derived(sessao.clinica as Clinica);
  const assina = $derived(sessao.pode('Prescrever') && Boolean(eu.profissional_id));
  let pop = $state.raw<{ q: 'pin' | 'senha'; de: Origem } | null>(null);
</script>

<div class="pagina pilha">
  <header class="linha"><Rosto nome={eu.nome} t={44} /><div class="cresce"><b>{eu.nome}</b><p class="apoio corta">{CARGOS.find((c) => c.v === eu.cargo)?.t} na {clinica.nome}, {eu.email}</p></div><button class="bt" onclick={() => sessao.sai()}><Icone nome="sair" t={16} />Sair</button></header>
  <Grupo titulo="Como você entra e confirma">
    <Item id="senha" nome="Senha" diz="Trocar tira você dos outros aparelhos na hora."><button class="bt" aria-label="Trocar a senha" onclick={(e) => (pop = { q: 'senha', de: origemDe(e) })}>Trocar</button></Item>
    <Item id="pin" nome="PIN" diz={assina ? 'Assina receita e documento, e confirma o que não tem volta.' : 'Confirma o que não tem volta, como passar o dia e estornar.'}><button class="bt" aria-label="Criar ou trocar o PIN" onclick={(e) => (pop = { q: 'pin', de: origemDe(e) })}>Criar ou trocar</button></Item>
    <Chaves />
    {#if sessao.pode('GerenciarUsuarios')}<Item nome="Aparelhos" diz="Onde você e a equipe estão dentro agora." onabre={() => rota.vai('/acessos')} />{/if}
  </Grupo>
  {#if assina}
    <Grupo titulo="O seu nome no papel" sub="Toque no carimbo para mudar">
      <div class="assina">
        <div class="folha"><DoProfissional id={eu.profissional_id!} /></div>
        <div class="texto">
          <p>Hoje a folha sai com a linha para assinar à mão. O PIN registra aqui dentro quem assinou e quando, e não substitui a assinatura no papel.</p>
          <p><b>Certificado digital A1</b> <span class="etiqueta atencao">Ainda não disponível</span></p>
          <p class="apoio">Quando chegar, você envia o arquivo uma vez, aqui. Ele fica trancado com o seu PIN: ninguém assina por você, nem a clínica, nem nós.</p>
        </div>
      </div>
    </Grupo>
  {/if}
  {#if sessao.pode('EditarProntuario')}<Frases />{/if}
</div>
{#if pop}<PopSegredo que={pop.q} de={pop.de} onfecha={() => (pop = null)} />{/if}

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
