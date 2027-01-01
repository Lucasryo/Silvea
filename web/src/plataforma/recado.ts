import { primeiro } from '../nucleo/texto';
import type { Implantacao } from './empresa';

type Item = Implantacao['itens'][number];
const COM = { sozinho: 'Trabalha só', secretaria: 'Com secretária', equipe: 'Com equipe' };
const RECEBE = { particular: 'particular', convenio: 'convênio', os_dois: 'particular e convênio' };
const VEM = { agora: 'começando agora', sistema: 'veio de outro sistema' };
/** As três respostas da clínica, numa linha. */
export const respostasDe = (x: Item): string => {
  const d = x.dentro;
  return d ? [d.com && COM[d.com], d.recebe && RECEBE[d.recebe], d.vem && VEM[d.vem]].filter(Boolean).join(', ') : '';
};
/** Onde parou e há quanto tempo, do que aconteceu na clínica. */
export function paradaDe(x: Item): string {
  const d = x.dentro;
  if (!d || !d.falta) return '';
  const ha = d.parada_dias;
  return `Falta${d.falta.startsWith('os ') ? 'm' : ''} ${d.falta}${ha ? `, ${ha === 1 ? 'parada desde ontem' : `parada há ${ha} dias`}` : ''}`;
}
const AJUDA: Record<string, string> = {
  pagar: 'Vi que a clínica já está montada e falta só o pagamento. Ficou alguma dúvida sobre ele?',
  trazer: 'Vi que falta trazer os pacientes do outro sistema. Se quiser, me diga qual é, e eu explico como tirar o arquivo.',
  horario: 'Falta só dizer os dias e as horas em que você atende. Leva um minuto, e eu fico por aqui se precisar.',
  precos: 'Falta dizer quanto custa cada atendimento. Dá para deixar em branco o que ainda não sabe.',
  convenio: 'Falta cadastrar os convênios que você atende. É escolher na lista, e o valor pode ficar para depois.',
  equipe: 'Falta dar o acesso a quem trabalha com você. Posso fazer junto, se preferir.',
  marcar: 'A clínica está pronta: falta só marcar o primeiro horário. Quer que eu mostre como?',
  atender: 'O primeiro horário já está marcado. Antes dele, dá para ensaiar uma consulta inteira sem gravar nada. Quer o caminho?',
  receber: 'As primeiras consultas já aconteceram. Quer ver como receber e dar o recibo por lá?',
};
/** O que mandar agora, para uma pessoa da Silvea ler, ajustar e enviar. Nada sai sozinho. */
export const mensagemDe = (x: Item, eu: string): string => `Oi, ${primeiro(x.responsavel)}! ${/^equipe/i.test(eu) ? 'Aqui é da Silvea' : `Aqui é ${primeiro(eu)}, da Silvea`}. ${AJUDA[x.dentro?.onde ?? ''] ?? 'Como estão indo os primeiros dias com o sistema?'}`;
