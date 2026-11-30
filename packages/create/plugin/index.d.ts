export function hello(name: string): Promise<string>;

// The key an app grants in `permissions`, so that sepal.config.ts accepts it.
declare module 'sepal/permissions' {
	interface Permissions {
		'__NAME__'?: boolean;
	}
}
