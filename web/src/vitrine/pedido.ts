import { cortesia, paraTodos } from '../assistente/fala';
import { ehOrdem, onde } from '../faz/alheio';
import { dona } from '../faz/contextos';
import { entende, type Contexto, type Faz, type Passo } from '../faz/entende';
import { diaClaro } from '../faz/quando';
import { reais } from '../nucleo/dinheiro';
import { alta, hora, somaDias } from '../nucleo/tempo';
import { lista, plural } from '../nucleo/texto';
import type { Dia } from '../nucleo/tipos';
import type { entende as LePergunta, Tema } from '../pergunta/entende';

/**
 * O pedido que a pessoa escreve no site, lido pelo mesmo leitor que trabalha dentro da Silvea. Aqui só se diz o que ele
 * entendeu e o que faria: não há clínica por trás, nada se grava e nada sai do navegador.
 */
export interface Parte { t: string; /** O que veio da frase, e na Silvea se troca com um toque. */ b?: true; /** O que faltou dizer. */ falta?: true }
export interface Volta {
  jeito: 'hora' | 'espera' | 'resposta' | 'nao';
  partes: Parte[];
  texto?: string;
  botao?: string;
  nota: string;
  /** O fim da frase que resolve o que faltou. */
  completa?: string[];
}

/** O nome, o botão e o que se diz embaixo são os do cartão de verdade: `pedido.test.ts` confere com `faz/regras.ts`. */
export const CARTAO: Record<Faz, [abre: string, botao: string, nota: string]> = {
  marcar: ['Marcar', 'Marcar', 'Dá para desfazer.'], remarcar: ['Mudar', 'Mudar o horário', 'Dá para desfazer.'], desmarcar: ['Tirar da agenda', 'Tirar da agenda', 'Dá para desfazer.'],
  volta: ['Pedir retorno', 'Pedir o retorno', 'Dá para desfazer.'], bloquear: ['Fechar a agenda', 'Fechar a agenda', 'Ninguém marca enquanto estiver fechado. Dá para desfazer.'],
  receita: ['Receita', 'Levar para a receita', 'Alergia e remédio em uso são conferidos lá. Assinar é com você.'],
  atestado: ['Atestado', 'Levar para o papel', 'Você confere e emite com o seu PIN.'], exame: ['Pedido de exame', 'Levar para o papel', 'Você confere e emite com o seu PIN.'], encaminha: ['Encaminhamento', 'Levar para o papel', 'Você confere e emite com o seu PIN.'],
  receber: ['Receber', 'Abrir o recebimento', 'Nada entra no caixa antes de você confirmar.'], pix: ['Cobrar no Pix', 'Gerar o Pix', 'Só entra no caixa depois de confirmado.'], despesa: ['Despesa', 'Levar para o caixa', 'Nada entra no caixa antes de você confirmar.'],
  recado: ['Recado', 'Enviar', 'Dá para desfazer durante uma hora.'], atraso: ['Avisar que atrasou', 'Avisar', 'Vai para a equipe, não para quem espera.'], tarefa: ['Tarefa', 'Criar a tarefa', 'Dá para desfazer.'],
  baixa: ['Baixa no estoque', 'Abrir o item', 'Nada sai do estoque antes de você lançar.'], mensagem: ['Mensagem', 'Deixar pronta', 'Nada sai sozinho: ela espera em Mensagens prontas, nos Recados.'],
  chegou: ['Marcar a chegada', 'Marcar a chegada', 'Dá para desfazer.'], faltou: ['Marcar a falta', 'Marcar a falta', 'Dá para desfazer.'], confirmou: ['Marcar como confirmado', 'Marcar como confirmado', 'Dá para desfazer.'],
  espera: ['Pôr na lista de espera', 'Pôr na lista', 'Quando abrir vaga, a Silvea mostra quem cabe. Dá para desfazer.'], cadastra: ['Cadastrar', 'Abrir a ficha', 'Só o nome é preciso. O resto entra quando der.'],
  ficha: ['Abrir a ficha', 'Abrir a ficha', ''], imprimir: ['Imprimir a agenda', 'Ver a folha', ''],
};
/** O que a conversa faz sem mais um toque, se a frase disse tudo. É a mesma lista de `assistente/regra.ts`. */
const NA_HORA: Faz[] = ['marcar', 'remarcar', 'tarefa'];
const FORMA: Record<string, string> = { pix: 'Pix', credito: 'crédito', debito: 'débito', dinheiro: 'dinheiro', boleto: 'boleto', convenio: 'convênio', transferencia: 'transferência' };

const RESPOSTA: Record<Tema, [abre: string, nota: string]> = {
  entrou: ['Quanto entrou', 'O total e cada entrada, direto do Caixa.'], saiu: ['Quanto saiu', 'O total e cada conta, direto do Caixa.'], deve: ['Quem deve', 'Cada conta vencida, com o dia e o valor.'],
  confirmar: ['Quem falta confirmar', 'Os horários sem confirmação, tirados da agenda.'], faltou: ['Quem faltou', 'A lista, com o dia, a hora e quem ia atender.'], atendidos: ['Quantos atendimentos', 'O total, e quantos de cada profissional.'],
  livre: ['Horário livre', 'As vagas da agenda. Um toque numa delas já marca.'], esperando: ['Quem espera agora', 'Quem já chegou, na ordem de chegada.'], acabando: ['O que está acabando', 'O material que precisa de compra, o mais urgente primeiro.'],
  proximo: ['O próximo', 'Quem já chegou e está na vez, com o botão de chamar.'], repasse: ['O que cada um tem para receber', 'A conta do mês, direto dos Repasses.'],
  quem_vem: ['Quem vem', 'Cada horário, com quem ainda não confirmou.'], valeu: ['A Silvea se pagou', 'O que voltou para a clínica porque alguém foi atrás.'],
  remedio: ['Conferir o remédio', 'A alergia e os remédios da ficha, e a bula na Anvisa. Dose quem diz é você.'], pessoa: ['Conferir a ficha', 'Alergia, última vinda e o que está em aberto, antes de a pessoa entrar.'],
};

const b = (t: string): Parte => ({ t, b: true });
const liga = (antes: string, t: string | undefined): Parte[] => (t ? [...(antes ? [{ t: antes }] : []), b(t)] : []);

function quandoDe(p: Passo, hoje: Dia): string {
  const dia = p.dia ? `${p.perto ? 'perto de ' : ''}${diaClaro(p.dia.v, hoje).toLowerCase()}` : '';
  const ate = p.ate ? `até ${diaClaro(p.ate.v, hoje).toLowerCase()}` : '';
  return [dia, ate, p.hora ? `às ${hora(p.hora.v)}` : (p.turno?.v.diz ?? '')].filter(Boolean).join(', ');
}

function cartao(p: Passo, c: Contexto): Volta {
  const [abre, botao, nota] = CARTAO[p.faz];
  const nome = (id: string | undefined): string | undefined => c.profissionais.find((x) => x.id === id)?.nome;
  const quem = p.quem?.v;
  const quando = quandoDe(p, c.hoje);
  const partes: Parte[] = [{ t: p.papel ? 'Declaração de comparecimento' : p.faz === 'mensagem' && p.motivo ? 'Confirmar o horário' : p.encaixe ? 'Marcar encaixe' : abre }];
  if (p.repete) partes.push({ t: 'igual à' }, b('última'));
  if (p.remedios?.length) partes.push(...liga('com', lista(p.remedios.map((r) => [r.nome, r.como].filter(Boolean).join(', ')))));
  if (p.dias) partes.push(...liga('de', plural(p.dias.v, 'dia', 'dias')));
  if (p.minutos) partes.push(b(`${p.minutos.v} min`));
  if (p.quantidade) partes.push(b(String(p.quantidade.v)));
  partes.push(...liga(p.quantidade ? 'de' : '', p.item?.v), ...liga('', c.tipos.find((x) => x.id === p.tipo?.v)?.nome.toLowerCase()), ...liga('', p.valor && reais(p.valor.v)));
  if (p.faz === 'bloquear') partes.push(...liga('de', p.todos ? 'toda a clínica' : nome(p.prof?.v)));
  partes.push(...liga(['receber', 'pix', 'ficha', 'chegou', 'faltou', 'confirmou'].includes(p.faz) ? 'de' : ['remarcar', 'desmarcar'].includes(p.faz) ? '' : 'para', quem ?? (p.dela && 'a mesma pessoa')), ...liga('para', p.para?.v.nome), ...liga('para', p.area?.v));
  if (p.exames) partes.push(...liga('com', p.exames.v));
  if (p.faz !== 'bloquear') partes.push(...liga('com', nome(p.prof?.v)));
  if (quando) partes.push(...liga(p.faz === 'remarcar' ? 'para' : p.faz === 'imprimir' || p.faz === 'desmarcar' ? 'de' : '', quando));
  if (p.forma) partes.push(...liga('em', FORMA[p.forma.v]));
  if (p.motivo && p.faz !== 'mensagem') partes.push(...liga('por', p.motivo.v.toLowerCase()));

  // Só se pergunta aqui o que ninguém adivinha: o resto a Silvea completa com a agenda e a ficha.
  const agenda = p.faz === 'marcar' || p.faz === 'remarcar';
  const pede = ['chegou', 'faltou', 'confirmou', 'marcar', 'remarcar', 'desmarcar', 'receita', 'atestado', 'exame', 'encaminha', 'receber', 'pix', 'mensagem', 'ficha'].includes(p.faz) && !quem && !p.dela;
  const completa: string[] = [];
  if (p.naoServe) partes.push({ t: p.naoServe.v, falta: true });
  if (pede) { partes.push({ t: 'para quem?', falta: true }); completa.push('para a Nair', 'para o Igor'); }
  else if (agenda && !p.naoServe && !p.dia && !p.hora) { partes.push({ t: 'que dia e que hora?', falta: true }); completa.push('amanhã às 10h', 'sexta às 14h'); }
  else if (agenda && p.dia && !p.hora && !p.turno && !p.perto) { partes.push({ t: 'que hora?', falta: true }); completa.push('às 9h', 'às 14h'); }
  const falta = partes.some((x) => x.falta);
  // "Às 2" é da tarde quase sempre, e quase não basta: a pessoa confere antes.
  const olha = p.dia?.palpite || p.hora?.palpite;
  const naHora = NA_HORA.includes(p.faz) && !falta && !olha && !p.sobrou && (p.faz === 'tarefa' || Boolean(p.dia && p.hora));
  const sobra = p.sobrou ? ` Esta parte ela não usou, e avisa: “${p.sobrou}”.` : '';
  return {
    jeito: naHora ? 'hora' : 'espera', partes, ...(p.texto && { texto: p.texto.v }), botao,
    nota: `${falta ? 'Ela pergunta o que faltou.' : p.faz === 'tarefa' ? 'Já fica criada. Dá para desfazer.' : naHora ? 'Hora livre e nenhuma dúvida: já fica feito. Dá para desfazer.' : olha ? `Ela pede para conferir. ${nota}` : nota}${sobra}`.trim(),
    ...(completa.length && { completa }),
  };
}

/** Sem `pergunta`, a frase que é pergunta volta nula: quem lê pergunta só desce quando alguém faz uma. */
export function le(frase: string, hoje: Dia, minuto: number, pergunta: typeof LePergunta | null): Volta[] | null {
  const c: Contexto = { ...dona, hoje, minuto };
  const oi = cortesia(frase);
  if (oi) return [{ jeito: 'resposta', partes: [{ t: oi }], nota: '' }];
  const todos = paraTodos(frase, c);
  if (todos !== null) return [{ jeito: 'espera', partes: [{ t: 'Pedir confirmação' }, ...liga('para', 'todo mundo'), ...liga('de', diaClaro(todos || somaDias(hoje, 1), hoje).toLowerCase())], botao: 'Deixar todas prontas', nota: 'A lista inteira aparece, e quem não deve receber sai com um toque.' }];
  const { passos } = entende(frase, c);
  if (passos.length) return passos.map((p) => cartao(p, c));
  const ordem = ehOrdem(frase);
  if (!ordem && !pergunta) return null;
  const q = ordem ? null : pergunta!(frase, hoje);
  if (q) {
    const [abre, nota] = RESPOSTA[q.tema];
    const semDia = q.tema === 'pessoa' || q.tema === 'remedio' || (q.aberto && q.tema !== 'entrou' && q.tema !== 'saiu');
    const quem = q.pessoa?.quem || q.remedio?.quem || (q.tema === 'livre' ? c.profissionais.find((x) => q.quem && x.nome.toLowerCase().includes(q.quem))?.nome : '');
    return [{ jeito: 'resposta', partes: [{ t: abre }, ...liga('', q.remedio?.nome), ...liga(q.remedio ? 'para' : q.pessoa ? 'de' : 'com', quem ? alta(quem) : undefined), ...liga('', semDia ? undefined : q.quando.diz), ...liga('', q.turno?.diz)], nota }];
  }
  const o = ordem ? onde(frase) : null;
  return [{
    jeito: 'nao', partes: [{ t: ordem ? 'Isso ela não faz por conversa.' : 'Isso ela não entendeu.' }],
    nota: o ? `Ela diz isso na hora e mostra a tela onde se faz: ${o.assunto.toLowerCase()}.` : 'Ela diz isso na hora, e nada é feito no palpite. Tente com o que precisa, para quem e quando.',
  }];
}
