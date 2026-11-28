// O Hermes nem sempre oferece `TextEncoder`, e o limite é em bytes.

function width(code: number): number {
  return code < 0x80 ? 1 : code < 0x800 ? 2 : code < 0x10000 ? 3 : 4
}

export function utf8Length(text: string): number {
  let bytes = 0
  for (let i = 0; i < text.length; i++) {
    const code = text.codePointAt(i)!
    if (code > 0xffff) i++
    bytes += width(code)
  }
  return bytes
}

/** Corta em até `limit` bytes sem partir um caractere. */
export function utf8Truncate(text: string, limit: number): string {
  let bytes = 0
  let end = 0
  while (end < text.length) {
    const code = text.codePointAt(end)!
    bytes += width(code)
    if (bytes > limit) return text.slice(0, end)
    end += code > 0xffff ? 2 : 1
  }
  return text
}
