import { mount } from 'svelte';
import './fonts.css';
import './app.css';
import './ui.css';
import App from './App.svelte';

const target = document.getElementById('app');
if (target) mount(App, { target });
