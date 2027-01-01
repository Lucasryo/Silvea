import { describe, expect, it } from 'vitest';
import { espaco, folgaDe, LIMITES, ORDEM, parte, quanto, resta } from './limites';
import { acerta, ensaio, frase, prazo, valor, type PedidoIa } from './ia';
import { codigoNo, daParaMandar, DE_VOLTA, enderecoRuim, levaDe, muda, pareceDado, podeEmPalavras, saudeDe, separa, venceDe, type Ligacao } from './tipos';

const l = (id: string, estado: Ligacao['estado'], grupo = 'dados'): Ligacao => ({ id, nome: id, texto: '', grupo, estado, saude: null, precisa: [], final: null, versao: 0 });

it('pedir o dinheiro de volta não exige motivo: abre pronto para mandar', () => {
  expect(daParaMandar(DE_VOLTA.assunto, DE_VOLTA.texto)).toBe(true);
  expect(daParaMandar('Dúvida', '  ')).toBe(false);
});
describe('o diretório', () => {
  it('n8n, Make e Zapier não aparecem como ligados por causa das chaves', () => {
    const v = separa([l('chaves', 'ligada'), l('automacao', 'com_problema')]);
    expect(v.ligadas.map((x) => x.id)).toEqual(['chaves']);
    expect(v.paraLigar.flatMap((g) => g.v).map((x) => x.id)).toEqual(['automacao']);
  });
  it('põe o problema na frente, e o que espera contrato no fim', () => {
    const v = separa([l('chaves', 'ligada'), l('tiss', 'espera_contrato', 'dinheiro'), l('avisos', 'com_problema'), l('calendario', 'desligada', 'agenda')]);
    expect(v.ligadas.map((x) => x.id)).toEqual(['avisos', 'chaves']);
    expect(v.paraLigar.map((g) => g.t)).toEqual(['Agenda']);
    expect(v.esperam.map((x) => x.id)).toEqual(['tiss']);
  });
  it('conta a saúde numa frase', () => {
    const s = (certas: number, erradas: number): string => saudeDe({ estado: 'ligada', saude: { certas, erradas, ultima_em: 'x', ultimo_erro: null } }, () => 'hoje, 10:20');
    expect(s(12, 0)).toBe('12 passagens, sem falha. A última, hoje, 10:20.');
    expect(s(11, 1)).toBe('1 falhou de 12. A última, hoje, 10:20.');
    expect(s(0, 0)).toBe('Nada passou por ela ainda.');
  });
  it('toda ligação diz o que nunca sai, até uma que ainda não existe', () => {
    for (const id of ['chaves', 'avisos', 'calendario', 'whatsapp_oficial', 'botao_no_site', 'automacao', 'ia', 'outra']) expect(levaDe(id).nunca.length).toBeGreaterThan(10);
  });
});

describe('chave', () => {
  const agora = Date.parse('2026-12-21T13:20:00Z');
  it('avisa um mês antes de vencer', () => {
    expect(venceDe('2026-12-21T13:19:00Z', agora)).toMatchObject({ foi: true, t: 'Venceu' });
    expect(venceDe('2027-01-10T13:20:00Z', agora)).toEqual({ t: 'Vence em 20 dias', perto: true, foi: false });
    expect(venceDe('2027-12-21T13:20:00Z', agora)).toEqual({ t: 'Vale por mais 12 meses', perto: false, foi: false });
  });
  it('separa olhar de mudar, e fala como gente', () => {
    expect(['agenda.ler', 'agenda.marcar', 'pacientes.gravar'].map(muda)).toEqual([false, true, true]);
    expect(podeEmPalavras(['agenda.ler', 'contatos.gravar'])).toBe('Vê a agenda e põe contato novo');
  });
});

describe('endereço do aviso', () => {
  it.each(['http://exemplo.com/x', 'exemplo.com', 'https://localhost/x', 'https://10.0.0.1/x', 'https://maquina.local/x', 'https://intranet/x'])('recusa %s', (t) => expect(enderecoRuim(t)).not.toBe(''));
  it('aceita um público e o campo vazio', () => {
    expect(enderecoRuim(' https://hook.exemplo.com/abc?d=1 ')).toBe('');
    expect(enderecoRuim('')).toBe('');
  });
});

describe('pedir ajuda', () => {
  it('acha o código no recado de erro', () => {
    expect(codigoNo('Algo falhou aqui. Código 3F9A-21BC.')).toBe('3F9A-21BC');
    expect(codigoNo('Algo falhou aqui.')).toBeNull();
  });
  it('avisa do que parece dado de paciente, e não confunde com hora nem valor', () => {
    expect(pareceDado('o CPF 000.000.000-00 não entra')).toContain('CPF');
    expect(pareceDado('ligar para (11) 90000-0004')).toContain('telefone');
    expect(pareceDado('mandei para pessoa@exemplo.com')).toContain('e-mail');
    expect(pareceDado('às 10:20 do dia 21/12/2026 cobrei R$ 1.250,00 e deu erro 3F9A-21BC')).toBe('');
  });
});

describe('limites do plano', () => {
  it('todo limite diz o que acontece no fim, e nenhum barra o cuidado', () => {
    for (const id of ORDEM) {
      expect(LIMITES[id].passou).toMatch(/\.$/);
      expect(LIMITES[id].passou).not.toMatch(/atend(er|imento) para|bloque/i);
    }
  });
  it('avisa em oitenta por cento', () => {
    expect([[7, 10], [8, 10], [10, 10], [99, null]].map(([usado, teto]) => folgaDe({ usado: usado!, teto: teto! }))).toEqual(['cabe', 'perto', 'cheio', 'livre']);
    expect([parte(5, 10), parte(20, 10), parte(5, null), parte(0, 0)]).toEqual([0.5, 1, 0, 1]);
  });
  it('fala o que resta', () => {
    expect(resta({ id: 'pessoas', usado: 5, teto: 6 })).toBe('Cabe mais 1 pessoa');
    expect(resta({ id: 'pessoas', usado: 7, teto: 6 })).toBe('Passou em 1 pessoa');
    expect(resta({ id: 'avisos', usado: 3, teto: 3 })).toBe('Chegou ao limite');
    expect(resta({ id: 'ia_mes', usado: 3, teto: null })).toContain('Sem limite');
    expect([espaco(900), espaco(8602), quanto('arquivos_mb', 2048)]).toEqual(['900 MB', '8,4 GB', '2 GB']);
  });
});

describe('a IA ligada', () => {
  const p = (ferramenta: string, mudancas: PedidoIa['mudancas'] = [], quando: string | null = null): PedidoIa => ({ ferramenta, titulo: 'x', quem: 'Otto Lemos', quando, mudancas }) as PedidoIa;
  it('o ensaio muda com o que está marcado e com o modo', () => {
    const r = (a: string[], m: 'le' | 'pede' | 'faz'): string[] => ensaio(a, m).map((x) => x.r);
    expect(new Set(r([], 'faz'))).toEqual(new Set(['nao_alcanca']));
    const tudo = ['agenda.ler', 'agenda.marcar', 'pacientes.ler', 'pacientes.gravar', 'contatos.gravar', 'dinheiro.ler', 'opinioes.ler'];
    expect(r(tudo, 'le')).not.toContain('faz');
    expect(r(tudo, 'pede')).not.toContain('faz');
    // Contato novo não tem volta: espera alguém até no modo sozinha.
    expect(ensaio(tudo, 'faz').filter((x) => x.r === 'espera')).toHaveLength(1);
  });
  it('fala o pedido numa frase', () => {
    expect(frase(p('marcar_horario', [], 'z'), () => 'amanhã, 10:00').join('|')).toBe('Marcar|Otto Lemos|, amanhã, 10:00');
    expect(frase(p('anotar_contato'), () => '').join('|')).toBe('Pôr|Otto Lemos| nos contatos');
    expect([valor('telefone', '11977770003'), valor('nascimento', '1990-02-03'), valor('situacao', 'cancelado'), valor('email', null)]).toEqual(['(11) 97777-0003', '03/02/1990', 'Desmarcado', '']);
  });
  it('só deixa acertar o que é escrito, e avisa do prazo perto do fim', () => {
    const m = [{ campo: 'situacao', antes: 'marcado', depois: 'cancelado' }, { campo: 'motivo', antes: null, depois: 'Viajou' }];
    expect([acerta(p('desmarcar_horario', m)), acerta(p('confirmar_horario', m))]).toEqual([['motivo'], []]);
    const agora = Date.parse('2026-12-21T13:20:00Z');
    expect(['2026-12-21T13:20:00Z', '2026-12-21T13:55:00Z', '2026-12-21T16:20:00Z', '2026-12-22T13:00:00Z'].map((t) => prazo(t, agora))).toEqual(['Venceu', 'Vence em 35 min', 'Vence em 3 h', '']);
  });
});
