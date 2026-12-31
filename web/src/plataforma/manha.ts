import type { Plano } from '../gestao/tipos';
import { lista, plural } from '../nucleo/texto';
import { semResposta, valorVelho, type Assinante } from './assinaturas';
import { ha, type Resumo } from './console';
import type { Implantacao } from './empresa';
import { daCobranca, explica, tituloDe } from './explica';
import type { Area } from './papel';
import { oQueVale, parada, type Venda } from './venda';

/** Uma coisa que espera o dono, com o que é, por que importa e o lugar onde se resolve. */
export interface Espera { t: string; s: string; h: string; faz: string; tom: 'mal' | 'olhar' | '' }
export interface Manha { r: Resumo; planos: Plano[]; venda: Venda | null; assinantes: Assinante[]; chegando: Implantacao['itens'] }

/** O que está fora do ar vem primeiro; depois o que tira dinheiro, quem espera resposta, e por fim o que pode esperar o café. */
export function espera({ r, planos, venda, assinantes, chegando }: Manha, posso: (...a: Area[]) => boolean): Espera[] {
  const f: Espera[] = r.incidentes.filter((i) => i.nivel === 'mal' || !i.erro).map((i) => ({ t: i.titulo, s: `${i.texto} ${i.assumido ? 'Alguém já assumiu.' : `Aberto ${ha(i.abriu_em)}.`}`, h: `alertas/${i.id}`, faz: i.assumido || !posso('operacao') ? 'Acompanhar' : 'Assumir', tom: i.nivel }));

  const parou = venda && parada(venda, oQueVale(venda));
  if (parou) f.push({ t: 'A compra pelo site está parada', s: `${parou.t}. ${parou.s}`, h: 'venda', faz: 'Ver o que falta', tom: 'mal' });
  // Com a compra parada, o preço que falta já aparece em Pronto para vender.
  const semPreco = planos.filter((p) => p.no_site && p.preco <= 0).map((p) => p.nome);
  if (semPreco.length && !parou) f.push({ t: `${semPreco.length > 1 ? 'Os planos' : 'O plano'} ${lista(semPreco)} ${semPreco.length > 1 ? 'estão' : 'está'} no site sem preço`, s: 'Quem visita vê o plano, e não consegue assinar.', h: 'planos', faz: posso('cobranca') ? 'Pôr o preço' : 'Ver os planos', tom: 'olhar' });
  const mudas = assinantes.filter(semResposta);
  // A chave ruim já foi dita na linha de cima: aqui seria a mesma coisa duas vezes.
  if (mudas.length && !parou) f.push({ t: `${daCobranca(mudas[0]!.falhou_porque).t}, em ${plural(mudas.length, 'clínica', 'clínicas')}`, s: daCobranca(mudas[0]!.falhou_porque).efeito, h: 'assinaturas', faz: 'Resolver', tom: 'olhar' });
  const leitura = assinantes.filter((a) => a.pode_leitura && !a.leitura_em && !a.so_leitura);
  if (leitura.length) f.push({ t: `${plural(leitura.length, 'clínica não paga', 'clínicas não pagam')} há uma semana ou mais`, s: `${nomes(leitura.map((a) => a.nome))}. Continua funcionando até alguém decidir.`, h: 'assinaturas', faz: 'Decidir', tom: 'olhar' });
  const velho = assinantes.filter(valorVelho);
  if (velho.length) f.push({ t: `${plural(velho.length, 'clínica paga', 'clínicas pagam')} um valor diferente do contrato`, s: `${nomes(velho.map((a) => a.nome))}.`, h: 'assinaturas', faz: 'Acertar', tom: '' });
  if (r.atrasadas) f.push({ t: plural(r.atrasadas, 'mensalidade atrasada', 'mensalidades atrasadas'), s: 'O dia já passou, e ninguém marcou como pago.', h: 'cobranca/atrasadas', faz: 'Ver quem', tom: '' });

  const { novos_sem_dono: novos = 0, passaram_do_prazo: tarde = 0 } = r.chamados ?? {};
  const conversa = r.chamado_da_vez ? `chamados/${r.chamado_da_vez}` : 'chamados';
  if (tarde) f.push({ t: plural(tarde, 'chamado passou do prazo', 'chamados passaram do prazo'), s: 'A clínica espera resposta há mais tempo do que o combinado.', h: conversa, faz: 'Responder', tom: 'olhar' });
  else if (novos) f.push({ t: plural(novos, 'chamado novo', 'chamados novos'), s: 'Uma clínica pediu ajuda, e ninguém respondeu ainda.', h: conversa, faz: 'Responder', tom: '' });
  if (r.querem_entrar) f.push({ t: plural(r.querem_entrar, 'pessoa pediu para entrar', 'pessoas pediram para entrar'), s: 'Quer usar a Silvea e espera o link.', h: 'abertura', faz: 'Responder', tom: '' });
  if (r.pedidos) f.push({ t: plural(r.pedidos, 'pedido de recurso sem resposta', 'pedidos de recurso sem resposta'), s: 'Uma clínica quer usar algo que o plano dela não leva.', h: 'recursos/pedidos', faz: posso('operacao') ? 'Responder' : 'Ver o pedido', tom: '' });
  const travou = chegando.filter((x) => x.trava);
  if (travou.length) f.push({ t: `${plural(travou.length, 'clínica travou', 'clínicas travaram')} na chegada`, s: travou.length === 1 ? `${travou[0]!.clinica.nome}: ${travou[0]!.trava}` : `${nomes(travou.map((x) => x.clinica.nome))}.`, h: 'implantacao', faz: 'Ver onde', tom: '' });

  // Defeito que abriu alerta diz o que é, e não quantas vezes. Os outros entram numa conta só.
  const doErro = r.incidentes.filter((i) => i.erro && i.nivel !== 'mal');
  f.push(...doErro.map((i): Espera => ({ t: tituloDe(i.erro!), s: explica(i.erro!).efeito, h: `alertas/${i.id}`, faz: i.assumido ? 'Acompanhar' : 'Ver o que houve', tom: explica(i.erro!).tom === 'agora' ? 'olhar' : '' })));
  const defeitos = r.erros.novos + r.erros.voltaram;
  if (defeitos && !doErro.length) f.push({ t: plural(defeitos, 'defeito novo no sistema', 'defeitos novos no sistema'), s: r.erros.voltaram ? 'Algum já tinha sido resolvido e voltou.' : 'Nunca tinha acontecido antes.', h: r.erros.voltaram ? 'erros' : 'erros/ordem=novo', faz: 'Ver', tom: '' });
  if (r.paradas) f.push({ t: plural(r.paradas, 'clínica parada', 'clínicas paradas'), s: 'Ninguém entra há cinco dias ou mais.', h: 'uso/ordem=parada', faz: 'Ver quem', tom: '' });
  // O vermelho nunca fica embaixo de quem pode esperar. O resto segue a ordem em que entrou.
  return f.sort((a, b) => Number(b.tom === 'mal') - Number(a.tom === 'mal'));
}
const nomes = (l: string[]): string => lista(l.length > 3 ? [...l.slice(0, 3), `mais ${l.length - 3}`] : l);
