import './app.css';
import { gotaNoToque } from './pecas/toque';
import { mount } from 'svelte';
import App from './App.svelte';

// Depois de publicar uma versão nova, a peça antiga some do servidor. Recarrega uma vez só.
addEventListener('vite:preloadError', (e) => {
  const k = 'silvea.recarregou';
  if (Date.now() - Number(sessionStorage.getItem(k) ?? 0) < 60_000) return;
  e.preventDefault();
  sessionStorage.setItem(k, String(Date.now()));
  location.reload();
});

// Em `painel` só existe a plataforma, que é outro pacote. Hoje o servidor entrega esta página lá também.
if (location.hostname.startsWith('painel.')) location.replace('/plataforma/');
else mount(App, { target: document.getElementById('app')! });
gotaNoToque();
