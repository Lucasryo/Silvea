import '../app.css';
import './plataforma.css';
import { gotaNoToque } from '../pecas/toque';
import { mount } from 'svelte';
import { app } from '../nucleo/app.svelte';
import { ouveTropecos } from '../nucleo/tropeco';
import Plataforma from './Plataforma.svelte';

ouveTropecos('/api/v1/plataforma/tropeco', () => `painel/${location.hash.slice(1).split('/')[0] || 'visao'}`);
// Só no endereço `painel`. Nos outros, esta porta não existe.
if (location.hostname.startsWith('painel.')) {
  app.liga('/plataforma/');
  mount(Plataforma, { target: document.getElementById('app')! });
} else location.replace('/');
gotaNoToque();
