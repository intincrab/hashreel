import { defineConfig } from 'vite';

export default defineConfig({
  server: { port: 5480, strictPort: true, fs: { allow: ['..'] } },
  build: { target: 'es2022' },
  worker: { format: 'es' },
});
