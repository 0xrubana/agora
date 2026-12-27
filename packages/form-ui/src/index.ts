export * from './types.ts';
export { Engine, loadEngine, parseForm, validCode, writeForm } from './engine.ts';
export { applyChange, uuid } from './events.ts';
export { EventQueue } from './queue.svelte.ts';
export { default as FormFiller } from './FormFiller.svelte';

import type { Answers } from './types.ts';

export const emptyAnswers = (): Answers => ({ values: {}, rows: {}, reasons: {} });
