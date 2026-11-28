export type TokenKind = 'key' | 'string' | 'number' | 'literal' | 'plain'

export interface Token {
  kind: TokenKind
  text: string
}

export type Formatted =
  | { kind: 'json'; text: string; tokens: Token[] | null }
  | { kind: 'text'; text: string }
  | { kind: 'binary' }

/** Acima disto o destaque de sintaxe pesa demais no webview. */
const MAX_HIGHLIGHT = 200_000

const LEXEME = /"(?:[^"\\]|\\.)*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|true|false|null|[{}[\]:,]/g

export function looksBinary(text: string): boolean {
  const sample = text.slice(0, 4096)
  const odd = sample.match(/[\u0000-\u0008\u000E-\u001A\u001C-\u001F�]/g)?.length ?? 0
  return odd > sample.length * 0.05
}

/**
 * Reindenta o JSON a partir do texto original, sem converter os valores:
 * `JSON.stringify(JSON.parse(x))` arredondaria inteiros acima de 2^53.
 */
export function formatJson(source: string): { text: string; tokens: Token[] } {
  const lexemes = source.match(LEXEME) ?? []
  const tokens: Token[] = []
  let depth = 0
  const plain = (text: string) => tokens.push({ kind: 'plain', text })
  const newline = () => plain('\n' + '  '.repeat(depth))

  lexemes.forEach((lexeme, i) => {
    const next = lexemes[i + 1]
    if (lexeme === '{' || lexeme === '[') {
      plain(lexeme)
      depth++
      if (next !== '}' && next !== ']') newline()
    } else if (lexeme === '}' || lexeme === ']') {
      depth--
      if (lexemes[i - 1] !== '{' && lexemes[i - 1] !== '[') newline()
      plain(lexeme)
    } else if (lexeme === ',') {
      plain(lexeme)
      newline()
    } else if (lexeme === ':') {
      plain(': ')
    } else if (lexeme.startsWith('"')) {
      tokens.push({ kind: next === ':' ? 'key' : 'string', text: lexeme })
    } else {
      tokens.push({ kind: /^[tfn]/.test(lexeme) ? 'literal' : 'number', text: lexeme })
    }
  })
  return { text: tokens.map((t) => t.text).join(''), tokens }
}

export function formatBody(body: string): Formatted {
  if (looksBinary(body)) return { kind: 'binary' }
  try {
    JSON.parse(body)
  } catch {
    return { kind: 'text', text: body }
  }
  const { text, tokens } = formatJson(body)
  return { kind: 'json', text, tokens: body.length > MAX_HIGHLIGHT ? null : tokens }
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}
