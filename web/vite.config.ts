import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

export default defineConfig({
  server: { port: 5480, strictPort: true, fs: { allow: ['..'] } },
  build: {
    target: 'es2022',
    rollupOptions: {
      input: {
        main: fileURLToPath(new URL('./index.html', import.meta.url)),
        how: fileURLToPath(new URL('./how.html', import.meta.url)),
      },
    },
  },
  worker: { format: 'es' },
});
