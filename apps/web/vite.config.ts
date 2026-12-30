import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

/** Also in vercel.json. The demo works in the page, so there is no other address in it. */
const headers = {
  'Content-Security-Policy':
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
  'Permissions-Policy': 'camera=(), microphone=(), geolocation=()',
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'no-referrer',
};

/** The website and the window of the program are two pages with the same parts. */
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  publicDir: mode === 'program' ? false : 'public',
  build: {
    // Inlined fonts would need a weaker security policy.
    assetsInlineLimit: 0,
    outDir: mode === 'program' ? 'dist-program' : 'dist',
    rolldownOptions: { input: mode === 'program' ? 'program.html' : 'index.html' },
  },
  preview: { headers },
}));
