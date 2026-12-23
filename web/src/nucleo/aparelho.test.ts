import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { jeitoDe, mesmaVersao } from './aparelho';

const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1';
const MAC = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15';
const CHROME_MAC = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36';
const ANDROID = 'Mozilla/5.0 (Android 16; Mobile; rv:146.0) Gecko/146.0 Firefox/146.0';
const de = (ua: string, dedos = 0, mais: { oferece?: boolean; instalado?: boolean } = {}): string | null => jeitoDe({ ua, dedos, oferece: false, instalado: false, ...mais });

test('cada aparelho recebe o seu caminho', () => {
  expect([de(IPHONE, 5), de(ANDROID, 5), de(MAC)]).toEqual(['iphone', 'android', 'mac']);
  expect(de(MAC, 5), 'o iPad se apresenta como Mac').toBe('iphone');
  expect(de(CHROME_MAC), 'sem a oferta do navegador, não há o que ensinar').toBeNull();
  expect(de(CHROME_MAC, 0, { oferece: true })).toBe('toque');
  expect(de(IPHONE, 5, { instalado: true }), 'quem já instalou não é convidado').toBeNull();
});
test('versão nova é a página apontar para outra peça', () => {
  const pagina = '<script type="module" src="/pecas/equipe-abc.js"></script>';
  expect(mesmaVersao(pagina, '/pecas/equipe-abc.js')).toBe(true);
  expect(mesmaVersao(pagina, '/pecas/equipe-antiga.js')).toBe(false);
  expect(mesmaVersao('<h1>502</h1>', '/pecas/equipe-antiga.js'), 'página que não é nossa não diz nada').toBe(true);
});
test('o vigia não guarda nada no aparelho', () => {
  const sw = readFileSync(new URL('../../public/sw.js', import.meta.url), 'utf8');
  expect(sw).not.toMatch(/caches|indexedDB|\.put\(/);
  expect(sw).toContain("mode !== 'navigate'");
});
