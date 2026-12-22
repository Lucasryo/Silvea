import '../app.css';
import './plataforma.css';
import { gotaNoToque } from '../pecas/toque';
import { mount } from 'svelte';
import Plataforma from './Plataforma.svelte';

// Só no endereço `painel`. Nos outros, esta porta não existe.
if (location.hostname.startsWith('painel.')) mount(Plataforma, { target: document.getElementById('app')! });
else location.replace('/');
gotaNoToque();
