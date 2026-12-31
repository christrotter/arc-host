import { defineConfig } from 'vite';

export default defineConfig({
  // the app's own controls and themes are used, with one React for all of it
  resolve: { dedupe: ['react', 'react-dom'] },
  server: { fs: { allow: ['../..'] } },
});
