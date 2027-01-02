import { expect, it } from 'vitest';
import { emBase64, porQueAMao, serveOArquivo, validade } from './regra';

it('só aceita o arquivo que parece um certificado', () => {
  expect(serveOArquivo('marina.PFX', 4000)).toBe('');
  expect(serveOArquivo('marina.p12', 4000)).toBe('');
  expect(serveOArquivo('marina.cer', 4000)).toContain('.pfx');
  expect(serveOArquivo('foto.pfx', 3e6)).toContain('Grande demais');
});
it('conta a validade em dias inteiros, sem passar das pontas', () => {
  const c = { vale_de: '2026-01-01T00:00:00Z', vale_ate: '2027-01-01T00:00:00Z' };
  expect(validade(c, Date.parse('2026-07-02T12:00:00Z'))).toEqual({ passou: 0.5, dias: 183 });
  expect(validade(c, Date.parse('2028-01-01T00:00:00Z'))).toEqual({ passou: 1, dias: 0 });
});
it('leva o arquivo inteiro, byte por byte', async () => {
  const b = new Uint8Array(70_000).map((_, i) => i % 256);
  const t = await emBase64(new Blob([b]));
  expect(Uint8Array.from(atob(t), (c) => c.charCodeAt(0))).toEqual(b);
});
it('explica por que o papel saiu para assinar à mão', () => {
  expect(porQueAMao('certificado_vencido')).toContain('venceu');
  expect(porQueAMao('nuvem_no_papel')).toContain('Você escolheu');
  expect(porQueAMao(null)).toBe('');
});
