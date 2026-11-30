// The key this package adds to `permissions` type-checks, and one nobody
// declares does not (`pnpm run check`).
import { defineConfig } from 'sepal/vite';
import type {} from './index.js';

defineConfig({ permissions: { watch: ['documents'], fs: true } });
defineConfig({ permissions: { watch: true } });
// @ts-expect-error a key no installed package declares
defineConfig({ permissions: { tray: true } });
