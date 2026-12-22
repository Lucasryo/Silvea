<script lang="ts">
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';

  /** A senha que se entrega à pessoa, com o recado pronto. Aparece uma vez só: o sistema não a guarda legível. */
  interface Props { nome: string; email: string; senha: string; /** Já tinha acesso e só esqueceu a senha. */ volta?: boolean; onentregue: () => void }
  const { nome, email, senha, volta = false, onentregue }: Props = $props();
  const recado = $derived(`${primeiro(nome)}, ${volta ? 'a sua senha nova' : 'seu acesso'} na ${sessao.clinica!.nome}:\n${location.origin}\nE-mail: ${email}\nSenha: ${senha}\n${volta ? 'Ao entrar, o sistema pede que você escolha a sua.' : 'Troque a senha e crie o seu PIN em Minha conta.'}`);
  const copia = (): Promise<void> => navigator.clipboard.writeText(recado).then(() => avisos.mostra('Copiado. Mande só para a pessoa.'), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

<dl><dt>Endereço</dt><dd>{location.host}</dd><dt>E-mail</dt><dd>{email}</dd><dt>Senha</dt><dd class="senha">{senha}</dd></dl>
<div class="pilha"><button class="bt tinta todo" data-foco onclick={copia}><Icone nome="copia" t={18} />Copiar o recado pronto</button><button class="bt todo" onclick={onentregue}>Já entreguei</button></div>

<style>
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 10px 20px;
    margin-bottom: 20px;
    padding: 18px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .senha {
    font-size: 16px;
    letter-spacing: 0.01em;
  }
</style>
