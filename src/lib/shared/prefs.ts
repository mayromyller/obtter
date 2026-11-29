// Preferências da interface (tema, lateral). O armazenamento pode falhar; nesse caso vale o padrão.

export function readPref(key: string): string | null {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

export function writePref(key: string, value: string) {
  try {
    localStorage.setItem(key, value)
  } catch {
    // Sem armazenamento, a escolha vale só nesta sessão.
  }
}
