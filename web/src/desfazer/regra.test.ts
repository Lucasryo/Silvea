import { describe, expect, it } from 'vitest';
import { leCabecalho, lugarDe, oQueFica, oQuePede, parte, semPergunta, type Previa, type PassoNaLista } from './regra';

const base: Previa = { versao: 'v', titulo: 'Chegada de Nair', quem: 'Bia', quando: 'hoje', peso: 'leve', pode: true, por_que_nao: null, no_lugar: null, volta: ['Volta para confirmado'], fica: [], junto: [], pede: { motivo: false, pin: false } };
const junto = { id: 'j', frase: 'O pagamento de R$ 400,00', obrigatorio: false, pode: true, por_que_nao: null, pede: { motivo: true, pin: true } };

describe('desfazer', () => {
  it('lê o passo do cabeçalho com acento, e ignora o que não é passo', () => {
    expect(leCabecalho(encodeURIComponent('{"id":"1","titulo":"Marcou Ângela às 14:00","peso":"leve","pode":true}'))?.titulo).toBe('Marcou Ângela às 14:00');
    expect([null, '', '%', '{}', 'nada'].map(leCabecalho)).toEqual([null, null, null, null, null]);
  });
  it('só volta sem perguntar quando não há nada para ler antes', () => {
    expect(semPergunta(base)).toBe(true);
    for (const muda of [{ pode: false }, { fica: ['A mensagem que já saiu'] }, { junto: [junto] }, { pede: { motivo: true, pin: false } }]) expect(semPergunta({ ...base, ...muda })).toBe(false);
  });
  it('o que vai junto soma o que pede', () => {
    const p = { ...base, junto: [junto] };
    expect(oQuePede(p, new Set())).toEqual({ motivo: false, pin: false });
    expect(oQuePede(p, new Set(['j']))).toEqual({ motivo: true, pin: true });
    expect(oQuePede({ ...p, junto: [{ ...junto, obrigatorio: true }] }, new Set())).toEqual({ motivo: true, pin: true });
  });
  it('dinheiro marcado para voltar junto não aparece no que fica', () => {
    const p = { ...base, junto: [junto], fica: ['R$ 400,00 já recebido por esta visita continua no caixa. Para tirar, marque o recebimento para voltar junto.', 'A mensagem que já saiu.'] };
    expect(oQueFica(p, new Set())).toHaveLength(2);
    expect(oQueFica(p, new Set(['j']))).toEqual(['A mensagem que já saiu.']);
  });
  it('corta a história no ponto em que a pessoa soltou', () => {
    const l = [3, 2, 1].map((h) => ({ id: String(h), quando: `2026-12-21T1${h}:00:00Z` })) as PassoNaLista[];
    const { depois, antes } = parte(l, Date.parse('2026-12-21T12:00:00Z'));
    expect([depois.map((p) => p.id), antes.map((p) => p.id)]).toEqual([['3', '2'], ['1']]);
    expect(parte(l, null).antes).toHaveLength(3);
  });
  it('sabe para onde ir, e cala quando não sabe', () => expect([lugarDe('devolver'), lugarDe('pedir')]).toEqual(['/caixa', '']));
});
