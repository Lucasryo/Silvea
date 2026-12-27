import '../app.css';
import './abrir.css';
import { gotaNoToque } from '../pecas/toque';
import { mount } from 'svelte';
import Abrir from './Abrir.svelte';

// Só no endereço `abrir`. Nos outros, esta porta não existe.
if (location.hostname.startsWith('abrir.')) mount(Abrir, { target: document.getElementById('app')! });
else location.replace('/');
gotaNoToque();
