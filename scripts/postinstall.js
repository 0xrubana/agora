// npm memilih paket biner opsional (Rolldown/Vite) berdasarkan versi Node milik sistem.
// Bila Node sistem terlalu lama, biner itu dilewati tanpa peringatan. Skrip ini berjalan dengan
// Node lokal proyek (paket npm "node"), lalu memasang ulang yang terlewat.
import { spawnSync } from 'node:child_process';

try {
	await import('rolldown');
} catch {
	if (!process.env.npm_execpath) process.exit(0);
	console.log('[agora] melengkapi biner yang terlewat...');
	const r = spawnSync(process.execPath, [process.env.npm_execpath, 'install', '--ignore-scripts', '--no-audit', '--no-fund'], { stdio: 'inherit' });
	process.exit(r.status ?? 1);
}
