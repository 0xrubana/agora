<script lang="ts">
	import { autocompletion, type CompletionContext } from '@codemirror/autocomplete';
	import { HighlightStyle, StreamLanguage, syntaxHighlighting } from '@codemirror/language';
	import { lintGutter, setDiagnostics } from '@codemirror/lint';
	import { EditorState } from '@codemirror/state';
	import { EditorView } from '@codemirror/view';
	import { tags } from '@lezer/highlight';
	import { basicSetup } from 'codemirror';
	import { untrack } from 'svelte';
	import type { Masalah } from '@agora/form-ui';

	type Name = { kode: string; label: string };
	let {
		value,
		readonly,
		problems,
		names,
		onchange
	}: { value: string; readonly: boolean; problems: Masalah[]; names: Name[]; onchange: (value: string) => void } = $props();

	const KEYWORDS =
		'kuesioner versi bahasa judul variabel kode status roster label konsep satuan umum terbatas rahasia boleh id blok daftar untuk setiap wajib jika mandiri rule galat peringatan info pada saat mengisi kirim di server minta alasan uji isi harap tanpa tampil sembunyi dan atau bukan memuat mana kecuali diri sendiri ke jumlah panjang terisi ganda tidak_tahu menolak tidak_berlaku belum_diketahui'.split(' ');
	const TYPES = 'teks bulat desimal tanggal pilihan rujukan lokasi foto audio berkas tanda tangan'.split(' ');
	const keywords = new Set(KEYWORDS);
	const types = new Set(TYPES);

	const language = StreamLanguage.define<{ inString: boolean }>({
		name: 'agora',
		startState: () => ({ inString: false }),
		languageData: { commentTokens: { line: '#' }, closeBrackets: { brackets: ['{', '(', '[', '"'] } },
		token(stream, state) {
			if (state.inString || stream.peek() === '"') {
				if (!state.inString) stream.next();
				state.inString = true;
				while (!stream.eol()) {
					const c = stream.next();
					if (c === '\\') stream.next();
					else if (c === '"') {
						state.inString = false;
						break;
					}
				}
				return 'string';
			}
			if (stream.eatSpace()) return null;
			if (stream.match(/^#.*/)) return 'comment';
			if (stream.match(/^\d+(\.\d+)?/)) return 'number';
			const word = stream.match(/^[A-Za-z_]\w*/);
			if (word && word !== true) {
				if (keywords.has(word[0])) return 'keyword';
				return types.has(word[0]) ? 'typeName' : 'variableName';
			}
			stream.next();
			return null;
		}
	});

	const colors = HighlightStyle.define([
		{ tag: tags.keyword, color: '#155c70', fontWeight: '600' },
		{ tag: tags.typeName, color: '#6b3fa0' },
		{ tag: tags.string, color: '#8a4b00' },
		{ tag: tags.number, color: '#1d6b1d' },
		{ tag: tags.comment, color: '#6a675f', fontStyle: 'italic' }
	]);

	function complete(context: CompletionContext) {
		const word = context.matchBefore(/[A-Za-z_]\w*/);
		if (!word) return null;
		return {
			from: word.from,
			options: [
				...names.map((n) => ({ label: n.kode, detail: n.label, type: 'variable', boost: 1 })),
				...KEYWORDS.map((label) => ({ label, type: 'keyword' })),
				...TYPES.map((label) => ({ label, type: 'type' }))
			]
		};
	}

	let view: EditorView | undefined = $state.raw();

	// Dibuat sekali; induk memasang ulang komponen ini saat berpindah versi.
	function mount(node: HTMLElement) {
		view = untrack(
			() =>
				new EditorView({
					parent: node,
					state: EditorState.create({
						doc: value,
						extensions: [
							basicSetup,
							EditorView.theme({
								'&': { height: '100%', fontSize: '0.875rem' },
								'&.cm-focused': { outline: 'none' },
								'.cm-scroller': { fontFamily: "ui-monospace, 'Cascadia Mono', Consolas, monospace", lineHeight: '1.6' },
								'.cm-gutters': { backgroundColor: '#fbf3f2', color: '#4d6472', border: 'none' }
							}),
							language,
							syntaxHighlighting(colors),
							autocompletion({ override: [complete] }),
							lintGutter(),
							EditorState.readOnly.of(readonly),
							EditorView.contentAttributes.of({ 'aria-label': 'Teks kuesioner' }),
							EditorView.updateListener.of((u) => {
								if (u.docChanged) onchange(u.state.doc.toString());
							})
						]
					})
				})
		);
		return () => view?.destroy();
	}

	$effect(() => {
		if (!view) return;
		const end = view.state.doc.length;
		const items = problems.map((p) => ({
			from: Math.min(p.dari, end),
			to: Math.min(p.sampai, end),
			severity: p.tingkat === 'galat' ? ('error' as const) : ('warning' as const),
			message: p.pesan
		}));
		view.dispatch(setDiagnostics(view.state, items));
	});

	export function goTo(problem: Masalah) {
		if (!view) return;
		const end = view.state.doc.length;
		const anchor = Math.min(problem.dari, end);
		view.dispatch({
			selection: { anchor, head: Math.min(problem.sampai, end) },
			effects: EditorView.scrollIntoView(anchor, { y: 'center' })
		});
		view.focus();
	}
</script>

<div class="h-full min-h-0" {@attach mount}></div>
