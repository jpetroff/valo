// Programs in playground URLs: /playground#code=<base64url of UTF-8>.

export function encodeSource(source: string): string {
  const bytes = new TextEncoder().encode(source)
  let bin = ''
  for (const b of bytes) bin += String.fromCharCode(b)
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

export function decodeSource(encoded: string): string | undefined {
  try {
    const bin = atob(encoded.replace(/-/g, '+').replace(/_/g, '/'))
    return new TextDecoder().decode(Uint8Array.from(bin, (c) => c.charCodeAt(0)))
  } catch {
    return undefined
  }
}

export const playgroundHref = (source: string) => `/playground#code=${encodeSource(source)}`
