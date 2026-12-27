import './app.css';
import './escura.css';
import { avisaLimite } from './pecas/limite';
import { gotaNoToque } from './pecas/toque';
import { mount } from 'svelte';
import App from './App.svelte';
import { app } from './nucleo/app.svelte';
import { ouveTropecos } from './nucleo/tropeco';

// Depois de publicar uma versão nova, a peça antiga some do servidor. Recarrega uma vez só.
addEventListener('vite:preloadError', (e) => {
  const k = 'silvea.recarregou';
  if (Date.now() - Number(sessionStorage.getItem(k) ?? 0) < 60_000) return;
  e.preventDefault();
  sessionStorage.setItem(k, String(Date.now()));
  location.reload();
});

ouveTropecos('/api/v1/tropeco', () => location.hash.replace(/^#\/?/, '').split(/[/?]/)[0] || location.pathname.split('/')[1] || 'inicio');
// Em `painel` só existe a plataforma, que é outro pacote. Hoje o servidor entrega esta página lá também.
if (location.hostname.startsWith('painel.')) location.replace('/plataforma/');
// Em `abrir` nasce a clínica. O convite vem depois do `#`.
else if (location.hostname.startsWith('abrir.')) location.replace(`/abrir/${location.hash}`);
else {
  app.liga('/');
  mount(App, { target: document.getElementById('app')! });
}
gotaNoToque();
avisaLimite();
