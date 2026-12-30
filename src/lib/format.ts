const megabyte = 1024 * 1024;

const whole = new Intl.NumberFormat("de-DE", { maximumFractionDigits: 0 });
const fine = new Intl.NumberFormat("de-DE", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

export function formatMegabytes(bytes: number): string {
  const value = bytes / megabyte;
  return value >= 10 ? whole.format(value) : fine.format(value);
}

export function cn(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(" ");
}
