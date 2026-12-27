const zone = 'Asia/Jakarta';
const full = new Intl.DateTimeFormat('id-ID', { dateStyle: 'medium', timeStyle: 'short', timeZone: zone });
const day = new Intl.DateTimeFormat('id-ID', { dateStyle: 'medium', timeZone: 'UTC' });
const number = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 2 });

/** Waktu lengkap dalam WIB. */
export const dateTime = (iso: string) => `${full.format(new Date(iso))} WIB`;
/** Tanggal "2026-12-31" tanpa pergeseran zona waktu. */
export const date = (iso: string | null | undefined) => (iso ? day.format(new Date(`${iso}T00:00:00Z`)) : '');
export const num = (n: number) => number.format(n);
export const percent = (part: number, whole: number) => (whole ? Math.round((part / whole) * 100) : 0);
