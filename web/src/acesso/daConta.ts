import type { Id, Instante } from '../nucleo/tipos';

/** O que mexeram na conta de quem está na tela, ou o que quem atende precisa saber da equipe. Vem de `/eu/avisos`. */
export interface AvisoDaConta { id: Id; tipo: string; em: Instante; visto: boolean; dados: Record<string, unknown>; por: string | null; pessoa: string | null; /** O pedido de que ele fala já não está esperando. */ acabou?: boolean }

/** O que houve, e o que fazer se não era para ter havido. `quando` já vem falado. */
export function diz(a: AvisoDaConta, hora: (i: Instante) => string): { o_que: string; senao: string } {
  const t = (c: string): string => String(a.dados[c] ?? '');
  const alguem = a.por ?? 'Alguém da gerência';
  switch (a.tipo) {
    case 'senha_trocada':
      return a.por ? { o_que: `${a.por} deu uma senha nova à sua conta.`, senao: 'Não pediu? Pergunte a quem deu, hoje.' } : { o_que: 'A sua senha foi trocada.', senao: 'Não foi você? Saia dos outros aparelhos em Minha conta e escolha outra.' };
    case 'aparelho': return { o_que: `A sua conta foi aberta num aparelho novo: ${t('aparelho') || 'sem nome'}.`, senao: 'Não foi você? Encerre em Minha conta e troque a senha.' };
    case 'dois_passos': return { o_que: 'A segunda chave da sua conta foi ligada.', senao: 'Não foi você? Fale com a gerência.' };
    case 'um_passo': return { o_que: a.por ? `${a.por} tirou a segunda chave da sua conta.` : 'A segunda chave da sua conta foi desligada.', senao: 'Não pediu? Ligue de novo em Minha conta.' };
    case 'tentativas': return t('de') === 'pin' ? { o_que: 'Erraram o seu PIN cinco vezes dentro da sua conta.', senao: 'Não foi você? Troque a senha e encerre os outros aparelhos.' } : { o_que: 'Erraram a sua senha várias vezes, e ninguém entrou.', senao: 'Não foi você? Ligue a segunda chave em Minha conta.' };
    case 'prova_espera': return a.acabou ? { o_que: 'Pediram um PIN novo para a sua conta sem o PIN antigo.', senao: 'O pedido já não está esperando. Não foi você? Troque a senha.' } : { o_que: `Pediram um PIN novo para a sua conta sem o PIN antigo. Vale a partir de ${hora(t('ate'))}.`, senao: 'Não foi você? Use o seu PIN antigo para confirmar que é você, e o pedido cai.' };
    case 'prova_de_outro': return a.acabou ? { o_que: `${a.pessoa ?? 'Uma pessoa da equipe'} pediu um PIN novo sem o antigo.`, senao: 'O pedido já não está esperando.' } : { o_que: `${a.pessoa ?? 'Uma pessoa da equipe'} pediu um PIN novo sem o antigo. Vale a partir de ${hora(t('ate'))}.`, senao: 'Confirme com a pessoa, por voz ou ao vivo. Não foi ela? Encerre o acesso em Equipe.' };
    // Quem foi convidado põe o próprio registro: o nome não se repete.
    case 'novo_registro': return { o_que: `${alguem} ${t('nome') === alguem ? 'já pode' : `pôs ${t('nome')} para`} atender${t('registro') ? `, com ${t('registro')}` : ''}.`, senao: 'Não reconhece? Fale com a gerência e com a Silvea.' };
    case 'novo_leitor': return { o_que: `${alguem} deu a ${t('nome')} acesso ao prontuário.`, senao: 'Não reconhece? Fale com a gerência.' };
    case 'espera_cancelada': return { o_que: 'A Silvea parou o pedido de PIN novo da sua conta, que saiu de todos os aparelhos.', senao: 'Foi você quem pediu? Use o PIN antigo, ou peça de novo.' };
    case 'sua_ficha': return { o_que: `${alguem} ${a.pessoa ? `pôs a sua ficha de quem atende${t('registro') ? `, com ${t('registro')},` : ''} na conta de ${a.pessoa}` : 'tirou a sua ficha de quem atende da sua conta'}.`, senao: 'Não pediu? Fale com a gerência e com a Silvea, hoje.' };
    case 'ficha_mudou': return { o_que: `${alguem} pôs a ficha de ${t('nome')}${t('registro') ? `, com ${t('registro')},` : ''} na conta de ${a.pessoa ?? 'outra pessoa'}.`, senao: 'Não reconhece? Fale com a dona da ficha e com a gerência.' };
    default: return { o_que: 'Mexeram na sua conta.', senao: 'Não foi você? Fale com a gerência.' };
  }
}
