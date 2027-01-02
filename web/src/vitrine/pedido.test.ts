import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { CENAS, PEDIDOS } from '../../ferramentas/site-conteudo.mjs';
import { entende } from '../pergunta/entende';
import { CARTAO, le as leCom, type Volta } from './pedido';

const HOJE = '2026-12-21';
const le = (frase: string, hoje: string, minuto: number): Volta[] => leCom(frase, hoje, minuto, entende)!;
const um = (frase: string): Volta => { const l = le(frase, HOJE, 620); expect(l, frase).toHaveLength(1); return l[0]!; };
const diz = (v: Volta): string => v.partes.map((x) => x.t).join(' ');

describe('o pedido que a pessoa escreve no site', () => {
  it('tudo que o site sugere volta entendido, e nada sobra', () => {
    const frases = [...PEDIDOS.flatMap((g) => g.frases.map(([f]) => f)), ...CENAS.map((c) => c.frase.replace(/[[\]]/g, '')), 'Marca a Nair amanhã às 10h'];
    for (const f of frases) for (const v of le(f, HOJE, 620)) {
      expect(v.jeito, f).not.toBe('nao');
      expect(v.completa, f).toBeUndefined();
      expect(v.nota, f).not.toContain('não usou');
    }
  });
  it('a pergunta espera quem a lê, e o resto não', () => {
    expect(leCom('Quem falta confirmar amanhã?', HOJE, 620, null)).toBeNull();
    expect(leCom('Marca a Nair amanhã às 10h', HOJE, 620, null)).toHaveLength(1);
  });
  it('a frase volta inteira, com o dia e a hora por extenso', () => {
    expect(diz(um('Marca o retorno do Igor na sexta às 10h'))).toBe('Marcar retorno para Igor sexta, 25/12, às 10:00');
    expect(diz(um('Muda a Rosa para quinta às 15h'))).toBe('Mudar Rosa para quinta, 24/12, às 15:00');
    expect(le('Atestado de 2 dias para o Bruno e pede hemograma', HOJE, 620).map(diz)).toEqual(['Atestado de 2 dias para Bruno', 'Pedido de exame para Bruno com hemograma']);
    expect(diz(um('Lança despesa de 350 reais de material')).replace(/\s/g, ' ')).toBe('Despesa R$ 350');
  });
  it('só faz na hora o que a conversa de verdade faria: com o dia, a hora e a pessoa ditos', () => {
    expect(['Marca a Nair amanhã às 10h', 'Me lembra de ligar para o laboratório amanhã'].map((f) => um(f).jeito)).toEqual(['hora', 'hora']);
    expect(['Marca a Nair amanhã', 'Marca a Nair amanhã às 2', 'Desmarca a Selma de amanhã', 'Gera o Pix da consulta do Bruno', 'Vou atrasar 20 minutos'].map((f) => um(f).jeito)).toEqual(['espera', 'espera', 'espera', 'espera', 'espera']);
  });
  it('o que faltou vira pergunta, e o fim sugerido resolve', () => {
    for (const f of ['Marca a Nair', 'Marca a Nair amanhã', 'Marca amanhã às 10h', 'Muda a Rosa', 'Atestado de 2 dias']) {
      const l = le(f, HOJE, 620);
      const v = l[0]!;
      if (v.jeito === 'nao') continue;
      expect(v.completa?.length, f).toBe(2);
      for (const fim of v.completa!) expect(um(`${f} ${fim}`).completa, `${f} ${fim}`).toBeUndefined();
    }
  });
  it('dia que não existe não passa', () => expect(diz(um('Marca a Nair dia 31/02 às 10h'))).toContain('31/02 não existe'));
  it('o que ela não faz, ela diz, e nunca devolve vazio', () => {
    for (const f of ['troca o preço da consulta', 'apaga tudo', 'quanto custa?', 'x', '<b>oi</b>']) {
      const v = um(f);
      expect(v.jeito, f).toBe('nao');
      expect(v.nota).toBeTruthy();
    }
    expect(diz(um('bom dia'))).toContain('Diga o que precisa');
    expect(um('apaga o cadastro da Ana').nota).toContain('cadastro');
  });
  it('o cartão usa as palavras do cartão de dentro do sistema', () => {
    const fonte = readFileSync(new URL('../faz/regras.ts', import.meta.url), 'utf8') + readFileSync(new URL('../assistente/monta.ts', import.meta.url), 'utf8');
    for (const [faz, [abre, botao, nota]] of Object.entries(CARTAO)) for (const t of [abre, botao, nota]) expect(!t || fonte.includes(t), `${faz}: ${t}`).toBe(true);
  });
});
