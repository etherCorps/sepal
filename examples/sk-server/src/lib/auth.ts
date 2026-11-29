import { betterAuth } from 'better-auth';
import { memoryAdapter } from 'better-auth/adapters/memory';

export const auth = betterAuth({
	baseURL: 'http://app.localhost',
	secret: 'sk-server-spike-secret-that-is-long-enough',
	database: memoryAdapter({ user: [], session: [], account: [], verification: [] }),
	emailAndPassword: { enabled: true }
});
