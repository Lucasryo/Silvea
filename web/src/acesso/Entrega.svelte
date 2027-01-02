<script lang="ts">
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';

  /** A senha que se entrega à pessoa, com o recado pronto. Aparece uma vez só: o sistema não a guarda legível. */
  interface Props { nome: string; email: string; senha: string; /** Já tinha acesso e só esqueceu a senha. */ volta?: boolean; onentregue: () => void }
  const { nome, email, senha, volta = false, onentregue }: Props = $props();
  const recado = $derived(`${primeiro(nome)}, ${volta ? 'a sua senha nova' : 'seu acesso'} na ${sessao.clinica!.nome}:\n${location.origin}\nE-mail: ${email}\nSenha: ${senha}\n${volta ? 'Ao entrar, o sistema pede que você escolha a sua.' : 'Troque a senha e crie o seu PIN em Minha conta.'}`);
  /** Copiado, está na mão de quem vai mandar: a janela fecha. Se o navegador não deixa, ela fica, para anotar. */
  const copia = (): Promise<void> => navigator.clipboard.writeText(recado).then(() => { onentregue(); avisos.mostra(`Copiado. Cole na conversa com ${primeiro(nome)}, e em nenhuma outra.`); }, () => avisos.ruim('O navegador não deixou copiar. Anote a senha antes de fechar.'));
</script>

<dl><dt>Endereço</dt><dd>{location.host}</dd><dt>E-mail</dt><dd>{email}</dd><dt>Senha</dt><dd class="senha">{senha}</dd></dl>
<div class="pilha"><button class="bt tinta todo" data-foco onclick={copia}>Copiar o recado e fechar</button><button class="bt todo" onclick={onentregue}>Já anotei</button></div>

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
