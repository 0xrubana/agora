import init, { is_valid_code, Engine as WasmEngine, print, parse } from '../pkg/agora_form_wasm.js';
import wasmUrl from '../pkg/agora_form_wasm_bg.wasm?url';
import type { Answers, Report, FullModel, Position, View } from './types.ts';

let ready: Promise<unknown> | undefined;

/** Browser only. Call once before creating an `Engine`. */
export const loadEngine = () => (ready ??= init({ module_or_path: wasmUrl }));

/** Empty while the text still has syntax errors. */
export function parseForm(source: string): FullModel | null {
	const text = parse(source);
	return text ? JSON.parse(text) : null;
}

/** Comments are lost. Throws if a formula has a syntax error. */
export const writeForm = (model: FullModel): string => print(JSON.stringify(model));

export const validCode = (code: string): boolean => is_valid_code(code);

/** One checked questionnaire text. Call `free` when it is no longer used. */
export class Engine {
	#engine: WasmEngine;
	readonly report: Report;

	constructor(source: string, previous?: string | null) {
		this.#engine = new WasmEngine(source, previous ?? undefined);
		this.report = JSON.parse(this.#engine.report());
	}

	view(answers: Answers, position: Position): View {
		return JSON.parse(this.#engine.view(JSON.stringify(answers), JSON.stringify(position)));
	}

	free() {
		this.#engine.free();
	}
}
