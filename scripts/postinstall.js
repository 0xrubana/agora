// npm picks optional binary packages (Rolldown/Vite) by the system's Node version. When that Node
// is too old, the binaries are skipped without a warning. This script runs with the project's local
// Node (the npm package "node"), then reinstalls whatever was skipped.
import { spawnSync } from 'node:child_process';

try {
	await import('rolldown');
} catch {
	if (!process.env.npm_execpath) process.exit(0);
	console.log('[agora] installing the binaries that were skipped...');
	const r = spawnSync(process.execPath, [process.env.npm_execpath, 'install', '--ignore-scripts', '--no-audit', '--no-fund'], { stdio: 'inherit' });
	process.exit(r.status ?? 1);
}
