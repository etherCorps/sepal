import { mount } from 'sepal';
import * as clipboard from 'sepal/clipboard';
import * as dialog from 'sepal/dialog';
import * as fs from 'sepal/fs';
import * as native from 'sepal/native';
import * as notifications from 'sepal/notifications';
import * as os from 'sepal/os';
import * as process from 'sepal/process';
import * as secrets from 'sepal/secrets';
import * as settings from 'sepal/settings';
import * as shell from 'sepal/shell';
import * as appWindow from 'sepal/window';
import './app.css';
import App from './App.svelte';

mount(App);

// Used by the host's tests, which call the APIs with arguments of their own
// (a server on a port chosen at run time, scratch directories).
declare global {
	var __api: Record<string, unknown>;
}
globalThis.__api = { clipboard, dialog, fs, native, notifications, os, process, secrets, settings, shell, window: appWindow };
