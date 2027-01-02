// @vitest-environment happy-dom
import { expect, it } from 'vitest';
import { umTab } from './umtab';

it('um grupo de botões é uma parada só do Tab, e as setas andam dentro', async () => {
  const c = document.createElement('div');
  c.innerHTML = '<button>09:00</button><button aria-pressed="true">10:00</button><button disabled>10:30</button><button>11:00</button>';
  document.body.append(c);
  const solta = umTab(c);
  const portas = (): string[] => [...c.querySelectorAll('button')].filter((b) => !b.disabled && b.tabIndex === 0).map((b) => b.textContent);
  const aperta = (key: string): void => void document.activeElement!.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
  expect(portas(), 'entra no escolhido').toEqual(['10:00']);
  c.querySelectorAll('button')[1]!.focus();
  aperta('ArrowRight');
  expect([document.activeElement!.textContent, portas()], 'pula o apagado').toEqual(['11:00', ['11:00']]);
  aperta('ArrowRight');
  expect(document.activeElement!.textContent, 'dá a volta').toBe('09:00');
  // Chegou botão novo: continua uma parada só.
  (document.activeElement as HTMLElement).blur();
  c.insertAdjacentHTML('beforeend', '<button>12:00</button>');
  await new Promise((r) => setTimeout(r, 0));
  expect(portas()).toEqual(['10:00']);
  solta();
  c.remove();
});
