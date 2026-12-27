import init, { kode_sah, Mesin, tulis, urai } from '../pkg/agora_form_wasm.js';
import wasmUrl from '../pkg/agora_form_wasm_bg.wasm?url';
import type { Isian, Laporan, ModelLengkap, Posisi, Tampilan } from './types.ts';

let ready: Promise<unknown> | undefined;

/** Hanya di browser. Panggil sekali sebelum membuat `Engine`. */
export const loadEngine = () => (ready ??= init({ module_or_path: wasmUrl }));

/** Kosong bila penulisan teksnya masih salah. */
export function parseForm(source: string): ModelLengkap | null {
	const text = urai(source);
	return text ? JSON.parse(text) : null;
}

/** Komentar tidak ikut tertulis. Melempar galat bila ada rumus yang salah tulis. */
export const writeForm = (model: ModelLengkap): string => tulis(JSON.stringify(model));

export const validCode = (code: string): boolean => kode_sah(code);

/** Satu teks kuesioner yang sudah diperiksa. Panggil `free` bila tidak dipakai lagi. */
export class Engine {
	#mesin: Mesin;
	readonly report: Laporan;

	constructor(source: string, previous?: string | null) {
		this.#mesin = new Mesin(source, previous ?? undefined);
		this.report = JSON.parse(this.#mesin.laporan());
	}

	view(isian: Isian, posisi: Posisi): Tampilan {
		return JSON.parse(this.#mesin.tampilkan(JSON.stringify(isian), JSON.stringify(posisi)));
	}

	free() {
		this.#mesin.free();
	}
}
