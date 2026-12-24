import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { VitePWA } from 'vite-plugin-pwa';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pkg = JSON.parse(fs.readFileSync(path.resolve(__dirname, 'package.json'), 'utf8')) as {
  version: string;
};

export default defineConfig(({ mode }) => {
  const isWeb = mode === 'web';
  const base = isWeb ? process.env.VITE_BASE_PATH || './' : './';

  return {
    base,
    resolve: {
      alias: isWeb
        ? [
            {
              find: /^(\.\.?\/)+adapters\/tauriAdapter(\.ts)?$/,
              replacement: path.resolve(__dirname, 'src/adapters/tauriAdapter.stub.ts'),
            },
          ]
        : [
            {
              find: /^(\.\.?\/)+adapters\/webAdapter(\.ts)?$/,
              replacement: path.resolve(__dirname, 'src/adapters/webAdapter.stub.ts'),
            },
          ],
    },
    plugins: [
      react(),
      tailwindcss(),
      ...(isWeb
        ? [
            VitePWA({
              registerType: 'autoUpdate',
              includeAssets: ['icon-192.png', 'icon-512.png'],
              manifest: {
                name: 'Zippix',
                short_name: 'Zippix',
                description:
                  'Fast, lightweight, open-source 100% local batch image compressor and converter',
                theme_color: '#4f5ff6',
                background_color: '#09090b',
                display: 'standalone',
                icons: [
                  {
                    src: 'icon-192.png',
                    sizes: '192x192',
                    type: 'image/png',
                    purpose: 'any',
                  },
                  {
                    src: 'icon-512.png',
                    sizes: '512x512',
                    type: 'image/png',
                    purpose: 'any maskable',
                  },
                ],
              },
              workbox: {
                maximumFileSizeToCacheInBytes: 12 * 1024 * 1024,
                globPatterns: ['**/*.{js,css,html,svg,png,webp,wasm}'],
              },
            }),
          ]
        : []),
    ],
    clearScreen: false,
    server: {
      port: isWeb ? 5173 : 1420,
      strictPort: !isWeb,
    },
    worker: {
      format: 'es',
    },
    optimizeDeps: {
      exclude: ['@jsquash/webp', 'libheif-js'],
    },
    build: {
      outDir: isWeb ? 'dist-web' : 'dist',
      target: 'es2022',
      emptyOutDir: true,
    },
    define: {
      __APP_TARGET__: JSON.stringify(isWeb ? 'web' : 'desktop'),
      __APP_VERSION__: JSON.stringify(pkg.version),
    },
  };
});
