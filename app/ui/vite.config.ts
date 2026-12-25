import { defineConfig } from 'vite';

export default defineConfig({
  // the page is loaded from the app itself, not from a server's root
  base: './',
  // the themes and the boards are at the repo's root
  server: { port: 5199, strictPort: true, fs: { allow: ['../..'] } },
  build: {
    // what macOS 13's own WebKit can run
    target: 'safari16.4',
    // the window has it all at hand, so nothing's gained by splitting it up
    chunkSizeWarningLimit: 1000,
    // a font inside the style sheet would be there twice, once for each theme that has it
    assetsInlineLimit: 0,
  },
});
