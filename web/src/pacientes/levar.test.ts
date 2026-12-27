import { describe, expect, it } from 'vitest';
import { pagina } from './levar';

const t = (dados: Record<string, Record<string, unknown>[]>) => pagina({ clinica: 'Lumiar', aviso: 'Tudo.', dados }, 'Nair Coelho', 'America/Sao_Paulo', Date.parse('2026-12-21T13:20:00Z'));

describe('levar tudo da ficha', () => {
  it('nada do que alguém escreveu vira código', () => {
    const h = t({ alergias: [{ substancia: '<img src=x onerror=alert(1)>', '<b>x</b>': 'y"&' }] });
    expect(h).not.toContain('<img');
    expect(h).not.toContain('<b>x');
    expect(h).toContain('&#60;img');
    expect(h).toContain('y&#34;&#38;');
  });
  it('fala a língua de gente: data, dinheiro, sim e não', () => {
    const h = t({ pacientes: [{ id: 'abc', versao: 3, nascimento: '1968-05-14', criado_em: '2026-12-21T13:20:00Z', assinada_por: 'zz' }], lancamentos: [{ valor: 35000 }], receitas: [{ itens: [{ nome: 'Losartana', continuo: true, medicamento_id: null }] }] });
    expect(h).toContain('14/05/1968');
    expect(h).toContain('21/12/2026, 10:20');
    expect(h).toMatch(/R\$\s350/);
    expect(h).toContain('<dt>Uso contínuo</dt><dd>Sim</dd>');
    expect(h).not.toContain('abc');
    expect(h).not.toContain('zz');
  });
  it('diz o que a IA ajudou a escrever, e não diz nada do que foi escrito à mão', () => {
    const uso = { pedido_id: 'abc', de: 'notas', linhas: 2, em: '2026-12-21T13:20:00Z' };
    const h = t({ atendimentos: [{ texto: 'Dor no joelho.', ajuda_ia: [uso], ajuda_ia_contada_em: '2026-12-21T13:25:00Z' }] });
    expect(h).toContain('<dt>Ajuda de inteligência artificial</dt><dd><ul><li>2 linhas, a partir das anotações. Quem atendeu conferiu em 21/12/2026, 10:20</li></ul></dd>');
    expect(h).toContain('contada em</dt><dd>21/12/2026, 10:25</dd>');
    expect(h).not.toContain('abc');
    expect(t({ atendimentos: [{ texto: 'Dor no joelho.', ajuda_ia: [], ajuda_ia_contada_em: null }] })).not.toContain('nteligência');
  });
  it('diz quando só saiu o prontuário de uma profissão', () => {
    const h = pagina({ clinica: 'Vértice', aviso: 'Os arquivos vão um a um.', aviso_da_profissao: 'O prontuário é por profissão.', dados: {} }, 'Breno Falcato', 'America/Sao_Paulo', Date.parse('2026-12-21T13:20:00Z'));
    expect(h).toContain('O prontuário é por profissão. Os arquivos vão um a um.');
  });
  it('tabela que a tela não conhece ainda sai, com o nome dela, no fim', () => {
    const h = t({ coisa_nova: [{ oi: 'olá' }], pacientes: [{ nome: 'Nair' }] });
    expect(h.indexOf('Coisa nova')).toBeGreaterThan(h.indexOf('Cadastro'));
  });
});
